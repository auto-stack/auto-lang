---
plan_id: PLAN-1162
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: age-view-text-leaf-attr-literal-body
author: [ZCode]
created_at: 2026-11-29
updated_at: 2026-11-29

# /auto-plan:review 结束时填写：
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]       # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-lang/ace-core-view-grammar]   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 4
total_steps: 5
---

# [PLAN-1162] AGE view：`text (属性) { "字面量" }` 文本叶

## 变更摘要

画廊首页 `index` 是 `UI-W1-AV` 分母里唯一没有收据的一行（PLAN-985 r41 对账，D-985-W1-06）。它在两个入口都装不起来：

- `--source`（组件面）退出 4：`source.age.structure: expected \`spacer\` at the declared \`bare-tag\` slot`；
- `--project …/front/app.at`（包面，路由 `/`）：`routes.page.error` = `ace.route.page: path "/" module "index" (app::index): source.syntax: expected \`fn\`, found \`widget\``。

最小复现（不依赖 prep、入口或包结构）：

```
widget P {
    model { q str = "" }
    view { col (style: "gap") { text (style: "abc") { "hello" } } }
}
```

即「标签带属性括号、花括号体内只有一个字符串字面量」的文本叶。AGE view 已有两条同义臂——`age-text-literal-body`（`text { "label" }`）与 `age-text-literal-props`（`text "label" (attrs)`）——缺的正是「属性括号在前、字面量在花括号体内」这一形。auto-os 的 70 个 Widgets 页里只有 index 用这个形状（`index.at:27`、`:30`），所以它也是 index 独占的首错。

本计划补这一条臂：解析成同一个文本叶（label＝字面量，items＝属性项），两个 AGE 面同开；不改变任何既有形状的语义，不放宽到任意标签。

**交付**：auto-lang `28a636eb5`（实现＋5 例永久回归＋文法 ID 重钉）与 `8610fcff7`（复审补丁：非 `text` 头负例、两处注释），ff-only 落 master `8610fcff7`；独立复审 pass。index `--source` 由退出 4 转为退出 0 / `errors=[]` / 20–21 帧，两段被拒文案读回；`UI-W1-AV` 已在 985 r42 签发，D-985-W1-06 与 D-985-W1-02 关闭。

## 目标

- 关闭 D-985-W1-06：画廊 `index` 在 `--source` 与 `--project`（路由 `/`）两个入口装载退出 0、`errors=[]`、`frames_rendered≥1`。
- 永久锁定新形状：正例（标签可读、属性项在案）＋负例（字面量与属性行混写仍具名拒）＋对照（`text "label" (attrs)` 与 `text { "label" }` 行为不变）。
- 两个 AGE 文法 ID 按既有程序重钉，12 个非 AGE 邻接 profile 逐字节不变（`plan981_grammar_scope`）。
- 为 985 的 W1 签发提供最后一行收据：`UI-W1-AV` 在 985 r42 签发（本计划只交代码与收据，签发动作归 985）。

## 架构方案

改动层是 **AutoLang AGE view 文法与 CST 投影**（`experimental/ace/grammars/auto-source.at` + `experimental/ace/crates/core/src/source/cst/project.rs`），不是 AutoUI prep，也不是 auto-os 页面。

- **文法**：`age-view-item` 的文本叶 alt 组新增 `age-text-attrs-literal-body`（`profiles: [age-component, age-package]`），置于 `age-text-item` 之前——与 `age-text-literal-body` 同一条理由：`age-text-item` 要求花括号体为空，非空体会让它先吃掉头再回退。
  ```
  age-text-attrs-literal-body(profiles: [age-component, age-package], expect: "a `text (props) { label }` leaf") {
      name(of: "age-text-head", field: "component")
      lparen(same-line: true) {}
      list-nl { age-view-entry() {} }
      rparen() {}
      lbrace(same-line: true) {}
      str-lit(field: "text") {}
      rbrace() {}
  }
  ```
- **投影**：`collect_view_items` 把新 kind 与 `text_props`/`text_literal_props` 同一分支处理（label 取 `text` 字段并按 `ExprKind::StrLit` 解码；属性项经既有 `collect_view_items` 收集；产出 `ComponentViewElement{tag:"text", label, items}` 并同时在 `texts` 里登记一个 `AgeTextLeaf`），与 `age-text-literal-props` 逐字段一致。

被排除的备选：

- **改 auto-os 的 index 页**（把两处写成 `text "..." (style: ...)`）：绕过根因，且 985 的裁定一贯拒绝用改写绕开语言缺口（D-1135-14 的还原就是先例）；index 的写法是作者自然写法，Vue 车道本来就能跑。
- **在 prep 里改写这个形状**：prep 是宿主方言层，不改语言可接受面；否则语言对同一作者面继续缺能力，别处再撞同一形状（118–120 已多次证明 prep 兜底会掩盖真实缺口）。
- **把臂放宽到任意标签**（`span/h1/p` 等）：语料里没有该需求；`age-text-head` 是词法层的文本标签闭集，按名匹配最小、不改变其它标签的元素语义。若后续真语料需要，另行按首错立刀。

## 需求分析与背景调查

- 基线：auto-lang master `3ae467c35`、auto-ui `96e82404`、auto-os `6881fb4`（只读）。
- 现有文本叶臂（`auto-source.at` 1700–1800）：`age-text-line`（`text <inline>`）、`age-text-literal-props`（`text "<lit>" (attrs) [body]`）、`age-text-literal-body`（`text { "<lit>" }`，PLAN-116 R-21 引入）、`age-text-item`（`text (…) {}`，体须空）、`age-text-props`（`text <expr> { props }`）、`age-text-bare`（`text <expr>`）。缺的组合＝`text (attrs) { "<lit>" }`。
- 投影入口：`cst/project.rs::collect_view_items`（约 7090–7260 行）已有 `text_props`/`text_literal_props` 的合并分支与 `text_literal_body` 的独立分支；`raw_is_item` 白名单需加新 kind。
- 语料证据：`auto-os/widgets-gallery/src/front/pages/index.at:27`、`:30`；70 页里 `grep -n '^\s*"' pages/*.at` 只命中这两处。
- 失败面证据（985 r41，`plan-artifacts/plan-985/w1-reconcile/r41/`）：`index.json`、`index-project.json`、`probeV1..V4`/`probeU*` 的删减矩阵（hero／搜索栏／分类段／页脚均非必要条件）。
- 文法身份程序：`experimental/ace/crates/core/tests/cases/plan981_grammar_scope.rs` 逐行冻结 14 个 profile；AGE 两行按变更说明重钉，其余 12 行必须保持逐字节相等（1153/1154/1156 均按此执行）。

## 详细设计

1. **文法**：如上新增 `age-text-attrs-literal-body`，只对 `age-text-head`（`text`）开放；`lparen`/`lbrace` 均 `same-line: true`（与既有文本臂同纪律）；属性表复用 `list-nl { age-view-entry() {} }`。
2. **投影**：`raw_is_item` 增加新 kind；`text_props || text_literal_props || text_attrs_literal` 合并分支，label 解码按 literal 臂处理（`text_literal_props` 与新臂都走 `StrLit`）；属性项经既有 `collect_view_items` 收集，无新增条目语义。
3. **负例边界**：花括号里除那一个字面量外还有属性行（`text (a: "x") { "y" \n style: "z" }`）不在本臂内——`str-lit rbrace` 直接失败，回退到 `age-element-props-block` 的元素体（字面量不是 view item）→ 现有项首具名拒绝；用例锁定该拒绝，不静默吞掉。
4. **文法 ID 重钉**：运行身份用例取得两行新值，按变更说明写回；注释如实记录「本次唯一移动 AGE 两面、12 邻居逐字节不变」。
5. **规范沉淀**：`m2-autoui.md` 的 AGE 组件面文法小节补一条：`text (attrs) { "<label>" }` 与 `text "<label>" (attrs)` 同义；W1 台账 index 行改为已收。

## 规范增量

| ID | 动作 | 目标 | 拟登记规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | AGE view 文本叶新增「属性括号＋字面量花括号体」臂，与 `text "<label>" (attrs)` 同义（label＝字面量，属性项＝条目）；两 AGE 面同开，其它标签不变 | AC-01/02/04 |

## 测试设计

| 用例 | 入口/依赖 | 可观察验收 |
|---|---|---|
| V-01 正例编译 | 新 case 文件 `plan1162_text_attrs_literal_body.rs`（`cargo test -p ace-core plan1162`） | `text (style: "abc") { "hello" }` 在 `age-component` 与 `age-package` 两面编译通过；投影出 `Element{tag:"text", label:StrLit("hello")}` 且 items 含 `style` 条目 |
| V-02 负例 | 同上 | `text (style: "abc") { "hello" style: "x" }` 具名拒绝（项首错误），不是静默接受 |
| V-03 对照 | 同上 | `text "hello" (style: "abc")` 与 `text { "hello" }` 仍编译，投影与改动前一致（label/items 逐项） |
| V-04 语料 | 工作树真窗 `ace_node_desktop_window --source …/pages/index.at` | 退出 0、`errors=[]`、`frames_rendered≥1`；`sessions[].labels/texts` 读回两段原本被拒的文案 |
| V-05 包面（诊断项，非本行门槛） | `--project …/front/app.at`（路由 `/`） | index 的解析错误消失，路由编译推进到**另一条**既有缺口：`official::filetree: unknown module components.tree_util`。用 master 二进制把 index 改写成 `text "…" (style: …)` 的 A/B 复现同一错误（证据 `plan-artifacts/plan-1162/check-master-project.json`），证明与本次文法臂无关 → 登记 D-1162-01 |
| V-06 邻接 | `plan981_grammar_scope` + 固定组 | 12 个非 AGE profile 逐字节不变；`cargo t ace-source ace-av` 如实记录（存量红具名） |
| V-07 回归 | 相邻页 | area/bar/line/donut-chart、flow-diagram、button/form、toast/sonner 仍 `errors=[]`（不受文法新增影响） |

## 验收标准

- **AC-01 · work** V-01～V-03 通过；新臂只对 `text` 头开放，负例仍拒。
- **AC-02 · work** V-04：index 在 W1 登记入口（`--source`）装载退出 0、`errors=[]`、有帧，且两段被拒文案在 `sessions[].labels/texts` 读回。包面路由（V-05）只作诊断：它已越过 index 的解析，停在既有的 `components.tree_util` 模块解析缺口（D-1162-01），不作本行门槛。
- **AC-03 · work** V-06：两 AGE 文法 ID 已按程序重钉并注明理由，12 邻居逐字节不变；固定组结果如实记录。
- **AC-04 · work** V-07 相邻页无回归；`m2-autoui.md` SD-01 已写。
- **AC-05 · review** 独立复审：diff 越界、文法/投影与说明逐条一致、负例真判别、身份重钉程序合规。
- **AC-06 · merge** 落地核验、985 W1 行回填、归档与清理。

## 执行步骤

- [x] T-01 立项并按最小复现冻结失败面
  - [✅ 2026-11-29] 立项（PLAN-1162，`new-plan.sh` 取号）；失败面沿用 985 r41 的证据（`plan-artifacts/plan-985/w1-reconcile/r41/`），本计划不重跑基线（同一 master `3ae467c35` × auto-ui `96e82404`）。
- [x] T-02 文法臂与投影（work）
  - [✅ 2026-11-29] `experimental/ace/grammars/auto-source.at` 新增 `age-text-attrs-literal-body`（两 AGE 面，排在字面量臂组内），`cst/project.rs` 的 `collect_view_items` 把它并入 `text_props`/`text_literal_props` 分支（label 按字面量解码、属性项走既有收集）。实现提交 `28a636eb5`（rebase 后）。
- [x] T-03 永久正反例与文法 ID 重钉（work）
  - [✅ 2026-11-29] `plan1162_text_attrs_literal_body`（`tests/conformance.rs` 注册）：双面编译、与 `text "<label>" (属性)` **发射逐字节相等**、label/style 值到达视图、混写体仍具名拒、两条兄弟臂不变、非 `text` 头仍拒（复审 F-1 补）；`cargo test -p ace-core --test conformance -- plan1162` 6/6。文法 ID：age-component `20f7af84…`→`0ba5be47…`、age-package `77cf35fc…`→`29f47f82…`；`plan981_grammar_scope` 4/4（12 非 AGE + age-h0 逐行不变）。
- [x] T-04 窗口复验与固定组（work）
  - [✅ 2026-11-29] 真窗二进制由组内 auto-ui `96e82404` + 本分支构建（3m40s）：index `--source` 两次均退出 0、`errors=[]`（20/21 帧），两段被拒文案在 `sessions[0].labels/texts` 读回；相邻九页（area/bar/line/donut-chart、flow-diagram、button、form、toast、sonner）`errors=[]`。固定组：`cargo t ace-av` **PASS**（1959 执行；先跑 `prepare-av-providers` 后 D-1156-03 的 15 红全绿）；`cargo t ace-source` 1189/1191，两红为存量（D-1154-03，已在干净 master `05fab350d` 复跑同红）。包面 `--project` 诊断见 V-05 与 D-1162-01。证据 `plan-artifacts/plan-1162/`。
- [x] T-05 独立复审、合并、回填 985 与归档（review/merge）
  - [✅ 2026-11-29] 复审 pass（见下）→ 复审补丁 `8610fcff7` → rebase 到 master `d73215390`（其间 master 只多纯文档提交，`experimental/` 逐字节相同）→ `git merge --ff-only` 落主，master tip=`8610fcff7`。回填：985 §0 r42/§5 两表/§9（`UI-W1-AV` 签发）、`m2-autoui.md` §14 台账（index 行与 r42 终账）、`KNOWN-DEBT` D-985-W1-02/06 关闭记录、新增 D-1162-01。

## 落地与清理

- **prepared**：复审基线 `plan-1162-dev` @ `34e27d54d`（production 代码与 `28a636eb5` 相同），复审 pass。
- **landed**：rebase 到 master `d73215390`（master 其间只有纯文档提交，`experimental/` 逐字节相同）→ `git merge --ff-only`，master tip = `8610fcff7`，线性无合并提交。
- **canonical_verified**：`docs/specs/ace-migration/m2-autoui.md` 新增「AGE 文本叶：属性括号＋字面量花括号体（PLAN-1162）」节，§14 台账 index 行与 r42 终账同步；985 §0 r42/§5/§9 记 `UI-W1-AV` 签发。
- **landing check（master 主检出 `8610fcff7`）**：`cargo t ace-source` 1192 执行、1190 过、2 红＝D-1154-03 存量（`packages_reject_private_access…`、`age_package_legacy_list_default_types…`，干净 master 复跑同红）；`cargo t ace-av` **PASS**（1959 执行、gate_passed=true，先跑 `prepare-av-providers`）。
- **archived / cleaned**：计划归档 `docs/plans/archive/`；`plan-artifacts/plan-1162/` 要点折叠后删除；组内四棵树（auto-lang/auto-ui/auto-web/auto-down）经 `wt-guard` clean 后移除。

## 复审记录

- 2026-11-29 `stage: review`（独立上下文，只读重建）| `plan_id: PLAN-1162` | `reviewed_commit: ba17f5db2`（复审后补丁 `34e27d54d` 只加用例与注释，生产代码零改动）| `outcome: pass`（无阻塞代码缺陷）
  - **实跑**：`plan1162` 5/5（复审时点）、`plan981_grammar_scope` 4/4、`p116` 46/46、`p979_component` 24/24；`cargo t ace-source` 1191 执行仅两存量红（与 `master-baseline-reds.log` 同）；`cargo t ace-av` PASS。
  - **逐项**：①diff 恰 5 文件、无越界/调试残留（仅一处随编辑块的 1 行重缩进）；②文法 profile 门精确、头名收窄、体恰一字面量；③投影白名单/合并分支/字面量解码与兄弟臂逐字段一致，条目无重复；④等价断言是真证明（两源 CST 形状不同、atom_text 含 view/labels/entries），负例在「放宽体」时会红；⑤身份重钉如实（只动 AGE 两行，其余由测试重算比对）；⑥仓内无其它 `age-text-*` 注册表/覆盖测试需要同步；⑦包面 `components.tree_util` 归因成立（`source.module-missing` 出自 packages binding，不经 view 文法；A/B 用 master 二进制复现）。
  - **findings**：F-1（info，非 `text` 头无用例）→ 已补 `p1162_a_non_text_head_keeps_its_own_shape`；F-2（info，子串断言偏弱）→ 由字节等价断言承接，不另改；F-5（blocking，doc-only）→ §14 台账在 985 r42 签发时翻行；F-7/F-8（注释措辞）→ 已改；F-9（fmt 提示）→ 本树 rustfmt 实测该区域无 diff，属工具版本差，不改。

## 待澄清事项

- 无。签发 `UI-W1-AV` 的动作按 985 的台账执行，不在本计划内。