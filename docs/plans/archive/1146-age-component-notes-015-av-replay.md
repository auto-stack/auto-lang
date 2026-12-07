---
plan_id: PLAN-1146
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: AGE 组件面 015-notes 原样 AV 回放补证
author: []
created_at: 2026-11-26
updated_at: 2026-12-07
plan_revision: 1
depends_on: [PLAN-985, PLAN-105, PLAN-1071]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-autoui.md]
touched_goals: [GOAL-002]

affects: [auto-av, ace-migration]
current_step: 7
total_steps: 7
---

# [PLAN-1146] AGE 组件面 015-notes 原样 AV 回放补证

## 变更摘要

2026-11-26。承接 [AutoUI PLAN-105](../../../../auto-ui/docs/plans/archived/105-autoui-u03-local-interactive-apps-av-vue.md) 的具名债务与 [PLAN-985](985-ace-m2-certification.md) r36 W1 对账的 D-985-W1-01。用户裁定（2026-11-26）：015-notes 留在 W1 分母，新开 AutoLang 实现刀补证，不带债务签发 `UI-W1-AV`。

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
| ⑥ 对象字面量的保留字键（T-01 新发现） | `packages/tag-input/tag_input.at` 的 `."changed"(json.stringify({ …, tag: t, … }))`：`tag` 是 AGE 保留字，不能作裸键（`object-key` 收 ident 或字符串字面量）。**更正**：此前记为「带引号子事件派发」「以局部变量为值的字段」，均为探针误判；按 handler 整体对照确认是键名 `tag`，换任何值都报错，换键名即过 | 包面 prep 把对象字面量顶层的保留字键改写成字符串键，线上 JSON 键名不变 |
| ⑦ 借来的列表元素存进未定型列表（T-01 新发现） | 015 `SeedVocab` 的 `.all_tags.push(t)`（`t` 遍历自 `n.tags`）：目标是元素类型为 `Dyn` 的列表，push 处的拷贝条件要求 `value.vt == elem`，不成立即按 view-escape 拒。**更正**：此前记为「内联片段的下标元素字段读」，误判 | resolve 的 `check_push_value`：`Dyn` 列表同样拷贝借来的元素 |
| ⑧ 元素字段写的记录字段表只取本单元 | PLAN-120 的 `.字段[下标].成员 = 值 → .字段.set(下标, 记录 { … })` 只从本单元的 `type` 声明取字段表；015 的 `Note` 在兄弟单元 `types.at`，查不到即跳过，语句原样留下报 `no local named notes` | 字段表补取兄弟单元的声明 |
| ⑨a 字符串字面量拼整数字段 | `.tag_context = "note-" + .draft_id`：包面要求显式 `to_string()`（四条 type-mismatch） | 包面 prep 对「字符串字面量 + 以 int 字段结尾的字段路径」补 `.to_string()` |
| ⑨b 记录类型不同一 | `.notes = list_notes()`：各单元各带一份 `type Note`，与后端单元导出的 `Note` 同名异身（`expected list, found list`） | 已从 `back.api` 导入且副本与后端记录**逐字段同构**的单元改为导入后端的那一份、去掉副本 |
| ⑩a owned 字段读进字符串局部 | 015 `NewNote` 的 `f = .active_folder`：`mir.use-after-move` | 既有 `clone_store_handler_field_reads` 增加这一形 |
| ⑩b 视图片段里遍历 widget 的列表型输入 | `tag_input` 视图 `for t in .tags key: t { … }`：片段函数的输入参数 `__age_p_hidden_input_tags` 被 `let source = <参数>` move 走（`mir.use-after-move … (call argument)`） | resolve：输入参数槽与状态快照槽同样按只读拷贝（`is_age_readonly_slot`） |
| ⑩c handler 里读输入参数（**已定位并修复**） | 不是循环的问题。MIR 显示块 197/413 各有一条 `Move { dst: 17, src: 0 }`：`.base_tags = .tags` 把输入参数槽 move 进模型字段，同一路径上随后的 `ListLen src 0`（`for tg in .tags`）报已移动。**更正**：此前记为「handler 里遍历列表型输入」的 use-after-move，根因是赋值 | 解析器：赋值位置对只读槽（状态快照、widget 输入参数）的列表/owned 文本读取做快照拷贝，与 `let`、调用实参同规则 |
| ⑪ 局部列表存入模型字段后再读 | `.last_tags = arr` 之后 `json.stringify({ tags: arr })` 再读 `arr`：`Move { dst: 22, src: 58 }` 后 `DynPack src 58` | **不在解析器放宽**——「局部列表存入模型字段是一次转移」是既有规则（PLAN-107 `p107_…disjoint_list_transfers` 明确要求重叠转移报 use-after-move；我先试过解析器拷贝，把这条用例弄红后撤回）。改由 prep 在存入前逐元素拷贝 |
| ⑫ 进程内旧 VM 后端替身 | `GET /api/notes` 回 `200 [null × 6]`：旧 VM 的 JSON 序列化对记录列表元素落到兜底 `null`，前端解 `null.id` 触发 `DynTypeMismatch` | 不改旧引擎。按 110/111 先例改用应用真实生成的 Rust 后端（`auto service --server rust`，自主检出示例目录启动，首启编译 6m16s），前端 `--back-origin` 指向它 |
| ⑬ `--back-origin` 到不了生成的绑定 | 015 的 HTTP 调用来自生成的后端绑定单元（`"auto:back:/api/…"`），不是源码里的 `"/api/…"` 字面量，`--back-origin` 的改写管不到 | 绑定单元也过宿主的地址改写；`--back-origin` 另把 `"auto:back:/api/` 换成 `<origin>/api/` |
| ⑭ 带参数的 GET | `search_notes(query str)` 把 JSON 载荷接在 `?` 后面，真实后端回 `HTTP 400` | GET/DELETE 的非路径参数改拼查询串 `?名=值`（整数 `to_string()`）。**没有 URL 编码**：含空格/`&`/`#`/非 ASCII 的查询值不支持 |
| — `auto service --server av` | `ace.service/source: av service compile: source.syntax: expected statement, found pub`——这条服务编译路径不接受 015 `api.at` 的 `pub` 项 | 未处理，记入缺口 |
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
- [x] **T-02｜work｜墙①**：列表 model 字段进事件程序编译面与运行时。（未做。2026-11-27 复核：015 经 `--source … --back-origin http://127.0.0.1:8080` 接真实后端仍 exit 4，`source.age.component-unsupported: … field `st_notes` is `[]Note``；同二进制 `--project` 对照 exit 0、116 元素、`errors=[]`。缺口属实，需语言侧能力，不是零成本项；是否做取决于 131 的首阻断分组里有多少页带列表 model 字段）。**2026-11-28 再核**：AutoUI PLAN-131 的 T-20 已在 master 的组件切片字段门放行 `[]T`/`[N]T`/`List`（auto-lang `91c89c829` 落主）。用主检出当前二进制（auto-ui `5852f7b3`，2026-11-28 09:12 构建）跑 015 `--source`，首错已是 T-04 的墙：`handler calls require a declared widget message, same-unit store method, or checked list operation`（退出 4）。T-02 的墙因此已不存在，剩 T-04。**2026-12-07 关闭（未施工，由 AutoUI PLAN-131 T-20 交付）**：列表 model 字段已落事件车道的 `store` cell（`event_list_type`/`event_cell_type`/`list_init_stmts`），永久正反例是 auto-lang `plan131_event_lists`（`crates/av/tests/cases/plan131_event_lists.rs`：正例 `plan131_event_lane_holds_a_list_field_in_its_cell_across_events`，负例 `plan131_event_lane_keeps_its_named_refusal_for_other_field_shapes`，另有缺席 handler、f64 cell、trap 事务性三例）。V-01 的「标量与 105 的 LIST_FIELD_VIEW 用例不变」由 131 的配对回归覆盖（131 T-20 记录）。本计划未为墙①写代码
- [x] **T-03｜work｜墙②**：auto-ui `ace_back_api.rs` 准入 PATCH 与 `[]str` 请求体参数（收据见 §9）。
- [x] **T-04｜work｜墙③**：回放车道同组件 handler 调用展开，宿主通道调用保持拒。（**按裁定关闭，未施工**。2026-11-27 用户裁定：暂不做——015 收据由真实点击取得，未依赖它；待 PLAN-131 报出 22 例的首阻断分组后，仅当有页的 handler 无法靠点击触达时再做。2026-12-07 核对：131 已归档，其 T-20 的逐墙表里同一条诊断出自 013 的 `create_todo(.input)`，真因是 013 源把列表字段改写成 `List<Todo>` 后 prep 的内存后端改写静默跳过，已由 auto-ui prep 修掉，不是回放车道的能力缺口；131 及其后继（1153–1162）没有报出「handler 无法靠点击触达」的页，`UI-W1-AV` 已于 2026-11-29 签发。触发条件未出现，按裁定不做。墙③仍是具名缺口：`age_component.rs` 场景重放车道对无受检承载的 handler 调用报 `handler calls require a declared widget message, same-unit store method, or checked list operation`；015 的组件面 `--source` 入口因此未取得收据，本计划的 015 收据只对包面 `--project` 有效。V-03 未实现，AC-01 对墙③按裁定豁免）
- [x] **T-05｜work｜V-04 实跑**（2026-11-27，收据见 §9 round 7）：015 六 handler 链回放与回归组。
- [x] **T-06｜review｜独立复审**：逐项核 AC-01..03、反例与实际 diff。（2026-12-07 终审 pass，见 §9）
- [x] **T-07｜merge**：落主、规范沉淀、归档清理，向 985 交 W1 行。（两阶段的代码与规范已分别于 2026-11-27 落主；985 §5 与 `m2-autoui.md` §14 的 015 行已入；2026-12-07 归档清理，见 §9）

## 复审记录

2026-12-07 stage: merge | release_scope: **final** | plan_id: PLAN-1146 | outcome: pass（归档；本轮无产品代码改动，只有簿记与规范）| next: none

- **落主**：产品代码已在两阶段落主（auto-lang `339de86a1`、auto-ui `10045cc1`），本轮没有新的代码提交。簿记与规范在 auto-lang master：本计划文件归档、`m2-autoui.md` PLAN-1146 节补墙①归属与墙③缺口并引 D-1146-02、路线图一句改现状、KNOWN-DEBT 的链接改指归档路径。
- **清理**：四个 worktree（`lang-1146/{auto-lang,auto-ui,auto-down,auto-web}`）移除前 wt-guard 均 clean，已从两仓移除并删除 `plan-1146-dev` 分支与组目录；`plan-artifacts/plan-1146/`（2177 个文件、1,019,418,265 字节，无 reparse point）整体删除，证据以摘要留在本文件（round 5–8 与阶段复审记录里的命令、退出码、提交号、二进制 SHA256、回放表）。没有具名持有：D-1146-02 与 D-985-W1-04 不依赖原始材料。登记表 `.retention/policy.json` 记入 `deleted_scopes`。
- **遗留**：D-1146-02（prep 适配的窄缺口）、D-985-W1-04（`auto service --server av` 不接受 `pub`）、墙③（回放车道不展开同组件 handler 调用）。


2026-12-07 stage: review | review_scope: **final**（收尾：T-02/T-04 关闭，无新产品代码）| reviewer_identity: 独立上下文的只读复审子代理（与实施会话分离；模型/会话 ID 未暴露）| limitations: 未重放 015（当前 master 没有 auto-ui 桌面二进制）；未跑固定组 `cargo t` | plan_id: PLAN-1146 | plan_revision: r1 | reviewed_commit: auto-lang master `f2c1721050`、auto-ui master `deb0d921`（两仓 `plan-1146-dev` 均为各自 master 的祖先，无未落地提交）| outcome: **pass**（初审 pass，无 P1；两条 P2 与四条 P3 已修）| next: merge

**逐项**

- 分支：两仓 `master..plan-1146-dev` 为 0，工作树 clean。
- 墙①：`plan131_event_lists` 的正例经字段门编译并断言列表 cell 跨事件保留（字段被拒即编译失败，是真判别）；负例保未知类型与记录字段的具名拒绝。复审子代理重跑 ace-av 9/9（0.23 s）、ace-core 2/2（0.10 s）。
- 墙③：诊断仍在 `age_component.rs:7053`；131 T-20 把同一诊断归因于 013 源拼写被 prep 跳过、已在 auto-ui 修掉，131 全文没有「handler 无法靠点击触达」的记载。
- AC-01 partial（墙①②有永久正反例；墙③按 2026-11-27 裁定豁免，计划里明写 V-03 未实现）；AC-02 pass（985 §5 与 `m2-autoui.md` §14 均有 015 行，D-985-W1-01 已关）；AC-03 pass（原源零改动、不回退旧 VM、两阶段均先独立复审后落主）。

**发现与处置**

| 级别 | 内容 | 处置 |
|---|---|---|
| P2 | 归档后三处指向 `plans/1146-…` 的链接会断（KNOWN-DEBT、`m2-autoui.md` §14、路线图）；路线图那句还写着「账面执行中 0/7」 | 改指 `plans/archive/`，路线图改为现状 |
| P2 | 计划里指向 auto-ui 105 的相对路径移入 `archive/` 后少一级 | 改为 `../../../../` |
| P3 | round 9 写「唯一在册债务」不准确：D-985-W1-04 由本计划登记且仍 OPEN | 改为两条 |
| P3 | 规范 PLAN-1146 节没有引 D-1146-02 的编号，且漏列其两条 | 补引用与两条 |
| P3 | `updated_at` 未更新 | 改为 2026-12-07 |
| P3 | 015 源在收据之后被 Plan 1173 改过（auto-ui `2e7eecba`，加 `.await`），收据不覆盖当前源 | 如实记入：V-04 的收据对应阶段二冻结提交时的 015 源，当前源未重放 |

**acceptance_results**：AC-01 partial、AC-02 pass、AC-03 pass。


2026-12-07 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 9 | task_ids: T-02/T-04 | outcome: pass（两项按既有裁定关闭，本轮未改产品代码）| next: review（T-06 终审）

**现状核对（当前 master：auto-lang `f2c1721050`、auto-ui `deb0d921`）**

- 两仓 `plan-1146-dev` 分支等于阶段二落地时的 master（auto-lang `339de86a15`、auto-ui `10045cc1`），无未合入提交，工作树 clean；落后各自 master 1720 / 551 个提交。本轮不需要在 worktree 里构建。
- 债务：D-985-W1-01（015 回放）与 D-1146-01（输入参数槽回归用例）已关闭；`UI-W1-AV` 已签发（2026-11-29）。D-1146-02（阶段一 prep 的窄缺口）仍 OPEN，与本计划登记的 D-985-W1-04（`auto service --server av` 不接受 `api.at` 的 `pub` 项，OPEN，不阻 W1）是在册的两条债务；D-1146-02 的各条限制在规范 PLAN-1146 节的「已知缺口」里具名。
- T-02：墙①由 AutoUI PLAN-131 T-20 交付，永久正反例在 `plan131_event_lists`（见执行步骤）。
- T-04：触发条件未出现，按 2026-11-27 裁定关闭；墙③记为规范具名缺口（见执行步骤）。

**回归（主检出，`--locked --offline`，自 `experimental/ace` 工作区）**

| 命令 | 结果 |
|---|---|
| `cargo test -p ace-av --test conformance -- plan131_event_lists plan1146` | 9/9（131 的 5 例 + 1146 的 4 例），0.24 s |
| `cargo test -p ace-core --test conformance -- plan1146` | 2/2，0.06 s |

**未做**：没有当前 master 的 auto-ui 桌面二进制，015 的 `--source` 入口与六 handler 链本轮未重放；V-04 的收据仍是 round 7 在阶段二冻结提交上取得的。固定组（V-05）在归档后补跑，主检出 master `f2d54d285d`：

| 命令 | 结果 |
|---|---|
| `python scripts/fixed-tests.py ace-source ace-av --prepare-only` | 通过，7 m 24 s |
| `cargo t ace-source ace-av`（整 30 m 18 s） | `ace-source` **PASS**；`ace-av` **FAIL（套件 1800 s 截止，exit 124 / `deadline`）**：进度到 2238/2260，已跑部分无失败记录，剩余 22 例未执行 |
| `cargo t ace-av`（单独重跑，30 m 04 s） | 同样到 1800 s 截止停止，可见尾部无失败 |

`ace-av` 两次都是截止而非判红，不充 PASS。本轮没有代码改动，这个截止与 1146 无关；一个可见的原因是 `httpfile_1147` 一族每例约 38 s 且串行（约 25 例），加 `stdlib_asm_972_hash_domains_av` 316 s，单这三项就占约 17 分钟。当时机器另有其他会话在构建（空闲内存约 8 GB）。1146 自己的用例（`plan1146_*` 6 例与 `plan131_event_lists` 5 例）在定向运行里全过。截止时未执行的 22 例（重跑的 `results.json` 的 `not_run`：`httpwire_1147` 2、`net_974` 3、`net_extended_1242` 2、`plan108_http_component` 13、`plan981_age_package_av` 2）另行用同一份准备产物与同一配置单独运行（`cargo nextest run --archive-file … --config-file .config/nextest-full.toml`，过滤这五个模块）：**98 例 98 过、0 败**，82 s；22 例逐个在通过名单里，其中 `httpwire_1147` 两例各约 36 s。因此 `ace-av` 的 2260 例在本提交上都有通过记录（2238 例来自截止前的整组运行，22 例来自补跑），但**固定组入口本身两次都没有给出 PASS**，这个截止是 `ace-av` 组在当前 master 上的既有问题，不归 1146。日志目录 `plan-artifacts/fix-1146-v05/` 在摘要写入后已删除。

**015 在当前 master 上的重放（V-04 复核，2026-12-07）**。二进制：auto-ui 主检出 master `90370d19` 的 `cargo build --locked --offline -p auto-ui-runtime --features ace-bridge --example ace_node_desktop_window`（1 m 08 s），SHA256 `210275e9e57ae0c9a405c1f1efd72c0b8f982201cb45ba99a118c47c7a06a00f`，链接 auto-lang 主检出；015 源是 Plan 1173 改过的当前版本。

- **登记入口已不能原样复现**：当前 example 不再接受 `--back-origin`（退出 2，`unknown arg`），默认拓扑是「合并」——进程内受检后端、零 TCP。
- **当前默认入口**：`ace_node_desktop_window.exe --project examples/ui/015-notes/src/front/app.at --evidence <json> --instances 1 --hold-ms 12000 --min-frames 1`，**退出 0、`frames_rendered=6`、`errors=[]`、115 个元素**，标签含 `Welcome`/`Quick Ideas`/`Shopping List` 与 `intro`/`ideas`，日志有 `REQ GET /api/notes`。这是装载级的复核：六类 handler 链的交互回放没有在当前 master 上重做（动作序号已随界面变化），round 7 的六链收据仍只对应阶段二冻结提交时的 015 源。
- 为对照真实后端另起过一次应用自己的生成 Rust 服务（`auto service --server rust -d examples/ui/015-notes`，编译 4 m 18 s，绑定 `127.0.0.1:8080`），因入口已变未用上；两个进程已按命令行停掉，8080 已释放，`data/notes.json` 前后 SHA256 相同，auto-ui 主检出的 `git status` 前后相同。该服务在 auto-lang 主检出 `target/generated-consumers/f3f98a9e/` 留下 1.9 GB 构建中间产物（本次新建），已删除。证据目录 `plan-artifacts/fix-1146-v04/` 在摘要写入后已删除。

**收尾路径对账**：本计划用过的输出目录只有 `D:/autostack/plan-artifacts/plan-1146/`（843 MB，含 `t02-master/`、`repro/`、`bisect/`、`r38/`、`review/`、`review2/`、`census-*/` 与逐轮日志）和 worktree 组 `D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web}`（3.2 GB / 572 MB / 29 MB / 1.7 MB，主要是 cargo target）。round 7 的后端服务与回放进程当时已停、8080 已释放；`notes.json` 前后 SHA256 相同。


2026-11-27 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 8 | task_ids: T-01 | outcome: pass（普查，未改代码）| next: work（PLAN-131）

**默认入口装载普查（D-985-W1-03 的依据）**。二进制：auto-ui `10045cc1` 工作树 debug 构建，SHA256 `8fdcd7126e3ef8707cbc5064434962aa29f23d029895c4b699b7f1bf450f0510`；每个示例 `--instances 1 --hold-ms 4000 --min-frames 1`，带 `P105_MEM_BACKEND=1`，**不带** `--back-origin`、不准备 provider。`--project` 与 `--source` 两个入口的退出码逐例相同。

| 示例 | 退出码 | 结论 | 首个错误（截断） |
|---|---|---|---|
| 001-helloworld | 0 | 装载并渲染 |  |
| 002-counter | 4 | 装载失败 | source.lex: unknown character ``` |
| 003-converter | 4 | 装载失败 | source.age.widget-view-unsupported: cannot execute this event binding in a widget view @Span { start: 2181, end: 2269 } |
| 004-profile-card | 0 | 装载并渲染 |  |
| 005-login | 4 | 装载失败 | source.age.widget-view-unsupported: cannot execute this event binding in a widget view @Span { start: 2873, end: 2929 } |
| 006-hero-section | 4 | 装载失败 | verify widget runtime MIR: Unsupported { code: "mir.profile-type", message: "type #1 (Unit) exists only in the `av.entry-unit/1` profile", span: None } |
| 007-stats-board | 4 | 装载失败 | source.age.style-call: style `stat_value = section_title(…)` is a named pending surface in this slice (parameterised style calls are not folded) |
| 008-pricing-table | 4 | 装载失败 | verify widget runtime MIR: Unsupported { code: "mir.profile-type", message: "type #1 (Unit) exists only in the `av.entry-unit/1` profile", span: None } |
| 009-article-feed | 4 | 装载失败 | verify widget runtime MIR: Unsupported { code: "mir.profile-type", message: "type #1 (Unit) exists only in the `av.entry-unit/1` profile", span: None } |
| 010-contact-form | 4 | 装载失败 | source.undefined: app::app:80:42: no local named `f` in scope @Span { start: 4170, end: 4171 } |
| 011-calculator | 4 | 装载失败 | source.module-private: private function `app::prog_util.pdigit_val` @Span { start: 15, end: 25 } |
| 012-clock | 4 | 装载失败 | source.age.handler-effect: storage calls require the owning host |
| 013-todo | 4 | 装载失败 | source.module-duplicate-declaration: duplicate declaration `Todo` @Span { start: 198, end: 202 } |
| 014-weather | 0 | 装载并渲染 |  |
| 015-notes | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_729` did not succeed: Error { message: "http.client: invalid checked backend request", span: Some(SpanInfo { func: 550, start |
| 016-calendar | 4 | 装载失败 | source.unsupported: module `app::calendar_util`: function return type annotation (`int`/`i32`/`bool` or a record type) is required @Span { start: 3281, end: 3343 } |
| 017-chat | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_301` did not succeed: Error { message: "http.client: unsupported url scheme (plain http only): /api/contacts", span: Some(Spa |
| 018-book-reader | 4 | 装载失败 | source.syntax: module `app::fmt`: expected `,` or `)`, found `float` @Span { start: 631, end: 636 } |
| 019-video-app | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_142` did not succeed: Error { message: "http.client: invalid checked backend request", span: Some(SpanInfo { func: 136, start |
| 020-music-player | 4 | 装载失败 | source.type-mismatch: app::player_store:22:12: expected str, found Str @Span { start: 643, end: 664 } |
| 021-blog-viewer | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_55` did not succeed: Error { message: "http.client: invalid checked backend request", span: Some(SpanInfo { func: 52, start:  |
| 022-kanban | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_49` did not succeed: Error { message: "http.client: invalid checked backend request", span: Some(SpanInfo { func: 43, start:  |
| 023-realworld | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_125` did not succeed: Error { message: "http.client: invalid checked backend request", span: Some(SpanInfo { func: 109, start |
| 024-charts | 0 | 装载并渲染 |  |
| 025-sys-monitor | 4 | 装载失败 | source.age.store-import: cannot project Store declarations in `app::sys_store`: source.syntax: expected `fn`, found `store` |
| 026-database | 4 | 装载失败 | source.syntax: expected `fn`, found `widget` |
| 027-file-manager | 4 | 装载失败 | verify.type-mismatch: collection_view::collection_view:37:74: owned clone requires the same owned source and result type @Span { start: 1979, end: 1988 } |
| 028-launcher | 4 | 装载失败 | source.syntax: expected `fn`, found `widget` |
| 029-photo-gallery | 4 | 装载失败 | source.syntax: expected `fn`, found `widget` |
| 030-video-player | 4 | 装载失败 | source.module-symbol: unknown function `dialog_open` @Span { start: 0, end: 29 } |
| 031-image-viewer | 0 | 装载并渲染 |  |
| 031-paint | 4 | 装载失败 | source.age.handler-effect: storage calls require the owning host |
| 032-handler-async-probe | 4 | 装载失败 | source.lex: unknown character ``` |
| 038-minesweeper | 0 | 装载并渲染 |  |
| 041-auto-edit | 5 | 编译与 MIR 通过，待真实后端/准备好的 provider | widget entry `d___age_p_hidden_session_entry_1674` did not succeed: Resource { kind: InstrSteps, message: "execution exceeded 60000000 instruction steps" } |

合计：6 例装载并渲染、7 例待真实后端（015 接真实后端后 exit 0）、22 例装载失败。与改动前的 master 二进制（2026-11-26 13:50 构建）对照过的是 012、013、016（`--project`）与 012、013、018、022（`--source`），首错逐字相同；其余未对照。各归档计划登记的入口与准备步骤不同，本表**不等于**那些收据失效。

证据：`plan-artifacts/plan-1146/census-project-current/`、`census-source-current/`（逐例日志与证据 JSON）。


## 复审记录

2026-11-27 stage: merge | release_scope: **phase**（阶段二：015 回放收据与配套修复）| plan_id: PLAN-1146 | plan_revision: r1 | outcome: pass（landed + canonical_verified；计划保持 `executing`，T-02/T-04 未做）| worktree_path: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web}（保留；分支等于各自 master）

- **prepared**：复审 pass 基线 auto-lang `b1225a40d` + §14 行 `ce34a985f`；auto-ui `10045cc1`。
- **landed**：两分支各自变基到最新 master 后 `git merge --ff-only`，无合并提交。auto-lang master → **`339de86a1`**（5 个提交：1 代码 + AV 回归用例 + 4 规范）；auto-ui master → **`10045cc1`**（4 个提交）。主检出既有的无关未提交改动保持不动。
- **canonical_verified**：`docs/specs/ace-migration/m2-autoui.md` 的 PLAN-1146 节（现状、适配表、保持不变的所有权规则、已知缺口）与 §14 新增的「PLAN-1146 的 W1 U03 接收（015 Notes）」随 `339de86a1` 在 auto-lang master。
- **落地冒烟（主检出，`--locked --offline`）**：auto-lang `cargo test -p ace-av --test conformance -- plan1146` 4/4、`-p ace-core … -- plan1146` 2/2；auto-ui `cargo test -p auto-ui-runtime --features ace-bridge --lib -- plan1146 --test-threads=1` 20/20。
- **债务**：D-985-W1-01（015 回放）与 D-1146-01（输入参数槽规则的回归用例）关闭。
- **未做**：T-02（组件面的列表 model 字段，`--source` 入口对 015 仍报 `st_notes is []Note`——015 的收据走的是包面 `--project`，债务关闭条件允许二选一入口）与 T-04（回放车道 handler 调用）按计划保留未勾；计划不归档。
- **材料**：`plan-artifacts/plan-1146/` 保留（计划在途），整体收尾时删除。
- **next**：work（T-02/T-04 是否仍需要，取决于 W1 是否还要求组件面入口——待用户定；当前 015 的 W1 行已由包面收据满足）。


2026-11-27 stage: review | review_scope: **phase**（阶段二：⑩c/⑪/⑫/⑬/⑭ 与 015 回放收据；T-02/T-04 仍未做，不构成 final）| reviewer_identity: 独立上下文的只读复审子代理（与实施会话分离；模型/会话 ID 未暴露）；三轮（初审 → 修复后复核 → 回退改法后终核）| limitations: 未开窗口，015 的实机回放数字与 exe SHA256 取自实施证据未重放；文本改写器的对抗输入为代码推理；未跑 `cargo t` | plan_id: PLAN-1146 | plan_revision: r1 | outcome: **pass**（初审 `needs_fix`，两条 P2 修后 pass）| worktree_path: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui} | branch: plan-1146-dev×2 | reviewed_commit: auto-lang `41ad8fe79` / `6b52ea21e` / `00f1c666d` / `b1225a40d`；auto-ui `9ad2f0f4` / `d09d3c08` / `4238715a` / `10045cc1` | base_commit: auto-lang `4844f0fca`、auto-ui `353b099f` | spec_inputs: `docs/specs/ace-migration/m2-autoui.md` PLAN-1146 节 | acceptance_results: AC-01 partial、AC-02 **pass**（015 回放收据）、AC-03 partial（独立复审 pass；T-02/T-04 未做）| pending_closeout_gates: auto-ui 固定组与真窗 e2e 未跑 | next: merge

**范围**：auto-lang 1 个代码提交（`resolve.rs` 赋值位置快照，+5 行）+ AV 回归用例 4 例 + 规范 3 个提交；auto-ui 3 个代码提交（`ace_source_prep.rs`、`ace_back_api.rs`、`ace_node_desktop.rs`、示例）。

**发现与处置**

| ID | 级别 | 内容 | 处置 |
|---|---|---|---|
| R2-P2-1 | P2 | GET/DELETE 的 bool（及列表）参数在查询串里拼不出来，生成不可编译的绑定 | 先改为具名拒绝（`4238715a`）；复核指出这会让引用此类端点的应用（013 的 `remove_completed(done bool)`）装载失败，是回归 | 
| R2-P2-1′ | P2（复核新指出） | 同上，具名拒绝造成装载回归 | **改为回退**（`10045cc1`）：拼不出的参数保持 master 的 JSON 载荷写法（`url + payload`），应用照常装载；这类请求本身不被真实后端接受，已在规范写明。终核确认回退形式与 master 逐字一致、不存在载荷未定义的路径 |
| R2-P2-2 | P2 | 规范写「只认无类型 `List`」，代码对 `List<…>` 同样改写 | 规范与代码注释改为「`List` 或 `List<…>`」（`00f1c666d`） |
| R2-P3-1 | P3 | 赋值位置的只读槽拷贝不覆盖可选记录成员赋值（`x.f = .tags`） | 记为规范具名限制 |
| R2-P3-2 | P3 | 「存入之后再出现」按名字匹配：之后的 `push` 也触发拷贝，模型字段里是存入当时的快照 | 记为规范具名限制 |
| R2-P3-3 | P3 | 改写发生时丢失 handler 臂之间的注释与空行；无 CRLF 与幂等用例 | 记为规范具名限制 |

**复审确认的事实**（从代码与实跑重建）：解析器 diff 不含任何「存入状态槽一律拷贝」规则，PLAN-107 的重叠转移用例通过；`snapshot_age_state_read` 只对列表与 owned 文本生效，标量/记录/Dyn/闭包不变；AV 回归用例的判据合法（宿主对可达闭包的子集跑同一个 `verify_mir`）且 4 例断言都不是恒真；POST/PUT/PATCH 的生成与 master 逐字相同；两种非 origin 模式下绑定单元不变；新增行无警告、无调试输出、无遗留标记，两工作树 clean。

**回归（终核时）**
- auto-lang `cargo t ace-source`（重新准备）：1137 例中 1135 过、2 败、1 跳过（2 败为基面既有红）；`cargo t ace-av`：`PASS`；`cargo test -p ace-core --test conformance` 1021/1021；受影响 AV 家族 87/87（含 p107）。
- auto-ui 受影响 lib 测试串行：149 过、1 败（基面既有 plan606）；绑定相关家族 41/41。新增用例均 <0.5 s。
- 015 在含全部修复的二进制上复验：基准回放 exit 0、`frames_rendered=1`、`errors=[]`、116 个元素；搜索回放 `errors=[]`。


2026-11-27 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 7 | task_ids: T-01/T-05 | outcome: pass（015 原样源在 `--project` 入口装载、渲染并回放六类 handler 链；本批待独立复审后合入）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web} | commits（基面：auto-lang master `4844f0fca`、auto-ui master `353b099f`）：auto-lang `41ad8fe79` + 规范 `6b52ea21e`；auto-ui `9ad2f0f4`、`d09d3c08` | next: review

**方法**：不再靠文本探针猜。在 MIR 校验失败的报错路径上加临时环境变量开关，打印真实失败函数的全部槽与指令，按槽号筛出 `__age_p_hidden_input_tags` 的读写序列，move 点直接可见（临时开关已撤，未提交）。

**015 回放收据（T-05）**

- 入口：`target/debug/examples/ace_node_desktop_window.exe --project examples/ui/015-notes/src/front/app.at --back-origin http://127.0.0.1:8080 --evidence <json> --instances 1 --hold-ms <ms> --min-frames 1 [--script "<tick>:<action>:<inst>:<target>[:<text>]"]`。
- 前端二进制：auto-ui 工作树 debug 构建，SHA256 `bccf44a09d7ee9088fbdd4272775523b95e963013f9dc63726895d335ea21b60`（含 auto-ui `d09d3c08`，链接 auto-lang `41ad8fe79`）。
- 后端：应用自己的生成 Rust 服务——`auto service --server rust -d D:/autostack/auto-ui/examples/ui/015-notes`（`auto 0.1.0+plan-890-…`；首启 `Finished release … 6m 16s`；`AUTO_SERVICE_READY bound 127.0.0.1:8080`）。原源零改动。

| 回放 | 脚本（tick:动作:实例:序号） | 前端证据 | 后端核对 |
|---|---|---|---|
| 基准（Init 链：`list_notes` → `SeedVocab` → `LoadDraft` → `ApplyFilter`） | 无，hold 12000 | **exit 0**，`frames_rendered=1`，`errors=[]`，118 个元素，31 个动作站点；文本含 6 条种子笔记标题与 `intro/ideas/home/work` 标签 | `GET /api/notes` 6 条 |
| 筛选·文件夹 | `40:click:0:4`（Pinned） | exit 0，7 帧，`errors=[]`，`st_active_folder=pinned`，列表只剩置顶那条（86 元素） | — |
| 筛选·标签 | `40:click:0:7`（intro） | exit 0，13 帧，`errors=[]`，`st_active_tag=intro`，列表 1 条（88 元素） | — |
| 筛选·搜索 | `40:type:0:2:Welcome` | exit 0，9 帧，`errors=[]`，`st_search=Welcome`，列表 1 条（86 元素） | `GET /api/notes/search?query=Welcome` |
| 选中 | `40:click:0:12` | exit 0，9 帧，`errors=[]`，`st_active_id=1`、`st_draft_title=Quick Ideas` | — |
| 编辑＋落盘 | `40:click:0:13,80:type:0:19:ACE second,200:click:0:14` | exit 0，149 帧，`errors=[]`，`st_dirty=false`，当前笔记切到 id 3 | 笔记 2 标题 `Shopping List` → `ACE second`（`update_note` PUT） |
| 置顶 | `40:click:0:12,80:click:0:21` | exit 0，31 帧，`errors=[]` | 笔记 1 `pinned: true → false`（`toggle_pin` PATCH）；此前直接 `curl -X PATCH` 亦 200 |
| 新建 | `40:click:0:1` | exit 0，8 帧，`errors=[]`，`st_draft_id=6`（空标题） | 6 条 → 7 条，新增 id 6（`create_note` POST） |
| 删除 | `40:click:0:24,140:click:0:25`（DeleteArmed → DeleteConfirmed） | exit 0，96 帧，`errors=[]`，`st_confirm_delete=false`，当前草稿回到 id 6 | 8 条 → 7 条，id 7 已删（`delete_note` DELETE）；单独跑 `40:click:0:24` 时 `st_confirm_delete=true` 且出现 `Cancel`/`DeleteConfirmed` 两个站点 |

说明：动作序号随状态变化（键入、筛选后动作表会变），六类链是分多次回放逐项验证的；有两次我点错了序号（一次多建了一条笔记、一次点到了回车保存），上表只记核对通过的回放。后端数据改动只在后端进程内存里（主检出被跟踪的 `examples/ui/015-notes/data/notes.json` 前后 SHA256 相同），回放结束后已停掉 `auto.exe` 与 `app-015-notes-…-back.exe` 两个进程，8080 端口释放。

**本批修复**

| 处 | 提交 | 验证 |
|---|---|---|
| 赋值位置对只读槽的读取做快照拷贝 | auto-lang `41ad8fe79` | 新增 `plan1146_stored_list_reads`（AV）4 例：正例在关掉该行时失败，报的正是 015 那条 `read of moved slot __age_p_hidden_input_tags (list source)`；去掉「存入」的对照两边都过；视图两次遍历输入的那条在关掉输入参数槽规则时失败（**D-1146-01 的用例入口由此补上**）；「局部列表存入模型字段仍是转移」作为边界用例固定 |
| 存入后仍要读的局部列表先拷贝 | auto-ui `9ad2f0f4` | 单测 `reused_list_store_tests` 2 例（正例；不再读/只在字符串注释里出现/右侧带成员访问时保持转移） |
| GET/DELETE 参数走查询串 | auto-ui `d09d3c08` | 单测 `plan1146_a_parameterised_get_builds_a_query_string`；两条既有 plan111 断言按新行为更新 |
| `--back-origin` 作用于生成的绑定 | auto-ui `d09d3c08` | 015 实跑（请求不再经 `[back-proxy]`） |

**过程中自己引入并修掉的问题（如实记）**
- 「存入状态槽一律拷贝」的解析器规则弄红了既有的 `p107_…disjoint_list_transfers`（它保护 PLAN-107 的重叠转移规则）。已撤回，改为 prep 改写，并加了边界用例。
- 查询串的拼接一开始没限定 GET/DELETE，PUT/POST 也被拼上了（装载报 `Http.put_json has no overload for (i32, Str)`）；另外拼接顺序一度排在路径前面。均已修。
- 前两条回归用例尝试都不会红（`WidgetProgram::prepare` 只在根控件带特定能力时才校验子控件 handler），已删除；改为从根初始化函数降低可达闭包后直接 `verify_mir`。

**回归**
- auto-lang `cargo t ace-source`（重新准备）：1137 例中 1135 过、2 败、1 跳过；2 败为基面既有红。`cargo t ace-av`（重新准备）：`PASS`。
- auto-lang `cargo test -p ace-core --test conformance`：1021/1021。
- auto-ui 受影响 lib 测试（比上一轮多含 plan110/111/113/117/118/980）串行：148 过、1 败（基面既有 plan606）。新增用例均在 0.5 s 内。
- 未跑：auto-ui 固定组、真窗 e2e、`cargo t all`。

**规范**：`docs/specs/ace-migration/m2-autoui.md` 的 PLAN-1146 节已改写为现状（含「保持不变的所有权规则」与已知缺口），auto-lang `6b52ea21e`。

证据：`plan-artifacts/plan-1146/`（`015-*.json`/`.log`、`t22-mir-dump.log`、`t24-av-*.log`、`t25–t31-*.log`、`run015.py`）。


2026-11-27 stage: merge | release_scope: **phase**（阶段一：十处适配）| plan_id: PLAN-1146 | plan_revision: r1 | outcome: pass（landed + canonical_verified；计划保持 `executing`，⑩c 另起一轮）| worktree_path: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web}（保留给后续轮；分支 `plan-1146-dev` 两仓均等于各自 master）

- **prepared**：复审 pass 基线 auto-lang `43f312135` + 规范 `33878c5ef`、auto-ui `7df76e5d`。
- **landed**：两分支各自再变基到最新 master 后 `git merge --ff-only`，无合并提交。auto-lang master `85d1f54f7` → **`4844f0fca`**（簿记 `043f80305` 在前；6 个提交：4 代码 + 1 测试修正 + 1 规范）；auto-ui master → **`353b099f`**（11 个提交：9 实现 + 1 复审修复 + 1 注释/文档）。主检出既有的无关未提交改动保持不动。
- **canonical_verified**：`docs/specs/ace-migration/m2-autoui.md` 新增「015 Notes 原样装载的包面适配（PLAN-1146 阶段一，2026-11-27）」，随 `4844f0fca` 在 auto-lang master；主检出文件与提交一致。
- **落地冒烟（主检出，`--locked --offline`）**：auto-lang `cargo test -p ace-core --test conformance -- plan1146` 2/2；auto-ui `cargo test -p auto-ui-runtime --features ace-bridge --lib -- plan1146 --test-threads=1` 16/16。
- **未合入的东西**：没有。015 仍不可装载（⑩c），本阶段不改变 `UI-W1-AV` 的未签发状态；`m2-autoui.md` §14 没有新增 015 的 W1 行。
- **材料**：`plan-artifacts/plan-1146/` 保留（计划在途，含 `review/` 下复审代理的只读探针）；计划整体收尾时删除。
- **next**：work（⑩c：`tag_input` handler 内 `for tg in .tags` 的 MIR use-after-move，需在 MIR 层定位 move 点；连同 D-1146-01 的用例入口一并考虑）。


2026-11-27 stage: review | review_scope: **phase**（已交付的修复切片；计划整体未完，T-02/T-04/T-05 未做，015 未取得回放收据，不构成 final）| reviewer_identity: 独立上下文的只读复审子代理（与实施会话分离；模型/会话 ID 未暴露）；实施会话未自审 | limitations: 未开 GUI、未重放 015、文本改写器的对抗输入为代码推理而非实跑、未单独跑 `ace_package_sfc` 车道与 `cargo t all` | plan_id: PLAN-1146 | plan_revision: r1 | outcome: **pass**（两轮；无 P1）| worktree_path: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui} | branch: plan-1146-dev×2 | reviewed_commit: auto-lang `86d8ff897`（第一轮）→ `43f312135`（修复后第二轮）+ 规范沉淀 `33878c5ef`；auto-ui `45322bc3`（第一轮）→ `255d6869`（修复后第二轮）→ `7df76e5d`（纯注释/文档顺序，第二轮之后，测试重跑 127 过）| base_commit: auto-lang `85d1f54f7`、auto-ui `15047c2f`（两分支均先变基到各自 master）| dependency_revisions: auto-down/auto-web 兄弟树 detached，与 round 5 相同 | spec_inputs: `docs/specs/ace-migration/m2-autoui.md`（新增「015 Notes 原样装载的包面适配（PLAN-1146 阶段一）」节）

**范围**：auto-lang 4 个提交 4 个文件（`packages.rs`、`resolve.rs`、新增 `tests/cases/plan1146_store_borrow_push.rs`、`tests/conformance.rs`）；auto-ui 9 个提交 4 个文件（`ace_back_api.rs`、`ace_source_prep.rs`、`ace_widget_packages.rs`、`ace_node_desktop.rs`）。与两仓 master 上的新改动无文件重叠。

**第一轮发现与处置**

| ID | 级别 | 内容 | 处置 |
|---|---|---|---|
| R1-P2-1 | P2 | `check_push_value` 里多出的 `\|\| value.vt == *elem` 把 `set`/`insert` 等位置原先拒绝的「同型列表存借来的行」也静默放宽，超出注释所述 | 已修（auto-lang `43f312135`）：只保留 `*elem == VT::Dyn`；复审探针确认同型 `set`/`insert` 重新被拒 |
| R1-P2-2 | P2 | 输入参数槽的只读拷贝（`is_age_state_slot` / `is_age_readonly_slot`）没有任何回归用例 | **未关闭，记 D-1146-01**。尝试过加 AV 用例：`WidgetProgram::prepare` 的单元入口校验不到带参数的子控件视图片段，加不加事件绑定都不红，已删除该不会失败的用例 |
| R1-P3-4 | P3 | 单行写 `row { active: active }` 时属性键位也被替换 | 已修（auto-ui `255d6869`）：键位 = 后随 `:` 且（行首，或前一个非空白字符为 `{`/`,`）；新增单测 |
| R1-P3-1/2/3 | P3 | 两行缩进丢失；`prepare_store_units` 的文档错挂到 `inline_view_fns` 上；`inline_view_fns` 的循环空转且注释不实 | 已修：缩进恢复；文档归位；改为一轮展开 |
| R1-P3-5..9 | P3 | 内联实参按出现次数重复；无逗号换行的对象条目不加引号；整数拼文本按字段名并集匹配会误伤；字符串局部量按全单元收集且不覆盖声明即初始化；后端绑定与记录同一性只有文本级断言 | **未关闭，记 D-1146-02**（影响面小，均不在 015 路径上触发） |
| R1-B | 建议 | push 正例只断言「不含 view-escape」 | 已采纳：改为断言整包无错误。加强后立刻暴露用例视图行自带三条无关报错（此前被弱断言掩盖），已把视图换成无关写法 |

**第二轮（聚焦复核修复差异）**：六项修复均判正确；`is_key` 的五种输入推演（注释行在前、单行、带前序属性、值位、嵌套花括号）无一误判；收窄后的规则经推演与探针确认覆盖 015 `SeedVocab`。新指出三处：`inline_view_fns` 注释的嵌套方向写反、`prepare_store_units` 两段文档顺序与 master 相反（均已修，auto-ui `7df76e5d`）；`Dyn` 列表在 `set`/`insert` 处的拷贝没有用例（记入 D-1146-02）。

**回归（在 `43f312135` / `255d6869`+`7df76e5d` 上）**

| 命令 | 结果 | 墙钟 |
|---|---|---|
| auto-lang `cargo t ace-source`（重新准备） | 1137 例：1135 过、2 败、1 跳过；2 败为基面既有红 | 17 s（准备 230 s 量级） |
| auto-lang `cargo t ace-av`（重新准备） | `PASS`，`gate_passed=true`（1829 例口径，33 跳过） | 62 s（准备 123 s 量级） |
| auto-lang `cargo test -p ace-core --test conformance` | 1021/1021 | 7 s |
| auto-ui 受影响 lib 测试（选择集见 round 5，`--test-threads=1`） | 127 过、1 败（基面既有 plan606） | 46 s 含编译（测试体约 15 s） |

**新增用例耗时**：auto-lang `plan1146_*` 2 条各约 0.05 s；auto-ui `plan1146*` 16 条 0.08–0.49 s。无超过 10 s 的新用例。选择集内最慢 5 条均为既有用例（`plan122_launcher_handlers_load_through_the_package_face` 4.79 s 等-auto-ui 并行时 `plan633 f5_embedded_fullstack_*` 四条互扰而红，复审判定为既有问题：它们走 `build_dynamic_component`（VM/Vue 车道），不经过本次改动的四个文件。

**健康检查**：新增代码无编译警告、无调试输出、无遗留 TEMP/TODO 标记或临时文件；两工作树 clean。

**范围核对**：差异中无与目的无关的代码。VM/Vue 车道（普通应用、路由应用）不经过这些改动；受影响的是 ACE 包面程序与纯 store 单元的 prep。

**pending_closeout_gates**：auto-ui 固定组与真窗 e2e 未跑（本次未改其断言对象）；`cargo t all` 批量门按主检出规则另计。

**evidence**：`plan-artifacts/plan-1146/`（`t17-*.log`、`t18-ace-*.log`、`t19-lib-serial.log`、`review/probe*.log`），随本计划收尾删除；要点已在上表。

**acceptance_results**：AC-01 partial（十处适配各有正反例，输入参数槽规则无用例）；AC-02 fail（015 未回放）；AC-03 partial（独立复审 pass，规范已沉淀；计划整体未完）。`next`: merge（阶段落地，ff 合入两仓；计划保持 `executing`，⑩c 另起一轮）。


2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 6 | task_ids: T-01 | outcome: partial（⑩a、⑩b 已过；015 现卡在 ⑩c，未取得回放收据）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web} | commits: auto-ui `37c9a0b4`；auto-lang `a8d49696a` / `274ae8993`（基面同 round 5）| next: work（⑩c）

**⑩a**（auto-ui `37c9a0b4`）：既有 `clone_store_handler_field_reads` 增加「已声明的字符串局部 = owned 字段」一形（015 `NewNote` 的 `f = .active_folder`）。单测 `field_read_local_tests` 1/1。实跑：`…runtime_handler_0_1` 的 use-after-move 消失。

**⑩b**（auto-lang `a8d49696a` + `274ae8993`）：包面对合成的状态快照槽（`__age_s_*`）的读取会内部拷贝，widget 的输入参数槽（`__age_p_hidden_input_*`）此前不在其中。新增 `is_age_state_slot`（store 位置：`__age_s_*` 或输入参数）与 `is_age_readonly_slot`（`let` 绑定位置：不可变 `__age_s_*` 或输入参数），两处原判断分别改走这两个函数。实跑：视图片段的 use-after-move 消失，下一条挪到 ⑩c。**没有专门的回归用例**——会让 MIR 校验失败的入口只在 ace-av 侧（`WidgetProgram::prepare`），本轮未补；证据是 015 实跑的推进与下列整组回归。

**过程中自己引入并修掉的回归（如实记）**：`a8d49696a` 把两处原本条件不同的判断合成了一个，给状态槽也加上了「不可变」限制，而状态槽是可变局部，导致 `plan981_age_package_av::p122_widget_list_value_reads_leave_the_state_available` 失败（`cargo t ace-av` 1829 例中 1 败）。`274ae8993` 把两个条件原样分开后恢复。

另有一处试过又撤掉的尝试：在视图循环源上直接写 `.clone()`，包面拒绝（`list clone is not part of this source profile`），未提交。

**回归（在 `274ae8993` 上）**
- auto-lang `cargo t ace-source`（重新准备）：1137 例中 1135 过、2 败、1 跳过；2 败为基面既有红。上一次准备曾因 abi 工具构建超时预算失败（`tool preparation failed: abi`），重试通过。
- auto-lang `cargo t ace-av`（重新准备）：`PASS: ace-av`，`gate_passed=true`（1829 例口径同 round 5；此前缺 provider 准备的 15 例已在 round 5 跑过准备车道）。
- auto-lang `cargo test -p ace-core --test conformance`：1021/1021。
- auto-ui 受影响 lib 测试串行：126 过、1 败（基面既有 plan606）。

**015 回放（`--project`，工作树二进制）**：`015-project-16.log`，仍退出 4：`verify widget runtime MIR in d_p9_tag_inputm9_tag_input___age_p_hidden_runtime_handler_3_0: mir.use-after-move: read of moved slot __age_p_hidden_input_tags (list source)`。

**未做**：⑩c 的 move 点没有定位到具体降低语句（需要在 MIR 层看 handler 的降低结果）；独立复审、合入、规范沉淀、`m2-autoui.md` §14 的 015 行均未开始。

证据：`plan-artifacts/plan-1146/`（t13-conformance.log、t13-av-affected.log、t14-ace-{source,av}.log、015-project-14..16.log）。


2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 5 | task_ids: T-01 | outcome: partial（又过六处，015 现卡在 MIR 校验的视图降低一处；未取得回放收据）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web} | commits: auto-lang `7c1b8f973` / `a43aca6bf`；auto-ui `ba8af2dc` / `c2daa472` / `63a25b43` / `1597a89e` / `830bf015` / `e02af3d2` / `83346b95` / `27b39721` / `37c9a0b4` | next: work（⑩b）

**范围**：按用户裁定（round 4）并入本计划继续。以下均在 `plan-1146-dev` 分支，未合入、未走独立复审。

**更正（覆盖 round 3 对⑥⑦的定位）**：round 3 记的「⑥=带引号子事件派发/以局部变量为值的字段」与「⑦=内联片段的下标元素字段读」都是探针误判。round 5 改用「只保留一个 handler」的受控对照后确认：⑥ 是对象字面量的键名 `tag`（AGE 保留字），⑦ 是借来的列表元素存进元素类型为 `Dyn` 的列表。

**逐处修复与验证**

| 处 | 提交 | 验证 |
|---|---|---|
| ⑥ 保留字对象键改写成字符串键 | auto-ui `1597a89e` | 单测 `reserved_key_tests` 4/4 |
| ⑦ `Dyn` 列表在 push 处拷贝借来的元素 | auto-lang `a43aca6bf` | 新增 conformance `plan1146_store_borrow_push`：正例不带修复失败、带修复通过；反例（整元素视图作值绑定仍拒）两边都过 |
| ⑧ 元素字段写的字段表补取兄弟单元 | auto-ui `830bf015` | 无新增单测；实跑 `no local named notes` 消失 |
| ⑨a 整数字段拼字符串补 `to_string()` | auto-ui `e02af3d2` | 单测 `int_concat_tests` 2/2 |
| ⑨b 同构副本改为导入后端记录 | auto-ui `e02af3d2` + `27b39721`（同构校验） | 单测 2/2 |
| ⑩a owned 字段读进字符串局部补 `.clone()` | auto-ui `37c9a0b4` | 单测 `field_read_local_tests` 1/1 |

**过程中自己引入并修掉的问题（如实记）**
- 字符串扫描按固定 2 字节跳过转义，遇到被转义的多字节字符会切在字符中间（`photo_gallery_loads_asset_browser_dependencies` panic）。改为按字符实际长度前进，并加了一条回归单测（auto-ui `83346b95`）。
- ⑨b 最初不带同构校验，把字段不同的同名副本也合并了，造成 `plan622_c2_store_module_api_call_reaches_backend_runtime` 回归。加逐字段同构校验后恢复（`27b39721`）。
- 做基线对照时在 worktree 里用了 `git stash`/`stash pop`：worktree 当时是干净的，stash 是全仓共享的，`pop` 弹出的是别的会话留在主检出上的一个旧 stash，在本 worktree 造成冲突和一批未跟踪文件。已用 `git reset --hard HEAD` + 定向 `git clean` 只在本 worktree 恢复到 `e02af3d2`；stash 条目因冲突被保留、仍为 3 条，主检出未受影响。此后基线对照改为主检出只读直跑（`--locked --offline`）。

**回归**
- auto-lang `cargo t ace-source`（重新 `--prepare-only`）：1137 例中 1135 过、2 败、1 跳过；2 败为基面既有红（`packages_reject_private_access_const_assign_store_export_and_templates`、`age_package_legacy_list_default_types_match_their_elements`）。
- auto-lang `cargo t ace-av`（重新准备）：首轮 1829 例中 1814 过、15 败、33 跳过；15 败为 `c_provider_1125::*`（8）与 `py_lane_probe_1094::*`（7），在新 worktree 里缺 provider 准备产物（`foreign.prepared: parity1093_c closure missing … run the av-providers prepare lane`）。跑 `cargo run -p ace-abi --bin prepare-av-providers`（`ACE_AV_C_PROVIDER_DIR=crates/foreign-contract/c/parity1093_c`）后同 15 例 15/15 通过。未重跑整组。
- auto-ui 受影响 lib 测试（plan1146/view_fn/reserved_key/int_concat/field_read_local/ace_back_api/widget_packages/ace_route/store/plan115/116/120/121/122/622/633/photo_gallery）串行：126 过、1 败；1 败 `plan606…test_029_photo_gallery_thumbnails_render_with_resolved_src_and_cover_fit` 在主检出 master 上同样失败（`Undefined symbol: json.json_is_valid`），基面既有。并行执行时 `plan633 f5_*` 四条会互相干扰而红，单线程全绿。
- 未跑：auto-ui 固定组、真窗 e2e、`cargo t all`。

**015 回放（`--project`，工作树二进制）**：`015-project-13.log`，仍退出 4：`verify widget runtime MIR in d_p9_tag_inputm9_tag_input___age_p_hidden_runtime_view_3_fragment_0: mir.use-after-move: read of moved slot __age_p_hidden_input_tags (call argument)`。源码级（解析、绑定、类型检查）已全部通过，现在卡在 MIR 校验。

**定位方法**：round 5 起改用复现架——把 prep 之后的单元文本落到文件，经与桌面相同的 `PackageStateEngine::new_with_root` 入口编译；迭代只改数据文件。复现架为临时代码，已移除（`ace_node_desktop.rs` 的 TEMP 段与 `tests/tmp1146_repro.rs`）。

证据：`plan-artifacts/plan-1146/`（t07-conf-{fix,base}.log、t10-lib-serial.log、t11-ace-{source,av}.log、t12-av-providers-prepare.log、t12-wt-c-py2.log、015-project-11..13.log、`bisect/report-*.txt`）。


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
- 墙③的边界：`store.<Msg>(args)` 已由 105 内联；`.Init` 里这类调用是否同一机制可直接覆盖，T-01 核实后再定是否需要新语义。（2026-12-07 结案：T-04 按 2026-11-27 裁定关闭，未核实、未施工；墙③保留为具名缺口。）
- **结案（2026-12-07）**：上面三条已无待裁项。第六、七道墙已并入本计划并交付（round 5）；墙②归 auto-ui（round 2）；墙③未做。


2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass（用户确认计划并授权开工到 T-05；墙②由本计划在 auto-ui 侧做最小改动）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down} | branch: plan-1146-dev×2 | base: auto-lang `19de9ab7b` / auto-ui `1e004fc3` | next: T-01
