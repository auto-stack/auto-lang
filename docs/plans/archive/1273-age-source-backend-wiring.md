---
plan_id: PLAN-1273
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: age-source-backend-wiring
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

# /auto-plan:review 结束时填写：
supersedes_spec_components: [ace-migration/m2-autoui.md#plan-1146-source-entry]
new_spec_components: [ace-migration/m2-autoui.md#plan-1273-source-backend-route]
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [ace-migration/m2-autoui.md]   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 6
total_steps: 6
---

# [PLAN-1273] AGE 组件面 `--source` 接入应用自带的后端（关闭 D-1254-01）

## 变更摘要

2026-12-07 用户裁定：D-1254-01 走「接入后端提供方」。目标——让
`ace_node_desktop_window --source …/015-notes/src/front/app.at` 真正装载。

**最终落地（与开工时确认的设计不同，见「路线修正」）**：

- **auto-ui（达成目标的部分）**：依赖应用自己后端的 `--source` 源改走包面的 merged
  拓扑——与 `--project` 同一条装载路径（`back::api` 合同单元 + 进程内后端会话，零 TCP）。
  判定是「工程根下有 `src/back/api.at`，且源要么导入 `back.api`，要么调用了合同里声明、
  源里没有本地定义的端点」。不依赖后端的源一个字节都不动。
- **auto-lang（原路线留下的正确性改进，本身不解锁 015）**：事件车道上调用本单元已声明
  函数的 handler 不再整段缺席；丢弃返回值的语句位调用发射成死 `let`；带类型化列表字段的
  组件放行 `Http`/`json`；修复挂起快照按字段下标索引的越界 panic；被遮蔽的函数名按施工前
  处理。

## 目标

- G1：015 经 `--source` 装载：退出 0、`errors=[]`、`frames_rendered ≥ 1`，不另起后端进程。
- G2：fail-closed 不放宽——源导入 `back.api` 而工程没有合同时具名拒。
- G3：不依赖应用后端的源行为不变。
- G4：墙③不再是规范缺口——`m2-autoui.md` 与 KNOWN-DEBT 相应条目更新。

## 需求分析与背景调查

### 已核实的事实（读代码 + 探针）

- **`--back-origin` 在 auto-ui 里并不存在**：只出现在一条注释里
  （`crates/auto-ui-runtime/src/ui/ace_node_desktop.rs`）。示例自解析参数，真实开关是环境变量
  `AUTO_UI_BACK_TOPOLOGY=split` + `AUTO_UI_CHECKED_BACK_SPLIT`。PLAN-1146 记录里的
  `--back-origin` 入口按当前代码无法复现。
- **`--project` 的 merged 拓扑怎么接的后端**：`load_front_package` 调
  `ace_back_api::append_contract` 读 `src/back/api.at`，生成一个 `back::api` 单元，每个后端函数
  形如 `pub fn update_note(…) ~T { … json.parse(Http.put_json("auto:back:/api/…", payload)) … }`。
  auto-lang 对 `back.api` 一无所知。`auto:back:` 地址由 `UiHttpProvider::http_start` 在进程内转给
  `FileBackendSession`；后端由 `back_proxy` 把 `api.at`+`db.at` 交给 VM 解释执行。
- **`--source` 现状**：组件面的 prep 在合并 store 时收走 `use back.api:` 行；
  `load_component_source` 挂的 `UiHttpProvider::new()` 不带后端。
- **组件面的四道门**（探针实测，当前 master）：
  1. `is_foreign_call_expr` 把「调用未登记的裸名」算作域外效果，handler 整段缺席；
  2. 组件只要有类型化列表 model 字段，profile 变成 Auto，而 Auto 只在包面放行 `Http`/`json`
     （`resolve.rs` `admits_age_host_primitives`）；
  3. 顶层函数**不能返回列表、不能收列表参数**（`List<..> is not part of this source profile`）；
  4. 记录列表上的读写（`for n in .notes`、`.notes[i].pinned = …`、把元素的 `tags` 赋给字段）在
     组件面的 Auto profile 下过不了所有权检查（`source.view-escape` / `source.move-required` /
     `source.place-elem-field`）。

## 路线修正（为什么不是「合同方言」）

开工时确认的推荐方案是：prep 为组件面生成不带 `~T` 的合同函数、剥掉调用点的 `.await`，
auto-lang 只需「被调名是已声明函数时不算域外效果」。前提是「运行时已支持，缺的只是放行和
接线」。施工实测推翻了它的一半：

- 门 1、门 2 是浅门，已修（见下）。
- 门 3 是深门：文本解析器在返回值位置没有列表类型的分支，解析器、函数签名绑定、下游校验
  三层都要动；列表形参同样被拒。于是改试「不为端点生成函数，prep 把调用在调用点内联成
  `Http` 表达式」——内联器写出来并实测能过门 1–3（调用点全部替换成功），却撞上门 4。
- 门 4 是两条车道对「记录列表怎么读写」的规则差异，补齐它是一次独立的语义工程，远超
  「接线」的范围。

用户裁定的方向里本来就包含「包面的 merged 拓扑」。`--project` 对 015 本来就能装载，
`load_source` 里也已有「某些源改走包面车道」的分支，所以最终落地的是这条路：
**依赖应用自己后端的 `--source` 源走包面**。调用点内联器已整体撤回（未入库）。

## 详细设计

### auto-ui（`crates/auto-ui-runtime/src/ui/`）

- `ace_back_api.rs`：`source_uses_app_backend(source_path, src) -> Result<bool, String>`。
  最近的 `pac.at` 祖先下有 `src/back/api.at`（或 `src/api.at`），且
  （a）源导入 `back.api`——`use back.api: a, b` / 裸 `use back.api` / `use back.api::name` 三种拼写；
  或（b）`api.at` 里有 `fn name(…) {`，源里调用了 `name(` 且没有本地定义 `fn name(`。
  源导入 `back.api` 而工程没有合同 → `Err("source.age.back-api: missing back/api.at (…)")`
  （与包面同一码与文案）。既不导入、工程也没有合同的源 → `Ok(false)`。
- `ace_node_desktop.rs` `load_source`：判定为真时 `return Self::load_app(path, instances, rewrite)`。
  split 拓扑下 `rewrite` 把相对 `/api/` 字面量改写到回环基址，与示例 `--project` 分支同一规则；
  媒体根改写需要示例的专属参数，不在库里重复。
- 不改 `--project` 路径与生成的包面合同。

### auto-lang（`experimental/ace/crates/`）

- `core/src/source/age_component.rs`
  - 线程局部表 `DECLARED_FNS`（`DeclaredFnsGuard`，`compile_component_event_program_inner`
    进入时置、离开时清）：本单元顶层 `fn` 名。`has_foreign_handler_calls` 统一经它细化，
    投影、store 调用展开、lowering 判定口径一致。包面绑定入口不置表，行为不变。
  - `is_foreign_call_expr_in`：调用已声明函数（含 `f(x).await` 拼写）不算域外效果。
  - `hook_stmts_lower`：语句位对已声明函数的调用放行；丢弃返回值时发射 `let _ = …`
    （AGE 表达式语句必须是 unit 效果）。
  - **遮蔽规则**（复审后补）：handler 作用域里有绑定（形参 / widget 形参 / model 字段 /
    `let` / 循环变量）遮蔽了某个已声明函数名，且 handler 源文本里出现了对这个名字的裸调用
    → 该 handler 按施工前处理（域外效果，缺席）。判据取保守侧，嵌在赋值右值里的调用也算。
    没有这条时，原本「静默缺席、照常装载」的程序会变成编译失败。
  - `ComponentNode.declared_fns`：lowering 查表用。
- `core/src/source/resolve.rs`：`admits_age_host_primitives` 增加
  `(elem_view_admission && is_auto_language())`——带类型化列表字段的组件（Auto profile）。
- `av/src/component_event_sessions.rs`：挂起时的读写快照原先按**字段下标**索引可观测状态行，
  而 `read_states` 会跳过列表行——列表字段排在末尾时越界 panic，排在中间时静默取错字段
  （`preserved` 在 PLAN-131 T-20 已按名取，这两处漏了）。改为按字段名取，列表字段不进冲突集。

## 测试设计

- auto-lang 永久测试 `experimental/ace/crates/av/tests/cases/plan1273_called_fn_http.rs`
  （12 例）：语句位调用与恢复后的续跑、`.await` 具名拒、同 handler 两次调用按序挂起、
  右值位与循环内调用、挂起不跨会话、provider 缺席回滚、未声明裸名缺席、store 体内未声明名
  在展开后仍拒、宿主通道调用缺席、四种遮蔽形态保持缺席且不发请求、函数体内未定义效果具名拒、
  调用点方言三种形态在记录列表 store 上可运行。
- auto-ui 单测（`ace_back_api::tests::plan1273_*`，7 例）：无工程根的导入具名拒、三种导入拼写
  命中、三种拼写缺合同具名拒、仅凭调用合同端点命中、本地同名函数不算、无关源不命中、
  无合同的裸调用留在组件面。
- 实机收据：015 / 022 / 013 / 012 / 016 的 `--source`，master 二进制与计划二进制对照；缺合同负例。

## 验收标准

- AC-01：auto-lang 永久测试全绿；调用已声明函数的 handler 在场、在被调帧挂起/恢复；
  遮蔽形态与施工前一致。
- AC-02：015 `--source`：退出 0、`errors=[]`、`frames_rendered ≥ 1`；merged 拓扑、不另起后端进程。
- AC-03：源导入 `back.api` 而工程无合同 → 非 0 退出、`source.age.back-api: missing back/api.at`。
- AC-04：不依赖应用后端的源收据不变（012、016）。**依赖后端的源车道改变是本计划的预期行为**：
  022 由失败变装载；013 由组件面的内存后端改走包面的真实后端。
- AC-05：`cargo t ace-source` PASS；`cargo t ace-av` 按 PLAN-1146 口径记录；auto-ui 运行时库
  单测对 master 基线无新增失败。
- AC-06：`m2-autoui.md` 更新；KNOWN-DEBT D-1254-01 关闭。

## 执行步骤

- [x] **T-01｜work｜auto-lang 放行**（`a36b29ffa4`、`506a5c940c`）。
- [x] **T-02｜work｜auto-lang 永久测试**（`ebf5e9481a`、`506a5c940c`）：12/12。
- [x] **T-03｜work｜路线修正**：合同方言与调用点内联器实测撞上记录列表所有权规则，撤回；
  改为 `load_source` 分流到包面 merged 拓扑。
- [x] **T-04｜work｜auto-ui 分流**（auto-ui `7edeb83c`、`c69d3f02`）+ 7 例单测。
- [x] **T-05｜work｜收据与回归**：见验证记录。
- [x] **T-06｜review+merge｜独立复审 → 规范沉淀 → 两仓各自合回 master → 清理**。

## 验证记录（2026-12-07，auto-lang `506a5c940c`，auto-ui `c69d3f02`）

**二进制**：组目录 `lang-1273/{auto-lang,auto-ui,auto-down,auto-web}`，
`cargo build --locked --offline -p auto-ui-runtime --features ace-bridge --example ace_node_desktop_window`，
SHA256 `f0ef1225d4cddb6966ebf1e1ad7a0d43f47ff8507f308b1dbc0c047f67c9677b`。对照用 master 二进制为
PLAN-1146 所记的 `210275e9…`（auto-ui 主检出 master `385d2f47` + auto-lang 主检出）。
入口统一为 `P105_MEM_BACKEND=1 ace_node_desktop_window.exe --source <app.at> --evidence <json>
--instances 1 --hold-ms <ms> --min-frames 1`。

| 示例 | 工程合同 | master 二进制 | 计划二进制 |
| --- | --- | --- | --- |
| 015-notes | 有 | 退出 4（墙③诊断） | **退出 0**，`engine=package`，`frames_rendered=42`，`errors=[]`，文本 `Notes`/`Pinned`，日志 `REQ GET /api/notes`，拓扑 `merged (in-process backend, zero TCP)` |
| 022-kanban | 有 | 退出 4（`store BoardStore has no checked widget consumer`） | **退出 0**，39 帧，`errors=[]`，`REQ GET /api/cards` |
| 013-todo | 有 | 退出 0，`engine=av`，31 帧 | 退出 0，`engine=package`，32 帧，`errors=[]`（**车道改变**） |
| 012-clock | 无 | 退出 0，26 帧 | 退出 0，26 帧（逐项相同） |
| 016-calendar | 无 | 退出 4（`date_picker::date_util` 语法） | 退出 4，同一句 |
| 018-book-reader | 有 | 退出 4（`store BooksStore has no checked widget consumer`） | 退出 4，同一句 |

**负例**：把 015 的 `notes_store.at` 单独拷到无 `pac.at` 的目录，`--source` → 退出 4，
`source.age.back-api: missing back/api.at (…/notes_store.at imports back.api)`。

**auto-lang**：`plan1273_called_fn_http` 12/12；定向回归
`plan1273|plan108_http|plan1134|plan116_dynamic|plan1146_stored|plan131_event|p117_|ac_http_1180|
plan1254_wall3|probe972` 65/65（遮蔽规则补入前）。

**固定组**（最终提交 `506a5c940c`；`target/test-groups/run-_xd3ns9x`）：

- `cargo t ace-source` → **PASS**。
- `cargo t ace-av` → **门禁 FAIL，套件截止 1803 s 到期**，与 PLAN-1146 / PLAN-1254 口径相同。
  选中 2282、执行 2220（2189 绿、31 红）、62 未执行：
  - 62 个未执行（httpfile_1147×24、plan108/plan117、net、https 等，含本计划的 2 例）
    补跑 **62/62 绿**；
  - 31 红中 20 个是 KNOWN-DEBT 已登记的 `foreign.prepared`（`c_provider_1125`×8、
    `py_lane_probe_1094`×7、`import_fixture_1148`×5），新建 worktree 都有；
  - 其余 11 个（crypto×6、kv_zip×2、spawn×2、`six_backend_closure_1247_v04`）隔离重放 7 绿、
    4 红串行再放 `v03a` 转绿；最后 3 个（`crypto_1229_v01a_hmac_hkdf_av`、
    `crypto_x509_1245_v03b_ecc_ed25519_verify`、`crypto_x509_1245_v04b_x509_ed25519_verify`）
    **在 master 主检出 `3892b54c7f` 上同样失败、同一原因**（`AV exceeded 10s: 10.018s`、
    `execution exceeded wall budget`）——机器时间预算，既有的环境红，不判本计划。
  - 合计 2282 = 2189 + 8（重放绿）+ 20（既登记环境红）+ 3（master 上同样红的时间预算）+ 62（补跑绿）。
  - 中途有一轮固定组作废：准备清单绑定源码状态，准备后我又提交了 `506a5c940c`，运行器以
    `PREPARATION_REQUIRED` 拒绝执行（正确行为），随后在最终提交上重跑。

**auto-ui**：`--lib plan1273` 7/7。运行时库全量 `--lib`：计划二进制 3084 绿 / 61 红，
master 基线 3070 绿 / 69 红（两边各有对方没有的失败——窗口/渲染类用例在并行下不稳定）。
计划独有的 7 个失败隔离重跑（`--test-threads=1`）31/31 绿，含 `plan015_route_loading_tests`。
`ace_back_api` 模块另有 4 例既有红（`plan111_*`×2、`plan111_put_*`、`plan1146_patch_*`），
在 master 主检出上同样红，与本计划无关。

## 复审记录（2026-12-07，独立只读复审子代理，verify-don't-trust）

对象：auto-lang `a36b29ffa4` + `ebf5e9481a`，auto-ui `7edeb83c`。结论：无阻塞项；6 条 SHOULD-FIX
全部处置，修复提交 auto-lang `506a5c940c`、auto-ui `c69d3f02`。

| # | 级别 | 发现 | 处置 |
| --- | --- | --- | --- |
| 1 | SHOULD-FIX | 遮蔽测试近乎空测：没挂 provider，`dispatch` 必然出错，「被错误放行」的实现也能过 | 改为断言 handler 缺席、零效果、不发请求；覆盖 `let`/循环变量/字段/形参四种形态 |
| 2 | SHOULD-FIX | 投影按名放行、lowering 按作用域判——被遮蔽的函数名调用让「原本静默缺席、照常装载」的程序变成编译失败；形参与函数同名时嵌在右值里的调用会真的去发 `Http` | 遮蔽规则收到 lowering 之前的一处，判据取保守侧（见详细设计）；实测五种形态全部回到缺席 |
| 3 | SHOULD-FIX | 函数体内是非 `Http` 的域外效果时行为未定义 | 实测：`print` 这类未定义名编译期具名拒；通道调用需要 `msg` 形参、顶层函数写不出来。固化成测试 |
| 4 | SHOULD-FIX | 判定只认 `use back.api: …`，裸 `use back.api` 不认 | 三种导入拼写都认；缺合同时三种都是具名拒 |
| 5 | SHOULD-FIX | 分流时 `rewrite` 用恒等函数，`--project` 分支在 split 拓扑下会把 `/api/` 字面量改写到回环基址 | 库里补同一条改写；媒体根改写需要示例专属参数，不重复 |
| 6 | SHOULD-FIX | 启动器的车道追踪对 `--source` 固定记 `single_file` | 未修：仅影响追踪元数据，登记 **D-1273-02** |
| — | NIT | 测试临时目录泄漏（已改为用完即删）；调用判定按文本匹配，注释/字符串里的 `name(` 会多分流、`fn name (` 带空格的本地定义会漏判（记入残余）；守卫是替换而非保存/恢复，当前无嵌套编译（留注释） | — |
| — | OK | 线程局部表在同线程、够早（投影之前）置入，panic 时 Drop 清理；二次解析不改变首个诊断；包面入口不置表、行为逐位不变；`Http`/`json` 放行只落在组件面的 Auto profile，plan108 的遮蔽/越权/缺席负例不受影响；快照修复四处与 `preserved` 口径一致，文件内不再有按字段下标读状态行的地方 | — |

复审后复验：auto-lang `plan1273_called_fn_http` **12/12**；固定组在最终提交上重跑（见上）。
auto-ui `--lib plan1273` **7/7**；015 `--source` 退出 0、42 帧。

## 完成摘要

- **目标达成**：015 经 `--source` 装载（退出 0、42 帧、`errors=[]`、merged 拓扑零 TCP）；D-1254-01 关闭。
- **落地方式**：依赖应用自己后端的 `--source` 源分流到包面 merged 拓扑（auto-ui 2 个提交）。
  开工时确认的「合同方言」路线实测被组件面的记录列表所有权规则挡住，已撤回，缘由见「路线修正」。
- **auto-lang 3 个提交**是独立的正确性改进：已声明函数调用的 handler 不再缺席、死 `let`、
  Auto profile 下的 `Http`/`json`、挂起快照越界修复、遮蔽名保守规则。
- **AC**：AC-01 至 AC-06 全部达成；AC-04 的「013 车道改变」是预期行为，已写入规范。
- **残余**：D-1273-01（组件面记录列表所有权与列表类型函数签名）、D-1273-02（启动器车道标签）。

## 残余与已知边界

- **启动器的车道标签**（`crates/auto-ui-tools/src/run_vm.rs` `record_ace_entry_trace`）对 `--source`
  入口固定记 `single_file`；被分流的后端应用实际走包面。仅影响追踪元数据，不影响装载。
  owner：auto-ui 启动器。
- **组件面对记录列表的所有权读写**（上面的门 4）与**顶层函数的列表返回值/形参**（门 3）是
  组件面独立于本计划的缺口；本计划没有补，带后端的应用改走包面绕开。若将来要让组件面
  独立承载这类应用，另开计划。
- 判定按文本匹配端点名：注释/字符串字面量里出现的 `name(` 也会命中（只会多分流，不会漏）；
  本地定义写成 `fn name (`（带空格）时会被当成端点调用。

## 合入与清理

- auto-lang：merge 提交 `4b5ec13072`（`--no-ff`；分支提交 `a36b29ffa4`、`ebf5e9481a`、`506a5c940c`）。
  `conformance.rs` 的测试注册与同期归档的计划各自追加、冲突一次，两边都保留后合入。
- auto-ui：merge 提交 `e908b1c1`（`--no-ff`；分支提交 `7edeb83c`、`c69d3f02`）。
- 规范沉淀（`m2-autoui.md` 的 PLAN-1273 关闭记录、KNOWN-DEBT D-1254-01 关闭与 D-1273-01/02 登记）
  **不在本计划自己的提交里**：master 主检出的索引由多个会话共享，暂存后被同期另一个会话的提交
  `5b55a2fd7b`（归档 PLAN-1278）一并带走。内容逐字完整（已对 HEAD 核对），仅归属说明不在此。
- 计划材料目录 `D:/autostack/plan-artifacts/plan-1273/` 与 worktree 组
  `D:/autostack/.wt/lang-1273/{auto-lang,auto-ui,auto-down,auto-web}` 在收尾时删除（wt-guard 先过）。
