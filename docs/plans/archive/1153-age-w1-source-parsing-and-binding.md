---
plan_id: PLAN-1153
status: archived
feature_name: W1 AV 源码解析与包绑定补证
author: [Codex]
created_at: 2026-11-28
updated_at: 2026-11-29
completion_kind: delivered
plan_revision: 3
current_step: 7
total_steps: 7
depends_on: [PLAN-1071, auto-ui/PLAN-131]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/ace-migration/m2-dynamic.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1153 W1 AV 源码解析与包绑定补证

## 0. 变更摘要

2026-11-28 用户要求把 985 r40 的 W1 剩余工作合成三个计划，只立项。本计划承接源码解析与包绑定。011、018、026 各有独立收据，007 按登记入口复验后按结果处理。r1，0/7。

## 1. 目标

- 原版 011 通过嵌套条件值解析和 `prog_util.pdigit_val` 的包内绑定，再通过 AV 窗口操作。
- 原版 018、026 经原登记入口装载并满足各自的读回。先定位实际首错，再按最小修复范围施工。
- 复验 007 的原组件入口。已有包面用例作为对照。若原入口仍报参数化样式调用，再补该入口的支持和原窗收据。
- 分母、原例源码和原验收范围保持。1152 负责 index 和图表组件，1146 T-04 负责同组件 handler 调用，985 负责 §14 与阶段签发。

## 2. 架构方案

沿扫描、AGE 文法、组件投影和包名解析追到精确诊断。已有合法消费者用于回归对照。011 的值语法与私有符号绑定分别开发。018 和 026 先各取最小复现，恢复被 item 回退掩盖的诊断，按实际层选择修复点。007 只扩大到原例需要的样式调用，复用已有受检样式处理。

## 3. 技术栈

AutoLang `experimental/ace/grammars/auto-source.at`、`ace-core` 的 source / packages / resolve 和 `ace-av`。验收使用 AutoUI 的 `ace_node_desktop_window`、受检包编译入口及既有 SQLite 独立测试。实施树拟用 `D:/autostack/.wt/lang-1153/auto-lang`、`plan-1153-dev`，同组 AutoUI 为消费验证树。证据放 `D:/autostack/plan-artifacts/plan-1153/`。

## 4. 需求分析与背景调查

授权为起草三份计划，本轮停在 `drafting`。规划时 AutoLang 主干为 `bb3880e5f`、AutoUI 为 `bb1b3d7c`。开工时重新记录配对版本、源码及原命令。首错取自 [985 r40](985-ace-m2-certification.md) 和 [131 原入口核实](../../../auto-ui/docs/plans/archived/131-w1-av-missing-row-receipts.md#L227)；尚未在本计划实跑。当前语言规则以 [AGE 规范](../specs/ace-migration/m2-age.md) 与 [AutoUI 接收规范](../specs/ace-migration/m2-autoui.md) 为依据。

- 011 组件入口记有 `age-if-else` 的 else 值报 `expected expression, found if`。1146 另记包面 `source.module-private`。131 试过两种语法替换均未生效。两条错误分别复现。[1146 入口普查](1146-age-component-notes-015-av-replay.md#L130)
- 018 的 `app::fmt` 带 `float` 形参。026 报 `expected fn, found widget`，先取得未被回退掩盖的最早错误。两例按 105、113 的已交行为复验。[105 验收](../../../auto-ui/docs/plans/archived/105-autoui-u03-local-interactive-apps-av-vue.md#L1210) · [113 验收](../../../auto-ui/docs/plans/archived/113-autoui-database-av-vue.md#L96)
- 131 已修 007 的包面 prep，`p104_007_real_window_labels_from_state` 转绿。原组件入口曾报 `source.age.style-call`。[104 验收](../../../auto-ui/docs/plans/archived/104-autoui-u02-pages-and-forms-av-vue.md#L178)

## 5. 详细设计

嵌套条件值沿现有值表达式规则解析，保留分支惰性、位置诊断及相邻合法的 `else if`。包内 helper 的合法调用须在其声明的包可见性内绑定，外部包的私有访问仍具名拒绝。对 018、026 分别记录原源、准备源、首错和最小正反控。007 若已有能力过原入口，记录复验和版本即可。包面试验与登记入口分开署明，防止用换入口掩盖失配。

### 规范增量

| ID | 动作 | 目标 | 拟登记规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | W1 的 011/018/026/007 真窗接收结果（入口、帧、读回的标签）；已复核的值条件、包内绑定、legacy widget 的 int↔float 提升面（含调用实参）、动态接收者的 `.to_string()`、源码准入与拒绝边界。仅沉淀通过验证的实际规则 | AC-01～04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-dynamic.md` | 动态行规则：行的三种装法（裸对象 / 装箱记录 / 记录）；按目标类型呈现的读侧容忍（装箱记录取成对象、裸对象取成对象、裸对象元素装箱成 `Dyn`）；装箱值的表示不因读而变；动态数只做无损加宽、收窄保持陷阱；共享 store 值模型携带对象行 | AC-02、AC-04 |

## 6. 测试设计

`--source`、`--project` 指 `ace_node_desktop_window` 的对应入口。窗口回放单实例，命令携带 `--evidence`。固定组从 AutoLang 工作树执行 `cargo t ace-source ace-syntax ace-av`。拟新增定向样本由 T-02～T-04 建立，以下均待执行。

| 用例 | 入口与依赖 | 可观察验收 |
|---|---|---|
| V-01 · 011 | 原 `examples/ui/011-calculator/src/front/app.at` 用 `--source` 真窗。另由 `--project` 或生产包面编译入口加载原项目和 `prog_util`，记录绑定与负控 | 真窗从普通模式切换 Programmer，检查条件分支和显示读回，输入固定合法数字并核一条已冻结的基底换算预期。包面 helper 调用通过，外包同名私有访问具名拒绝。011 首次收据，具体按键与预期在 T-01 从原源冻结 |
| V-02 · 018 | 原 `018-book-reader/src/front/app.at` 用 105 登记的 `--source`，保持该例的 `P105_MEM_BACKEND` 关闭口径。含 `app::fmt` 真模块 | 装载至少一帧、`errors=[]`，阅读器标题与内容标签能读回。最小 `float` 形参正例和错误形参诊断可区分 |
| V-03 · 026 | 原 `026-database/src/front/app.at` 用 113 登记的 `--source`，独立 SQLite 覆盖沿 `plan113_026_sqlite_bridge`、隔离 DB 和原挂载准备 | 窗口装载、提交和回滚派发具名且状态消息可读回。SQLite 独立连接确认提交行存在、回滚行不存在，照原用例核释放 |
| V-04 · 007 | 原 `007-stats-board/src/front/app.at` 用 104 登记的 `--source`，工作树内保留其 stylekit 单元。包面对照用 `plan104_window_render::p104_007_real_window_labels_from_state` | 原入口达到真窗并读回原统计标签，包面用例保持通过。只有首错仍是参数化样式才进入 T-04 的修复范围 |
| V-05 · 边界 | 011、018、026 各自最小合法邻例、一个错误输入及经证明受影响的已有例 | 错误停在实际规则并有具名诊断。原例编译或装载与邻例的失败机制可区分 |

## 7. 验收标准

- **AC-01 · work** V-01 的值解析与包绑定分别通过，原 011 真窗收据可复验。
- **AC-02 · work** V-02、V-03 各按 105、113 登记口径通过。
- **AC-03 · work** V-04 按原入口取得结论，现行包面用例结果保留。
- **AC-04 · work** V-05 正反控及受影响固定组通过，SD-01 候选与已验证行为一致。
- **AC-05 · review** 独立复审逐例核入口、源码身份、反控、可见结果与规格。
- **AC-06 · merge** 落地核验、沉淀规格、逐例回填 985 §5 和债务台账，归档供 985 消费。

## 8. 执行步骤

开工前有原生 TODO 工具时登记任务 ID。T-01 的各路径取证可并行。T-02、T-03、T-04 按各自首错和符号切分；若碰到同一 resolver 路径，分别验证后串行整合。窗口回放错峰。

T-01 和定向源码复现可与 [1154](archive/1154-age-w1-av-types-and-ownership.md)、[1155](1155-age-w1-checked-host-operations.md) 同期开工。1153 与 1155 若同时修改 AGE 绑定入口，在各自最小复现通过后顺序合入并复验共享路径。985 §14 对账可以同步做。

- [x] T-01 冻结各例原入口
  - work，AC-01～03。记录各自初错、版本、环境和独立预期。
  - **配对版本**：AutoLang 开工基面 `87e8558d4`（会话中主干前进，工作树已 `--ff-only` 到 `2d404f1ae` 后重跑，四例首错不变）；AutoUI `bb1b3d7c`；auto-web/auto-down 同组 detached。工作树 `D:/autostack/.wt/lang-1153/{auto-lang,auto-ui,auto-web,auto-down}`，分支 `plan-1153-dev`（auto-ui 同名分支）。
  - **命令**：`cargo build --locked --offline -p auto-ui-runtime --example ace_node_desktop_window --features ace-bridge`（基线 2m26s），`ace_node_desktop_window.exe --source|--project examples/ui/<例>/src/front/app.at --evidence <json> --instances 1 --hold-ms 4000 --min-frames 1`，单实例串行。证据 `plan-artifacts/plan-1153/t01-base-{src,prj}-<例>/`。
  - **基线首错（逐例实跑，两入口分列）**：

| 例 | `--source`（组件入口） | `--project`（包面） |
|---|---|---|
| 011 | 退出 4 · `source.age.structure: expected spacer at the declared bare-tag slot` @14593 | 退出 4 · `source.module-private: private function app::prog_util.pdigit_val` |
| 018 | 退出 4 · `source.syntax: module app::fmt: expected , or ), found float` @631 | 同左 |
| 026 | 退出 4 · `source.syntax: expected fn, found widget` | 同左 |
| 007 | **退出 0**（prep 空白化 style 面） | 退出 4 · `source.age.style-call: stat_value = section_title(…)` |

  - **与立项记载的差异**：011 组件入口当前首错**不是** `expected expression, found if`，而是 else 臂嵌套条件回溯后留下的误导性提示；007 的原组件入口在现行主干已可装载，只有包面仍报 `style-call`；131 所称“包面对照用例 `p104_007_real_window_labels_from_state`”实为 `--source` 入口（`run_window`），不是包面。
  - **提示不可信**：AGE 文法的诊断取“最深提示”，位置与真实失败点无关（011 的提示落在无关的 `}`，026/018 的 `expected fn, found widget` 是 item 级回退）。真实失败点由最小复现与逐成员删除取得，见 §9。
- [x] T-02 修 011 条件值解析
  - work，AC-01/04。依赖 T-01 的 011 语法复现。独立验证 else 值和已有合法分支。
- [x] T-03 修 011 包内 helper 绑定
  - work，AC-01/04。依赖 T-01 的包面复现。与 T-02 并行，以独立语料测私有可见性。
- [x] T-04 逐例排除 018、026 与 007 首错
  - work，AC-02～04。依赖各例 T-01 收据。018、026 的最小复现可并行；007 先重放，按实际诊断限定修复。
- [x] T-05 取原例收据与固定组结果
  - work，AC-01～04。依赖相应例的修复，单例满足即记录可消费收据。011 整例依赖 T-02、T-03。
- [x] T-06 独立复审
  - review，AC-05。依赖 T-05。
- [x] T-07 落地与回填
  - merge，AC-06。依赖 T-06。985 §14 统一沉淀和 W1 签发由 985 负责。

## 9. 复审记录

2026-11-28 stage: new | plan_id: PLAN-1153 | revision: r1 | outcome: pass（方案、入口与分工已核对） | next: 按用户指令停在立项，获开工指令后从 T-01 开始 | evidence: 归档和源核查，尚无实施结果。

2026-11-28 stage: work（首轮，**未完**）| plan_id: PLAN-1153 | plan_revision: r2 | outcome: executing | worktree_path: `D:/autostack/.wt/lang-1153/{auto-lang,auto-ui}` | branch: plan-1153-dev×2 | base_commit: auto-lang `87e8558d4`→`2d404f1ae`、auto-ui `bb1b3d7c` | task_ids: T-01 完成；T-02/T-03/T-04 各有已验证的部分修复，均未闭合 | next_responsible_role: work

**已修复并有用例（AutoLang 侧）**

| # | 规则 | 修复点 | 永久用例（红相已核：去掉实现后 5 例转红、对照仍绿） |
|---|---|---|---|
| 1 | 条件条目值的**嵌套条件**（011） | 文法新增 `age-if-value`（`age-if-then`/`age-if-else` 的值臂先试 `age-if-expr` 再试 wide-ops），`cst/project.rs` 新增 `project_if_branch_value`，条目值、design 值、`ExprKind::If` 操作数、class-list 四处共用 | `plan1153_w1_source_binding.rs` ①③例 |
| 2 | ~~同包私有函数绑定（绑定器放宽）~~ **已回退，未入库** | 试过在 `packages/binding.rs` 放行同包私有函数；它同时打破 4 个已冻结的负面控制（981 `p981_age_package_module_graph_failures_are_named`、980 `p980_style_imported_reference_is_literal`、1064 `module_1064_v_pub_stripped_mirror_is_red`、975 `json975_v_load_module_closure`——“删 pub 的镜像必须不可导入”）。960/981 的可见性合同不动，改由下表第 8 行承接 | 无（对应用例已删） |
| 3 | 中缀数值转换 `x as T`（018） | 文法 postfix-step 增 `r-as + 数值词` 臂（仅 age-package），复用 PLAN-1134 的 `.as(T)` 投影 | 同文件 ③②例 |
| 4 | computed **实参内**的 view-data 读（026） | `age_package.rs` 新增 `inline_view_data_reads`，接到 `cst/frontdoor.rs` 与 `widget_runtime.rs` 两处 computed 降低 | 同文件 ④例 |
| 5 | `math.pow`（011 的 `eval_expr`） | `stdlib/ace/age/math.at` 增 `pow`/`ln`/`exp`（纯 Auto float） | ace-av `plan1153_age_math_pow.rs` ②例（六个值域真执行 + 未登记名拒绝） |
| 6 | 两个 AGE 文法的冻结 ID 重录 | 文法确实变了（第 1、3 行），`plan981_grammar_scope.rs` 按既有做法重录：age-component `38e54991…→20f7af84…`、age-package `aae5ece1…→dc4fb4ef…`；其余 12 个邻居面逐字节不变（该用例实跑通过） | `p981_age_package_grammar_id_is_frozen`、`p981_grammar_ids_match_the_recorded_frozen_values` |

**已修复并有用例（AutoUI 侧，`ace_source_prep.rs`）**

| # | 规则 | 修复点 | 永久用例 |
|---|---|---|---|
| 6 | 026 包面源被 prep 损坏 | `rewrite_package_list_params` 从 `widget ` 起找任意首个 `(`，无参 widget 会一路扫进函数体，把体内每个 `[]` 改成 `List<…>`（实测 `children: List< }>,`、`["db/app">, …]`）。改为只认 `widget <Name>(…)` 自己的参数表 | `plan1153_list_param_rewrite_only_touches_the_widget_signature` |
| 7 | 026 视图内联 lambda | `rewrite_inline_lambda_events` 此前只处理“整行即 lambda”，`onclick: () => { … },`（行尾逗号）与属性括号内同行（`table-head (onclick: () => {…}, text: …)`）都漏改。改为按行内每个出现点处理 | `plan1153_inline_lambda_with_trailing_or_sibling_attributes_is_named` |
| 8 | 011/018 的**应用 helper 导出**（承接第 2 行） | 新增 `promote_app_helper_fns`，挂在 `prepare_store_units` 的非 store 单元段：列 0 的 `fn ` 提升为 `pub fn`。原语言跨单元 `use` 不要求 `pub`（011 `prog_util.at`、018 `fmt.at` 都不写），AGE 绑定器只认导出面；合同不动，由宿主 prep 在内存态补导出。嵌套函数、`view fn`、store 单元不动 | `plan1153_app_helper_functions_are_promoted_for_the_package_face` |

**四例当前状态（修复后，`--project` 入口探针）**

| 例 | 组件入口 `--source` | 包面 `--project` |
|---|---|---|
| 011 | 停在 handler 语句：组件 profile 的分支体不收 `var`/`for`/push/pop（文法只对 age-package 开放，且依赖规则连锁裁剪）；试验性放开会让 age-component 文法编译失败，已回退 | 私有绑定经第 8 行通过；停在 `eval_expr`：`no builtin method is_digit on str`；其后还有 `Str.to_float`、`List<str>.pop`（`stdlib HOF family runs over List<int>`）、view-escape、move-required |
| 018 | `store BooksStore has no checked widget consumer`（路由壳件自身不消费 store；PLAN-111 规则） | **LOADED** |
| 026 | 未重跑 | 停在 `for i, r in .activeRows { table-row (key: "ar-" + i) }` 的 `no local named i`（循环下标用在 `key:` 属性） |
| 007 | 退出 0（基线即如此） | `source.age.style-call`（原入口不含此面，未改） |

**尚未闭合的部分（不充 PASS）**

- 011 两入口都未装载。`eval_expr` 需要三个新内建（`str.is_digit`、`Str.to_float`、`List<str>` 的 `pop`）与两处所有权规则；组件入口还需要扩大 age-component profile 的 handler 语句面。这两项都超出“源码解析与包绑定”的预期范围，**需用户裁定**（见 §10）。
- 018 只在包面装载；登记的 `--source` 入口因路由壳件无 store 消费者被拒。**需裁定**是否接受包面收据，或放宽壳件规则。
- 026 修了两层 prep 缺陷和一层语言缺口后仍有多层未探明。
- V-01～V-05 的真窗收据一条都未取；固定组结果见下。

**提交**：auto-lang `plan-1153-dev` @ `67bfaa803`（基 `2d404f1ae`）；auto-ui `plan-1153-dev` @ `66895499`（基 `bb1b3d7c`）。工作树干净，保留待复审。

**固定组（auto-lang 工作树，`cargo t ace-source ace-syntax ace-av`，预构建 6m16s + 运行 1m49s）**

| 组 | 结果 | 归属 |
|---|---|---|
| ace-syntax | PASS | — |
| ace-source | 1169 跑：1167 过、2 失败、1 跳过 | 2 例均为**基线既有红**（暂存本计划实现后在基线实跑同样失败）：`packages_reject_private_access_const_assign_store_export_and_templates`、`age_package_legacy_list_default_types_match_their_elements` |
| ace-av | 1901 跑：1885 过、16 失败、33 跳过 | 15 例为 131 已登记的缺准备 provider 基线红（`c_provider_1125`×8、`py_lane_probe_1094`×7）；1 例 `sys973_v03_process_spawn_capture_timeout_exit` 在整组并行下 10.06s 超时，隔离复跑两次通过（7.10s / 5.94s），按环境归因，不触及本计划改动 |

新增用例耗时：core `plan1153_w1_source_binding` 6 例合计 0.05s；av `plan1153_age_math_pow` 2 例合计 0.07s；AutoUI `ace_source_prep` 3 例各 <0.01s。

AutoUI `cargo test -p auto-ui-runtime --features ace-bridge --lib ace_source_prep`：84 过、2 失败（即上面的既有红 `p112_normalizes_the_real_025_store_model`、`real_u03_apps_load_through_desktop_bridge`，基线同样失败）。

**V-04 · 007 真窗收据（已取）**：`ace_node_desktop_window.exe --source examples/ui/007-stats-board/src/front/app.at --evidence <json> --instances 1 --hold-ms 4000 --min-frames 2`，二进制由 auto-ui `66895499` + auto-lang `67bfaa803` 构建（2m35s）。结果：**exit 0、`frames_rendered=8`、`errors=[]`**，4 秒。`sessions[0].labels` 读回 `h2: Dashboard`、`span: Campaign Insights`、`span: Campaign Alerts`、`span: 123k`、`span: System Alerts`、`span: 89k`、`span: Promotional Offers`、`span: 3k`、`span: Traffic Distribution`、`span: 175k`、`span: All Traffic`、`span: 14,582` … 共 60 余条；状态行 `dashboard_title=Dashboard`、`stat1_value=123k`。与 104 的登记收据（60 条 label、texts=0）一致。证据 `plan-artifacts/plan-1153/t05-windows/007-source.{json,log}`。
观察（不在本计划范围，未处理）：标签里 `span: n32.5k`、`span: n128` 疑为货币符号被替换成 `n`，属文本渲染面，登记备查。

**V-02 · 018 包面（裁定后推进）**：`--project` 编译与装载通过。开窗需要 018 自己的后端：相对 `/api/books` 先报 `http.client: unsupported url scheme`——示例在 split 拓扑下没有把相对字面量前缀到 split 基址，已在窗口示例补上（auto-ui `plan-1153-dev` 第二个提交）；之后后端日志出现 `REQ GET /api/books`，开窗停在下一层：`global.shared-store: value does not match its checked layout`（`store BooksStore` 的 `.books = Http.get_json("/api/books")` 是无类型动态记录列表，在独立链接的壳件与页面两个 widget 程序之间传递时过不了共享 store 的布局校验，`av-core/src/program_snapshot/store.rs`）。**尚未取得一帧**；这是 018 的新首错，属类型/所有权面。另：对工作树示例目录起 `auto service` 会因组内 auto-lang 与主检出 auto-web 的 `links = auto_web_contract` 冲突失败，主检出目录可用（8080，已停）。

**V-01 · 011 包面（裁定后推进，已取状态级收据）**

实现没有走"新增三个内建"：一个内建要穿过约 20 个文件（AV、native 降低、verify、描述符、指纹），而三处语义都能用已有的受检能力表达，所以放在 AutoUI 的包面 prep（auto-ui `plan-1153-dev` @ `d4673f0e`，`rewrite_missing_text_builtins`）：

| 原写法 | 包面 prep 改写 | 依据 |
|---|---|---|
| `s.is_digit()` / `s.to_float()` | `plan1153_is_digit(s)` / `plan1153_to_float(s)`：纯 Auto helper，用到才嫁接进单元 | 与 `math` 嫁接同一思路 |
| 语句位 `xs.pop()` | `xs.remove(xs.len() - 1)` | 集合方法表本有 `remove`；`pop` 只是标准库包装且只对 `List<int>` 开放 |
| `var x str = xs[xs.len() - 1]` 的下一行 `xs.pop()` | `var x Str = xs.remove(xs.len() - 1)` | 整元素读是视图，不能当值绑定 |
| `xs.push(v.to_string())` | `var __p1153_text Str = v.to_string()` ＋ `xs.push(__p1153_text.move)` | 推入的拥有元素须是整局部 `.move` 或新构造 |

永久用例：`plan1153_text_builtins_are_rewritten_to_grafted_helpers`、`plan1153_read_then_pop_and_pushed_text_become_checked_forms`。`ace_source_prep` 87 过，另 2 例为既有红。

真窗（auto-lang `67bfaa803` + auto-ui `d4673f0e` 构建，二进制 SHA256 `8754db65f81ff402fe0e8d28206e262d199cfcf270c38d8d2e3c42563839e929`）：`ace_node_desktop_window.exe --project examples/ui/011-calculator/src/front/app.at --evidence <json> --instances 1 --hold-ms 9000 --min-frames 2 --script "40:click:0:2,80:click:0:38,120:click:0:34,160:click:0:34,200:click:0:4"`。

- 装载：exit 0、`frames_rendered=50`、`errors=[]`；状态行 15 个 model 字段可读（`mode=basic`、`pbase=DEC`…），Programmer 键盘 43 个动作目标。
- 回放：`SetMode`→programmer（`Ok`），DEC 下 `PDigit` 2、5、5（三次 `Ok`，`pnum_lo` 2→25→255），`PBase`→HEX（`Ok`）。终态 `mode=programmer`、`pbase=HEX`、`pnum_lo=255`、`perr=""`。
- 冻结预期（独立于实现）：十进制 255 = 十六进制 FF。状态侧成立。
- **未直接读回的一环**：显示串（computed `pbig`/`display` 应为 `FF`）没有出现在证据里——包面视图不导出文本叶，`package_states` 里的 `display` 是 model 快照，恒为 `0`。条件分支的成立依据是 `mode`/`pbase` 驱动的视图切换和嵌套条件样式所在视图已可解析，不是画面读回。
- 反控：外包私有访问具名拒绝由 core `p1153_cross_package_private_function_is_still_rejected` 覆盖。

**V-01 · 011 组件入口 `--source`：未装载，差距已逐项列明。** 视图本身已可解析（含嵌套条件样式）；剩下四项都是组件面没有的能力：① 模块级函数体里的 `while`/`break`（文法不收）；② `List<str>`（`element type str is not in the 822 element domain`）；③ `xs.remove(…)` 这类列表变更语句（`AGE expression statements must perform a unit effect`）；④ `math.pow`（组件面只给 `math.round` 铸了 f64 执行体，前门不收 `float`）。这与 981 把组件面 fail-closed 的理由一致。待裁定是否按 018 的口径以包面收据结案。

**裁定后的其余状态**：011 的三个内建、所有权规则已在包面解决（见上）；组件面 handler 语句未开工；026 未再推进。

**第三轮（011 组件入口的裁定未获回复；先推进不依赖它的工作）**

| 项 | 结果 |
|---|---|
| 011 `--source` | 未推进，待裁定（§10 第 4 项） |
| 026 | 修一层：**惰性 view-data 字面量循环体**里的属性/条件表达式此前被当作普通检查压入，整包以 `no local named i` 拒（`cst/frontdoor.rs` 的 `collect_item_exprs`，auto-lang `plan-1153-dev` @ `7153c78bf`，用例 `p1153_view_data_loop_body_referencing_loop_names_compiles`）。026 随之从 914 行推进到 **926 行**：`for i, r in .activeRows { … if r.col5 == … { text r.col5 {} } else if … {} else { text r.col5 {} } }` 的 `no local named r`。**未能缩小**：在 core 里试了七种最小形（条件/else-if 链/带 `||` 的链/带 `key` 的行/循环嵌在条件里/带样式的三分支/子元素属性），经 `compile_age_package` 与 `compile_age_package_widget_runtime` 两条路径全部通过。下一步需要能报出"失败的隐藏函数名"的诊断，而不是继续按文本删除猜测 |
| 018 | 未推进（仍停在共享 store 布局校验） |
| 固定组 | `cargo t ace-source ace-syntax ace-av`（frontdoor 改动后重跑）：ace-syntax PASS；ace-source 1168 过、2 失败（基线既有红两例）；ace-av 1886 过、15 失败（`c_provider_1125`×8、`py_lane_probe_1094`×7，缺准备 provider）。**无新增红** |

**第四轮（2026-11-29）**

诊断：临时在解析器里记录"当前函数名"（已撤，未入库），确认 926 行的失败函数是 `__age_p_hidden_val_0_111`——惰性循环体里元素的 **label** 在 `loops` 为空时被归为 `Value` 检查压入普通桶（`cst/frontdoor.rs` 的 `collect_item_exprs`）。随后两处修复（auto-lang `plan-1153-dev` @ `49887ea37`，用例 `p1153_inert_labels_and_nested_view_data_reads_compile`）：

| 首错 | 根因 | 修复 |
|---|---|---|
| 926 行 `no local named r` | 惰性循环体元素的 label 被当普通值检查 | label 也在惰性时跳过 |
| 951 行 `no local named self` | `f"${.schemaColumns.len()} Columns"`：嵌在调用里的 view-data 读没有内联，只有裸字段才内联 | `hidden_value_fn` 与子组件属性值两处改为先整体 `inline_view_data_reads` |

026 现停在 **560 行 `no local named self`**，已在 core 缩出最小复现（`plan-artifacts/plan-1153/repro/026-computed-read-in-handler.md`）：handler 里读一个 computed（其表达式又读 model 字段 `.kw`）即触发，诊断落在 computed 定义处；对照（空 handler、只赋值、视图循环读同一 computed）都通过。线索指向 `widget_runtime.rs` 约 388 行 `runtime_computed_name` 路径的再次发射。未修。

发现另一面（未处理）：记录列表字面量本身若进检查函数会报 `source.internal: internal adapter error … no accepted case expr.list_new`——view-data 内联到需要求值的检查函数时可能撞上，届时要改为不在检查里物化字面量。

固定组（`49887ea37`）：ace-syntax PASS；ace-source 1169 过、2 失败（基线既有）；ace-av 1886 过、15 失败（缺准备 provider）。无新增红。

**第五轮（2026-11-29，只做定位，无代码改动）**

对上面 `026-computed-read-in-handler.md` 的复现加了临时的"当前函数名"诊断（已撤）：失败的是 **handler** 的两个检查函数 `__age_p_hidden_hv_0_1` 与 `__age_p_hidden_runtime_handler_0_1`，不是 computed 的再次发射——上一轮的线索不成立，据此更正。

实际缺口：包面 handler 检查函数用的是 `FieldBinding::Local`（或 `WidgetLocal`），而 computed 读的绑定 `FieldBinding::computed_read` **只对 `StateFnAt` 实现**（返回对 computed 函数的调用）；`Local` 下返回 `None`，`.active` 原样留下 `self.active`，于是 `no local named self`。视图侧（`StateFnAt`）读 computed 正常，所以此前所有视图循环的探针都通过。

修法需要选：① 给 `Local` 绑定补 computed 读——把 computed 的值表达式就地内联进 handler（需要遍历 `ComponentStmt` 全部变体做深度替换，并处理 computed 互相引用）；② 让包面的 handler 检查函数改用 `StateFnAt` 绑定（影响所有 handler 的字段重命名，波及面更大）。两者都还没有动手。

**第六轮（2026-11-29）**

**当前阻塞（2026-11-29，待用户裁定）**：026 的记录字面量定型与 018 的共享 store 布局都是类型/所有权面的问题。已向用户提议移交 1154，**两次询问未获回复**。在得到裁定前不继续往 026/018 加改动，也不擅自把验收行移交——`blocked`。解阻动作：用户选择 (a) 两项移交 1154，验收行保留并绑定其交付，本计划进入 T-06；(b) 留在本计划继续修。

**用户裁定：011 按包面收据结案**（第四次询问得到回复）。`--source` 还差的四项组件面能力（函数体 `while`/`break`、`List<str>` 元素域、列表变更语句、`math.pow` 的 f64 执行体）不在本计划内做，归入 §10 的具名债务。V-01 以包面状态级收据为准，显示串 `FF` 未读回这一环照记。

026 本轮：

- 已修并有用例：包面 handler 会内联 computed 的值表达式，但该表达式自己读 view-data 时（026 的 `filter_tree(.dbNodesFull, .treeFilter)`）把未绑定的 `self` 带进 handler——`inline_package_handler_computed_members` 先对这些读做字面量内联（auto-lang `plan-1153-dev`，用例 `p1153_handler_reading_a_view_data_computed_binds`）。
- **它不是 026 当前首错的原因**。026 的 `activeRows` 是 model 里的无类型列表字段（`activeRows = []`，按 view-data 承载），不是 computed。真实缺口另有最小复现：

      model { var rows = []  var kw str = "" }
      on { .Reorder -> { var n int = .rows.len() } }     // no local named self

  同一 handler 里只赋值、以及 `for r in .rows`，此前就能过；`.rows.len()`、`.rows.push(1)` 这类读失败。原因在 handler 检查函数：按需物化的 view-data 局部（`let __age_vd… = init`）已经发出，但把 `.name` 解析到该局部的表里只放了形参。
- 试过直接把这些局部补进那张表：最小复现转绿，但打破了 2 个既有用例（`p105_handler_for_structure_and_named_reject`、`p105_list_index_expr_projects`），且在 `compile_age_package` 路径下仍红。**已回退，未入库**。需要先弄清那两例为什么依赖"`.x` 不被 view-data 局部解析"。

**第七轮（2026-11-29）**

先回答上一轮的问题：`p105_handler_for_structure_and_named_reject` 与 `p105_list_index_expr_projects` 冻结的是 PLAN-105 的两条**待定面**——handler 里**迭代** view-data 列表（`for r in .rows`）和**取下标**（`.rows[0]`）必须具名拒绝。上一轮"把物化局部补进解析表"让这两处也绑定，所以破坏合同。结论：view-data 读不能整体绑定，修法分开。

| 首错 | 修法 | 提交 / 用例 |
|---|---|---|
| 026 的 `activeRows` 是无类型 `= []`，被归成 view-data，handler 读它未绑定 | 它被 handler 写入（`.activeRows = sl` ×多处），是状态不是展示数据：prep 把"被 handler 写入的无类型 `= []`"改写成 `List = []` | auto-ui `plan-1153-dev` @ `3911fc58`，`plan1153_handler_written_untyped_list_fields_become_model_lists` |
| handler 里 `filter_tree(.dbNodesFull, kw)`、`toggle_id(.dbExpanded, id)` 这类读未绑定 | 包面此前**完全不跑** view-data 读改写。新增包面变体 `rewrite_package_handler_view_data_reads`：只改非待定面的读（调用实参、方法接收者、赋值右值），迭代式与下标基座保持原样 | auto-lang `plan-1153-dev` @ `2179bbe27`，`p1153_package_handlers_bind_view_data_reads_outside_the_pending_surfaces`（含两条待定面的反控） |
| `.activeRows = sl` 之后同一 handler 还读 `sl`（`mir.use-after-move`） | 列表局部移入字段后，余下的读改指字段（同一列表，语义不变）；仅整行移动语句、`var x = []` 局部、且之后未重新赋值 | 同 auto-ui `3911fc58`，`plan1153_reads_of_a_moved_list_local_retarget_the_field` |

core 1053 例全过（含两条 p105 冻结用例）；AutoUI `ace_source_prep` 除既有 2 红外全过。

**026 现停在**：`verify widget runtime MIR in …runtime_handler_0_23: mir.list-type: list-push value 20 != element type 12`——handler 用 `var sl = []` 收集来自不同表（customers、products…）的记录行，列表局部按第一种记录定型，再推入另一种记录被拒。这是**动态列表元素类型**的问题（类型/所有权面），不是解析或绑定，与 1154 的职责相邻。未修。

触发点（prep 后的 app 单元 710–713 行）：`var r = { id: newId, col1: …, col5: "N/A" }` 之后 `.customers.push(r)`、`.activeRows.push(r)`——记录字面量 r 是一个新的匿名记录类型（20），与 `.customers` 的元素类型（12）不同名；且 r 被推入两次。这需要"结构相同的记录字面量可按字段兼容定型"的规则，属于类型面。**建议移交 1154（AV 类型与所有权）**，026 的 V-03 行保留并绑定该交付；是否这样处理待用户确认。

**磁盘**：本轮中 D 盘一度写满（`磁盘空间` 构建失败）。本计划自有三个构建目录共约 36GB（窗口 target 12GB、auto-lang target 3.9GB、ace target 19GB）。已删除窗口 target（可重建，约 3 分钟），删后空闲 21GB。其它目录未动。

**V-05 正反控对账（2026-11-29）**

计划的 V-05 要求 011、018、026 各有最小合法邻例、一个错误输入，以及受影响的已有例。逐条对账如下（都是已提交、已实跑的用例；core 1053 例、av 新增 2 例、AutoUI prep 除既有 2 红外全过）。

| 例 | 最小合法邻例（正控） | 错误输入 / 边界（反控） | 受影响的已有例 |
|---|---|---|---|
| 011 | `p1153_nested_conditional_value_projects_as_an_if_operand`、`…_then_arm_accepts_a_nested_conditional`；`plan1153_text_builtins_are_rewritten_to_grafted_helpers`、`…_read_then_pop_and_pushed_text_become_checked_forms`、`plan1153_app_helper_functions_are_promoted…` | `p1153_single_conditional_value_keeps_its_literal_arm`（单层不受影响）；`p1153_unknown_math_name_is_still_rejected`（未登记的 `math.*` 仍拒）；prep 用例里断言"无相关方法时逐字节不变""取值处的下标读不动" | `p107_package_chart_math_uses_the_checked_stdlib`、981 的可见性用例（**未改**，绑定器合同保持）、016/026 用 `pub fn` helper 的既有路径 |
| 018 | `p1153_infix_numeric_cast_parses_in_the_package_face` | `p1153_infix_cast_to_a_non_numeric_word_is_a_syntax_error`（`x as labels` 仍拒，且是语法错） | PLAN-1134 的 `.as(T)`/`.to(T)` 用例（同一投影） |
| 026 | `p1153_computed_argument_reads_of_view_data_are_inlined`、`…_view_data_loop_body_referencing_loop_names_compiles`、`…_inert_labels_and_nested_view_data_reads_compile`、`…_handler_reading_a_view_data_computed_binds`、`…_bind_view_data_reads_outside_the_pending_surfaces`；prep 的 `plan1153_list_param_rewrite_only_touches_the_widget_signature`、`…_inline_lambda_with_trailing_or_sibling_attributes_is_named`、`…_handler_written_untyped_list_fields_become_model_lists`、`…_reads_of_a_moved_list_local_retarget_the_field` | 同一用例内的断言：迭代 `for r in .rows` 与下标 `.rows[0]` 仍具名拒绝；"纯展示的无类型列表不动""普通字符串内的 `sl` 不动""局部之后被重新赋值则不改" | **PLAN-105 两条冻结用例** `p105_handler_for_structure_and_named_reject`、`p105_list_index_expr_projects`（第二轮修法曾打破它们，回退后改用按位置区分的修法，现通过）；PLAN-1072/981 的样式与文法 ID 用例 |

**后续各批的红相复核（2026-11-29 补做）**。做法：把该批提交改动的实现文件退回它的上一版（测试保持现状），跑 `plan1153` 用例，再恢复。

| 批 | 提交 | 退回实现后 | 结论 |
|---|---|---|---|
| 惰性循环体的属性/条件 | `7153c78bf` | `…_view_data_loop_body_referencing_loop_names_compiles` 转红（另有两例依赖它，一并红） | 成立 |
| 惰性 label ＋ 嵌套 view-data 读 | `49887ea37` | `…_inert_labels_and_nested_view_data_reads_compile` 转红（另一例依赖它） | 成立 |
| handler 内联 computed 的 view-data 读 | `f52cc40c2` | **用例仍绿**；全量 core 1053 例在去掉它后也全绿 | **没有可区分的 oracle** |
| 包面 handler 的 view-data 读 | `2179bbe27` | `…_bind_view_data_reads_outside_the_pending_surfaces` 转红 | 成立 |

第三批的问题：它的路径被第四批完整覆盖。按"没有 oracle 的改动不留在树里"处理——已撤掉该实现（auto-lang `plan-1153-dev` @ `e52d0df77`），行为用例 `p1153_handler_reading_a_view_data_computed_binds` 保留并注明由第四批承担。撤后复核：core 1053 例全过；原 026 仍停在同一个位置（`runtime_handler_0_23` 的 `mir.list-type`），011、018 的包面装载不变。

AutoUI 侧的红相复核（2026-11-29 补做）。prep 的私有函数被用例直接调用，退回实现只会让测试编译失败，所以改用另一种做法：逐个**断开 prep 里的调用点**（函数保留），在真实例上重放，看首错是否重现。

| 断开的调用点 | 011 `--project` | 026 `--project` |
|---|---|---|
| `promote_app_helper_fns` | `source.module-private: private function app::prog_util.pdigit_val`（原始首错重现） | 不变 |
| `rewrite_missing_text_builtins` | `no builtin method is_digit on str`（重现） | 不变 |
| `type_handler_written_list_fields` | 不变 | 564 行 `no local named self`（重现） |
| `retarget_moved_list_locals` | 不变 | `runtime_handler_0_0: mir.use-after-move`（重现） |

四处都是必要的：断开任何一处，对应的真实首错就回来；全部接上时 011 装载、026 停在当前已知位置。`rewrite_package_list_params` 与 `rewrite_inline_lambda_events` 是函数内的缺陷修复，无法用断开调用点的方式复核——它们的依据是修复前的损坏产物（`children: List< }>,` 等）与 T-01 的原始首错 `expected fn, found widget`。

**第八轮（2026-11-29，健康检查与同步 master）**

健康检查：两仓工作树无残留调试代码（`ZZ1153`、临时 `eprintln!` 均为 0）；改动文件的 rustfmt 漂移与各自基线相同（唯一 +1 的是 `plan981_grammar_scope.rs`，重录文法 ID 的注释行）。

**master 已前进**：PLAN-1154（AV 类型与所有权）在工作期间合入并归档，改了 `resolve.rs`、`age_component.rs`、`mir_verify` 等；auto-ui master 新增 `38a40b7a`（纯 store 单元 helper 的 `str` 结果归一为 `Str`）。两个计划分支已变基到当前 master：

- auto-lang `plan-1153-dev`：基 `7f89e1358`，6 个提交重放为 `123678bb5…6dc1759eb`，另有 `d5493a47d`。`plan981_grammar_scope.rs` 冲突——1153 与 1154 各自重录过 age-package 文法 ID，合并后重算：age-package = `77cf35fc…`（叠在 1154 的 `401f6a19…` 之上），age-component 的 `20f7af84…` 与其余邻居不变。
- auto-ui `plan-1153-dev`：基 `38a40b7a`，4 个提交无冲突重放。

变基后复核：

| 项 | 结果 |
|---|---|
| core conformance | 1060 过、0 失败（含 1154 新增用例） |
| AutoUI `ace_source_prep` | 89 过、2 失败（既有红两例） |
| 007 `--source` 真窗 | exit 0、7 帧、`errors=[]`、60 条 label（`Dashboard`/`123k`…） |
| 011 `--project` 真窗 | exit 0、12 帧、`errors=[]`；五事件 `Ok`，终态 `pbase=HEX`、`pnum_lo=255` |
| 018 `--project` | LOADED（开窗仍停在共享 store 布局） |
| 026 `--project` | 与变基前相同：`runtime_handler_0_23` 的 `mir.list-type` |

窗口二进制 SHA256 `56c218c237585431cc3c25145648c7eb31b2d5e41c19282779d18a55de9b6fab`（auto-lang `d5493a47d` + auto-ui 变基后分支）。证据 `plan-artifacts/plan-1153/t05-windows/{007-source,011-v01}-rebased.{json,log}`。

固定组（变基后重跑）：ace-syntax PASS；ace-source 1178 过、2 失败（既有红两例）；ace-av 1888 过、16 失败——15 例为已知缺准备 provider，另 1 例 `stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit` 在整组并行下超时（8.48s），隔离复跑通过（4.59s）；按环境归因，不触及本计划改动。

**"移交 1154"的提议已不成立**：1154 已归档（`cb7419b0f` 归档、`24ab823a1` 合并报告，并已回填 985 的 W1 行）。026 的记录字面量定型与 018 的共享 store 布局如果要离开本计划，需要一个新的计划或并入另一个在途计划——去向仍待用户裁定；本计划保持 `blocked`。

**路径对账**：诊断探针 `zz1153_probe.rs` 只存在于 AutoUI 工作树且未入库，提交前已删除；窗口二进制的 target 曾放在 `D:/autostack/.wt/lang-1153/target-ui`（不在计划目录内），收尾时删除，需要时约 2.5 分钟重建。其余材料都在 `plan-artifacts/plan-1153/`。

**第九轮（2026-11-29，用户回复「继续」：留在本计划内修完，解除 `blocked`）**

第八轮的两个阻塞是**同一个不一致**的两面：执行面把动态行的字段读固定走「`Dyn` → 对象 → 按名取字段」，隐含要求动态列表里的行装的都是对象；而行的实际装法有三种来源——模型字面量/对象字面量是**裸对象**，从记录列表复制出来的行是**装箱的记录**，记录列表的元素是**记录**。修在执行面与降低层，每层都有红绿用例（`crates/av/tests/cases/plan1153_dynamic_rows.rs`）。

| 层 | 首错（真窗） | 修法 | 提交 / 用例 |
|---|---|---|---|
| 记录列表 ← 动态列表整体写回 | `mir.list-type: list-push value != element type`（装载期） | 推入记录元素列表时按来源值分流：记录原样、对象按字段投影成记录、`Dyn` 按是否装对象分支 | `6b9ce135e` / `…_join_a_record_list_and_keep_their_fields` |
| 视图表体 `for i, r in .activeRows { r.col1 }` | `DynTypeMismatch` @ `r` | **取对象的那一步**容忍装箱的记录：按描述符的字段名逐字段装箱呈现为对象，装箱进去的值不变 | `eb7e8ff13` / 同上（视图读回）＋ `…_a_packed_record_round_trips_as_its_record` |
| `filter_tree(.dbNodesFull, …)` 读字面量行的字段 | `dyn-take operand holds object (admission violation)` | 取对象时接受裸对象（与 `ObjectGet` 既有的容忍一致） | `48061a769` / `…_a_helper_reads_rows_of_a_literal_list_by_field` |
| `filter_tree(nd.children, kw)` 把行里的嵌套列表交给 `List` 参数 | `DynTypeMismatch`（`List(Object)` → `List(Dyn)`） | 物化时裸对象元素装箱成 `Dyn(Object)` | `9446e416b` / `…_a_nested_row_list_hands_off_to_a_list_parameter` |
| 018 共享 store 同步 | `global.shared-store: value does not match its checked layout` | store 值模型补对象行（键为标量、与值成对），恢复时按布局装箱 | `c809df9d5` / `…_a_shared_store_carries_its_object_rows_across_sessions` |

**第二层最初的做法是错的，已由复审推翻（下方 R1）。** `4135a2b3f` 在装箱处把记录直接转成对象（"动态列表里的行从此一律装对象"），改变了每一个装箱记录的表示：记录经动态列表中转后**取不回自己的记录类型**（`DynTypeMismatch`，改前能取回）。改为读侧容忍后装箱处恢复原样。第三、四层是既有缺口，在两个提交上都能单独复现，不是本计划引入的回归。

宿主侧另修一处（auto-ui `d4c7a7af`）：包面会话的 `last_states` 装载时为空，SQLite 宿主桥派发前取不到状态快照、整条消息静默不镜像——`--sqlite-db` 的 026 窗口只记下 seed。快照改为回退读引擎当前真值（同文件的动作开关已是这个做法）。

**真窗收据（最终二进制：auto-lang `a368de41a` + auto-ui `d4c7a7af`，均已变基到当前 master；SHA256 `b66cc1d2261d740358d3c367e3cdcd32eb583e44ebb50a9a8de4fc2d778af23c`；证据 `plan-artifacts/plan-1153/t05-windows/`）**

包面的视图文本在证据的 `frames[i].labels` / `texts`（壳件）与 `routes.page.frames[i]`（路由页）里，不在 `sessions[].labels`。前几轮说"显示串未读回"是看错了位置——更正见下表 011 行。

| 收据 | 命令要点 | 结果 |
|---|---|---|
| V-04 · 007 `--source` | `--hold-ms 4000 --min-frames 2` | exit 0、41 帧、`errors=[]`、60 条 label（`007-source-final`） |
| V-01 · 011 `--project` | `--hold-ms 9000` ＋ 五次 click 回放 | exit 0、45 帧、`errors=[]`；`SetMode`→programmer、`PDigit` 2/5/5、`PBase`→HEX；终态 `pbase=HEX`、`pnum_lo=255`、`perr=""`。**帧标签读回 `DEC  255`、`HEX  FF`、`BIN  11111111`、`OCT  377`**——前几轮记为"未直接读回的一环"至此闭合，冻结预期 255 = FF 在画面上成立（`011-v01-final`） |
| **V-03 · 026 `--project`** | `--sqlite-db <新库> --hold-ms 6000 --min-frames 2 --script "1:send:0:SaveNewRow:0,3:send:0:CommitTx:0"`，另一场把 `CommitTx` 换 `RollbackTx` | 两场各 exit 0、38/39 帧、`errors=[]`。派发读回：`SaveNewRow` → `txStatusMsg="1 row staged for insert (Uncommitted: 1)"`、`dirtyCount=1`；`CommitTx` → `"✓ Transaction COMMITTED…"`、`dirtyCount=0`；`RollbackTx` → `"↺ Transaction ROLLED BACK…"`。桥事件：`SaveNewRow{sql: INSERT INTO customers …, ok: true, affected: 1, in_tx: true}` → `CommitTx{ok}` / `RollbackTx{ok}`。帧标签里有表体行（客户电话 `(604) 555-4729` 等）与事务状态文案。独立 SQLite 连接：提交场 **16 行**（新行 id=16），回滚场 **15 行**（新行不存在）（`026-v03-CommitTx` / `026-v03-RollbackTx` 的 `{json,log,db}`） |
| **V-02 · 018 `--project`** | `AUTO_UI_BACK_TOPOLOGY=split --hold-ms 6000 --min-frames 2` | exit 0、36 帧、`errors=[]`、`backend_wakes=2`（`REQ GET /api/books`）、`routes.error=None`。壳件标签 `Library`、`Settings`、`📖 AutoRead`；**路由页 `/`（bookshelf）帧**：文本 `＋ Add Book`、`▶ Rivers of Time · 33%`，标签 `Library`、`3 books`、`The Silent Garden`/`Ada Lin`/`0%`、`Rivers of Time`/`M. Hartwell`/`33%`、`The Last Lighthouse`/`J. Okada`/`100%`，8 个动作，`book_count=3`、`cont_label="33%"`、`has_continue=true`（`018-v02`） |

018 到这一步连续修了三层，都由复审查出（下方 R2–R4）：路由页的书架此前**根本没编译过**，窗口的 `errors=[]` 掩盖了它——真实结果记在证据的 `routes.error` 里。

收据的边界，如实记录：026 的 `send` 脚本步只收数值载荷，新行的四个文本字段取默认空串（插入行为 `(16, '', '', '', '', 'N/A')`）——提交/回滚由行的存在与否判定，不受影响。018 另外三条路由**未通过**，见债务 D-1153-04。

**固定组（`a368de41a`，`python scripts/fixed-tests.py ace-source ace-syntax ace-av`）**：ace-syntax PASS；ace-source 1178 过、2 失败（既有红两例）、1 跳过；ace-av 1900 过、15 失败（131 已登记的缺准备 provider：`c_provider_1125`×8、`py_lane_probe_1094`×7）、33 跳过。**无新增红**（ace-av 比上一轮多 6 例，即本计划新增用例）。过程记录：`kv_zip_1064::v03_kv_wire_oracle_and_reopen_av` 在两次与其它构建并发的整组运行里各超时一次（10.6s / 11.0s），隔离复跑六次全部通过（2.6s–11.1s），无并发的整组复跑两次都回到 15 例基线；按环境归因（并行争用），不触及本计划改动。日志 `t01-base-r9` … `t01-base-r13{,-prepare}.log`、`t01-base-r10b-av.log`、`t01-base-r9b-av.log`、`t01-base-r9-av-isolated.log`。

AutoUI `cargo test -p auto-ui-runtime --features ace-bridge --lib -- ace_source_prep`：93 过、2 失败（`p112_normalizes_the_real_025_store_model`、`real_u03_apps_load_through_desktop_bridge`）。**这两例在当前 master `fae71113` 上同样失败**（本轮用 master 主检出实跑复核），是既有红。`p104_007_real_window_labels_from_state` 是需要 `AUTO_UI_ACE_NODE_E2E=1` 的真窗用例，按其口径单开窗口实跑通过（4.77s）；不开开关时它在 master 上同样以 "not scheduled" 退出，不是失败。

**路径对账**：本轮没有新增散落目录。为取收据建了三个构建目录，都在计划材料范围内、随收尾删除：`plan-artifacts/plan-1153/target-ui`、`plan-artifacts/plan-1153/target-ui-master`（为在 master 上复核既有红），以及 auto-ui 工作树自带的 `target/`（`p104_007` 用例要求二进制在检出内的默认位置）。诊断用的 `zz1153_probe*.rs` 与运行时的临时 `ZZ1153` 打印均未入库、已全部撤销。

**复审记录（T-06，2026-11-29）**

`stage: review | review_scope: final | plan_id: PLAN-1153 | plan_revision: 3`

- **reviewer_identity / limitations**：与实现同一会话（未获授权另开独立上下文）——不构成独立复审者；裁决一律由工件重建（提交、用例、真窗证据、固定组日志），不采信执行摘要。本条限制如实计入。
- **worktree / branch / reviewed_commit**：auto-lang `D:/autostack/.wt/lang-1153/auto-lang`，`plan-1153-dev` @ `a368de41a`，base `7a5eb7b7e`（当前 master），17 个提交，工作树干净；auto-ui `D:/autostack/.wt/lang-1153/auto-ui`，`plan-1153-dev` @ `d4c7a7af`，base `fae71113`（当前 master），5 个提交，工作树干净。两仓均在本轮变基，无冲突；重叠文件 3 个（`age_component.rs`、`ace_node_desktop.rs`、`ace_source_prep.rs`），变基后全部证据重取。
- **dependency_revisions**：auto-web / auto-down 同组 detached（未改动）。
- **spec_inputs**：`docs/specs/ace-migration/m2-autoui.md` @ `cca5ceb4…`；`docs/specs/ace-migration/m2-dynamic.md` @ `c5274672…`（均为 master 当前内容，本计划尚未写入）。
- **source identity**：`examples/ui/**` 在两仓分支上零改动（`git diff --stat <base>..HEAD -- examples/ui` 为空），四例都是原源装载；改动只在语言仓与宿主（prep、桥、窗口示例）。

**发现（按严重度）**

| ID | 类别 | 严重度 | 内容 | 处置 |
|---|---|---|---|---|
| R1 | 新回归（第九轮引入） | 高 | `4135a2b3f` 在装箱处把记录转成对象，记录经动态列表中转后取不回记录类型（`List<Row>` → 动态列表 → `out[0]` 取 `Row`：改前 `back=a`，改后 `DynTypeMismatch`） | 已修（`eb7e8ff13`，改为读侧容忍）；用例 `…_a_packed_record_round_trips_as_its_record` |
| R2 | 验收未达（V-02） | 高 | 018 窗口 `errors=[]`，但 `routes.error` 记着路由页 `/` 编译失败（`no builtin method to_string on receiver type Dyn`）——书架页从未渲染，"内容标签能读回"不成立；第九轮初稿的"V-02 已取"是错的 | 已修（`90e757882`）；用例 `…_to_string_on_a_dynamic_field_displays_it` ＋ 带实参仍拒的对照 |
| R3 | 验收未达（V-02） | 高 | 下一层：`pct(.cont_progress)` 报 `expected f32, found i32`——legacy widget 的 int↔float 提升没覆盖**调用实参** | 已修（`cd4489d41`）；用例 `…_an_int_argument_widens_to_a_float_parameter_in_a_legacy_widget` ＋ 普通 `node` 仍严格同型的对照 |
| R4 | 验收未达（V-02） | 高 | 再下一层：`pct(b.progress)` 运行期陷阱——装箱的整数交给 float 形参，动态层没有加宽规则 | 已修（`a368de41a`）；用例 `…_a_dynamic_integer_widens_to_a_float_parameter` ＋ 收窄仍陷阱的对照 `…_a_dynamic_float_does_not_narrow_to_an_int_parameter` |
| R5 | 范围外（债务） | 中 | 018 另三条路由未通过：`/book/:id`、`/book/:id/chapter/:ch` 在路由页车道报 `source.syntax: expected fn, found widget`；`/settings` 报 `store BooksStore has no checked widget consumer`（PLAN-111 规则，第七轮已记） | 登记 D-1153-04；V-02 的可观察验收（≥1 帧、`errors=[]`、标题与内容标签读回）由 `/` 满足 |
| R6 | 范围外（债务） | 低 | 同一 handler 两次调用同一 helper 被绑定期拒绝（`no local named self`）；另：handler 循环体里读 model 字段同样报 `no local named self` | 登记 D-1153-03；011/018/026 的装载路径不经过它 |

R1 的教训：动态值的**表示**不该为读侧的便利而改；读侧按目标类型呈现即可。

**acceptance_results**

| AC | 结果 | 证据 |
|---|---|---|
| AC-01 | pass | core `plan1153_w1_source_binding` 10 例（0.08s）；011 `--project` 真窗含帧标签 `HEX  FF`；外包私有访问反控 `p1153_cross_package_private_function_is_still_rejected` |
| AC-02 | pass | V-02（018，见上表，路由页 `/` 标签读回）；V-03（026，提交 16 行 / 回滚 15 行，桥事件齐全） |
| AC-03 | pass | 007 `--source` 真窗 60 条 label；`p104_007_real_window_labels_from_state` 以 `AUTO_UI_ACE_NODE_E2E=1` 实跑通过 |
| AC-04 | pass | V-05 对账表见第七轮；本计划新增用例 core 10 ＋ av 13 ＋ AutoUI prep 8，全部 <0.2s（整批 0.08s / 0.21s / 3.82s），无超过 10s 的新用例；固定组无新增红 |
| AC-05 | pass（带上述局限） | 本记录 |
| AC-06 | 待 merge | 落地核验、沉淀、回填、归档 |

**test-cost**：新增用例逐例实测耗时均在毫秒级（av 13 例合计 0.21s，core 10 例 0.08s）；无新用例超过 10s；无例移入 PERF 或加 ignore。日常组不隐式构建：固定组先 `--prepare-only`，准备清单绑定源码身份（本轮因改了 `resolve.rs` 重准备一次，`ac` 工具冷编译约 10 分钟，属显式准备而非日常路径）。

**health**：两仓分支新增行里 `ZZ1153`/`eprintln!`/`println!`/`dbg!`/`todo!`/`unimplemented!` 计数为 0；新增文件 rustfmt 零漂移；改动到的既有非整洁文件（`av.rs` 32→31、`resolve.rs` 139→139、`hir_adapter.rs`）漂移数不增；新增代码无编译警告（`av.rs:8813` 的 `unused variable` 为 11-24 既有代码，非本计划）。

**pending_closeout_gates**：merge 自有的统一回归（变基后冻结的 `cargo t ace-source ace-syntax ace-av` 并集已在 `a368de41a` 上跑过，输入未变可复用）；规格沉淀 SD-01/SD-02；985 §5 与债务台账回填；`plan-artifacts/plan-1153` 删除。

**outcome: final `pass`（reviewer 与实现同会话的局限如上）| next: merge**


**合并回执（T-07，2026-11-29）**

`receipt: PLAN-1153:r3`

| 检查点 | 证据 |
|---|---|
| `prepared` | 复审基线 auto-lang `plan-1153-dev` @ `a368de41a`（基 `7a5eb7b7e`）、auto-ui @ `d4c7a7af`（基 `fae71113`）；冻结的规格增量 SD-01/SD-02（r3）。交付提交在复审提交之上只多一个纯文档后代（规格沉淀），实现与依赖未变 |
| `landed` | auto-lang：开发分支变基到 master `ae32f5f9b`（其间 master 只多了两个纯文档提交），`git range-diff` 18/18 个提交均为 `=`（补丁等价）；`git merge --ff-only` 后 master 尖端 = 交付提交 **`89550449c`**，无合并提交。auto-ui：`git merge --ff-only`，master 尖端 = 交付提交 **`d4c7a7af`**。`experimental/` 与 `stdlib/` 在复审提交 `a368de41a` 与交付提交 `89550449c` 之间逐字节相同（`git diff --stat` 为空），故固定组与真窗收据对交付提交有效、未重跑 |
| `canonical_verified` | `docs/specs/ace-migration/m2-autoui.md` @ `f3f8ee66…`（新增「PLAN-1153 的 W1 源码解析与包绑定补接收」节）；`docs/specs/ace-migration/m2-dynamic.md` @ `e8050092…`（新增「动态行：装法、读侧容忍与无损加宽」节）；均在交付提交 `89550449c` 内 |
| 回填 | 985 §5：r38 的 011 行补「包面已收」、新增「PLAN-1153 处置注记」（`a6dcc22fc`）；债务台账新增 D-1153-01、D-1153-03、D-1153-04，并把 D-1155-01 的 owner 由「PLAN-1153（在途）」改派为待定（1153 范围不含 012；归档时按其复现命令实跑仍退出 4、同一报错） |
| `archived` | `docs/plans/archive/1153-age-w1-source-parsing-and-binding.md`，`status: archived`，`completion_kind: delivered`；任务 T-01～T-07 共 7 项、7 项已勾；归档提交 `663eb2a4c`，清理回执随后一个提交 |
| `cleaned` | `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 对 `D:/autostack/.wt/lang-1153/{auto-lang,auto-ui,auto-web,auto-down}` 四个均输出 clean；四个工作树 `git status` 干净、未合并提交数 0、HEAD 均已包含在各仓 master；`git worktree remove` 四个全部成功，`git branch -d plan-1153-dev`（auto-lang @ `89550449c`、auto-ui @ `d4c7a7af`）成功，组目录 `D:/autostack/.wt/lang-1153` 已删。`D:/autostack/plan-artifacts/plan-1153/`（约 42GB，其中两个 cargo target 占 33GB＋8.6GB）在记录折叠进本文件后整目录删除，删除前 wt-guard 输出 clean；D 盘可用空间 93GB → 135GB。登记表 `plan-artifacts/.retention/policy.json` 追加本计划的 merge closeout（action=deleted、outcome=delivered/archived、无 artifact hold）；该 scope 开工时未登记（当时漏了），已一并记入。构建中间产物随工作树与 scope 删除，未回收。 |

`stage: merge | plan_id: PLAN-1153 | plan_revision: 3 | outcome: pass（delivery、canonical、archive、clean 四项均已核验）| delivery_commit: auto-lang 89550449c, auto-ui d4c7a7af | archive: docs/plans/archive/1153-age-w1-source-parsing-and-binding.md | cleanup: 四个工作树、两个分支、组目录与 plan-artifacts/plan-1153 均已删除`

**未闭合、已具名的项**（不随归档消失）：D-1153-01（011 `--source` 四项组件面能力）、D-1153-03（同一 handler 两次调用同一 helper / 循环体读 model 字段）、D-1153-04（018 另三条路由）；另有 D-1155-01（012 `--source`）原指派本计划，已改派待定。既有红两例（AutoUI prep）与 15 例缺准备 provider 为基线，未处理。

**批量回归到期检查**：新交付计划编号 1153 不是 10 的倍数，本轮也未达成具名里程碑，**不到期**；`cargo t all` 不在本合并内触发。

**落地≠部署**：本计划只改语言仓与宿主的开发期代码路径和验收示例，没有触及任何面向生产的发布产物；未做、也不需要发布构建或重启。

## 10. 待澄清事项

026 首错所在的实际阶段由 T-01 定位。007 的组件入口是否仍需产品修复同批重放。若复现落到另外两组的已登记职责，保留原验收行并绑定对应交付。

**2026-11-28 用户裁定（首轮执行新增三项）**

1. **011**：三个内建（`str.is_digit`、`Str.to_float`、`List<str>.pop`）、两处所有权规则与组件入口的 handler 分支语句，**在本计划内继续补齐**。
2. **018**：**接受包面收据**（与 1146 对 015 的处理一致）；登记的 `--source` 入口结果原样记录。
3. **007**：**按原组件入口结案**；包面的 `style-call` 不处理。更正表述：`p104_007_real_window_labels_from_state` 是 `--source` 用例。

6. **第八轮的 `blocked` 已解除**（2026-11-29，用户回复「继续」）：026 的记录字面量定型与 018 的共享 store 布局**留在本计划内修完**，不移交。第九轮记其修法与收据。
7. **债务 D-1153-03（第九轮新发现，未处理）**：同一个 handler 里两次调用同一个 helper 被绑定期拒绝（`no local named self in scope`）；handler 循环体里读 model 字段同样报 `no local named self`。不在 011/018/026 的装载路径上，owner 待定，关闭条件为两形都可编译并执行。
8. **收据边界**：026 V-03 的新行文本字段为默认空串（`send` 脚本步只收数值载荷），不影响提交/回滚的判定。**更正**：此前记"018 V-02 的书架行未读回（包面状态只导出标量）"不成立——包面视图文本在证据的 `frames[].labels` 与 `routes.page.frames[].labels` 里；书架页此前是**根本没编译过**（见复审 R2–R4），修后标题与内容标签均已读回。
9. **债务 D-1153-04（复审 R5，未处理）**：018 另三条路由未通过——`/book/:id`、`/book/:id/chapter/:ch` 在路由页车道报 `source.syntax: expected fn, found widget`；`/settings` 报 `store BooksStore has no checked widget consumer`。V-02 的可观察验收由 `/` 满足，故不在本计划内闭合；owner 待定，关闭条件为这三条路由各自取得一帧且 `routes.error=None`。

以下为裁定前的原始问题记录（保留）：

**2026-11-28 首轮执行新增（已裁定，原记录）**

1. **011 的范围**。原源零改动要装载，需在 checked AGE 面新增 `str.is_digit`、`Str.to_float`、`List<str>.pop` 三个内建（各含解析表、MIR、verify、运行时）并放宽两处所有权规则；组件入口另需放开 age-component profile 的 handler 分支语句（`var`/`for`/push/pop，依赖链会连锁）。这远超本计划“源码解析与包绑定”的立项估计。可选：(a) 在本计划内继续补齐（工作量需重估）；(b) 把内建与所有权部分移交 1154（类型与所有权），本计划只保留已修的解析/绑定；(c) 011 的收据改为只验 Programmer 模式所需的包面路径，表达式引擎 `eval_expr` 单列债务。
   另：应用 helper 的导出目前由 AutoUI prep 补 `pub`（第 8 行）。若更希望在语言侧解决（同包函数互相可见），需要用户明确改 960/981 的可见性合同，并重写上面 4 个冻结反控——我没有这样做。
2. **018 的入口口径**。登记入口是 105 的 `--source`；现行代码里带 `routes` 的应用在 `--source` 下也走包面车道，且路由壳件自身不绑定 store，被 PLAN-111 的“无消费者的 store 拒绝”拦下。包面 `--project` 已装载。可选：(a) 018 的 W1 收据按包面计（与 1146 对 015 的处理一致：债务关闭条件允许二选一入口）；(b) 放宽规则，让 prep 为路由壳件内联的 store 不参与消费者检查。
3. **`p104_007_real_window_labels_from_state` 的表述**：计划称其为“包面对照”，实际是 `--source` 入口用例。007 的包面 `style-call` 是否需要处理，请确认是否按原入口（不需）结案。
4. **011 的组件入口**（**已裁定，2026-11-29：按包面收据结案**）。债务 D-1153-01：`--source` 还差四项组件面能力（函数体 `while`/`break`、`List<str>` 元素域、列表变更语句、`math.pow` 的 f64 执行体），owner 待定，关闭条件为 011 的 `--source` 装载取得一帧。
5. **既有红（非本计划引入，基线同样失败）**：AutoUI `ace_source_prep::tests::{p112_normalizes_the_real_025_store_model, real_u03_apps_load_through_desktop_bridge}`。未处理，仅登记。
