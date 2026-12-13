# ace-migration: m2-autoui — 传统 AutoUI 声明的 ACE 接入（基础范围已收口）

> Status: **基础范围已收口**（PLAN-980 r20 拆分→T-05 终审→T-06 归档，2026-11-19；
> 冻结门=ace-source PASS/ace-av 1426-1428 唯二红 host_console 预存对/UI 三套
> 27+8+7 全绿）。**已交付（基础范围）**：IF-980-FIELDS 字段分母清单+组件面 widget
> 槽位/view 树接线（002/001 全源投影）；STATE 实例 store；NATIVE MIN-A-UI+HELLO
> 首窗全链（lang `1991021a5`/ui `e529dde6`）；view-if/on-if/lambda-if 控制流三刀
>（组件面 lane 真复放+`__age_vl_` 结构化铸造）；包版 Let/If 消费门（F-R21-2，
> ui `7b8456e5`/`d2e7d7a4`）；④-A 包桥/包片段 lane/包版 SFC；P3 `style` 声明面
>（lang `e8e4c16da`）。
> **后继归属与已交付扩展**（PLAN-980 §0 移交表，归档件）：完整 AV/A2R/AC/游戏/PARITY 产品面
> 归 1071（UI-W1-AV 已入 §14）/1074/1075-1077/1068/985；Vue/Tauri 归 1072/1073。
> **PLAN-1072（Vue 与生产 TS/JS 接管，2026-11-19 已交付，见 §15）**：005/010 整例翻转、
> 组件面 `style` 替换 + `view-for` + 仅视图数据字段 + `expose` 点前缀对齐、`marshal_str_boundary`
> 统一 str 边界、`write_ace_vue_rt` 冷生成修复、`AC-LIF-07` 与 `n_assigns` 记账收口；
> `#6p`/包面多分支控制流重放及 `pages/`/`widgets/`/`stores/`/默认开关/`pnpm`+Vite+`auto run` CLI 闭环
> 记入 `KNOWN-DEBT-AND-RISKS.md`（与 PLAN-982 / 后继包分工）。
> 来源：[PLAN-980](../../plans/archive/980-ace-m2-autoui.md)（归档件）§5/§6/§9；
> 消费方：[PLAN-979](../../plans/archive/979-ace-m2-schema.md) r11 §5 V-11。
> 本文件只写**已验行为与接口**。

## 1. 共享字段级清单机制（ace-core）

`experimental/ace/crates/core/src/source/field_manifest.rs`（`cargo t ace-source` 组，
PLAN-980 起）：既有 `domain::mapping_complete` / `age_component::component_coverage`
（role 粒度）之上的**字段/构造 ID 粒度**层，Core 不含产品语义、不反依 UI crate：

| API | 事实 |
|---|---|
| `FieldManifest { domain, version: DomainVersion, rows }` | 版本化必需清单（交接件身份 `<domain>/v<major>.<minor>` + 行集） |
| `RequiredFieldRow` | 语义字段按 PLAN-980 r10 §5 冻结：`id/origin/source_span/parent_role/type_rule/applicability/projection_path/check_id/consumer_owner` |
| `FieldApplicability` | `Required{mode}` / `Optional{mode}` / `Conditional{mode, reason}`（条件适用必带可核理由） |
| `field_coverage(presented, manifest) -> FieldCoverage` | `required/present/missing/unknown`：必需行缺席（红）与投影侧**未知构造**（红，不静默丢弃）都具名可判；合法近邻/可选行缺席不影响 |
| `validate_field_manifest` | 清单自检（ID 唯一/非空、语义字段非空、条件理由非空、span 有序）——不可执行的表直接拒 |
| `component_field_ids(candidates, vocab)` | 组件面候选（`project_component_candidates` 产物，带原 span）→ 字段级出现集；ID 词汇表 `ComponentFieldVocab` 由清单 owner 注入 |

永久 case `tests/cases/plan980_field_manifest.rs`（6 项）：清单/覆盖破坏近邻；
`source → candidate → 共享 verify（compile_component_scenario_observing）→ 字段覆盖`
真实链路；删必需清单行 = unknown 红 / 换映射实现 = missing 红及恢复绿；
AGE 组件面对未接线成员（`msg`/`design`）在成员 span 具名拒绝（不静默略过）；
`widget` 兼容头别名闸（关闭=原 span 拒绝 `source.age.legacy-widget`；开启=经场景
verify 接受）与 `node` 规范头同字段 ID 集连接。

## 2. UI 字段分母（auto-ui-dialect `p980_fields`）

清单 `ui.widget-decl/v1`（115 行）按现行
`auto-ui/crates/auto-ui-dialect/src/ast.rs::WidgetDecl`（sha256/16 `1d10f5ff2566422e`）
及其全部引用类型逐构造冻结：模块级项（UiStmt 10 变体）、widget 19 字段（msg
variant/payload/payload-name/quoted，model field/var/primary/decorator，computed，
view/named view，on handler/stream，bind key，prop/default，routes def/param，
lifecycle，design entry，style，ext_import 5 kind/call-args/ref-fields，watch
source/immediate/deep，setup/ref-annotation，expose，actions action/attr/menubar/
menu/menu-item/toolbar/toolbar-item，timer entry/when）、store 声明、view 树 8 节点
形态（element/prop/style-binding/event/inline、text/interp/binding、for/index/key、
if/else、component、outlet/memo、memo/exact、link）、view-fn、style-recipe、theme-data。

- 穷尽抽取 `widget_field_occurrences(UiCode) -> Vec<FieldOccurrence>`：每个实际构造
  一个出现；view 树携带真实字节 span `(offset, len)`（AST 提供处），其余槽位
  span=`None`（AST 不携带，见 §4 边界）。
- 未登记构造 = `FieldExtractRejection{ code: "ui.field-unknown", construct, span }`
  具名拒绝——AST 新增字段未登记分母时在抽取处红出，绝不静默略过。
- 双向对账 `reconcile_field_manifest(rows, constructs)`：清单行 ↔ 映射实现
  （`P980_CONSTRUCTS` 115 键）精确互达；删行/加行/删映射项分别可区分地红。
- auto-ui-compiler 经 dev-dep 消费 ace-core 共享检查（仅测试面；生产依赖闭包不变）。

## 3. 已验输入与独立 oracle（锚定 fixture）

`examples/ui/002-counter/src/front/app.at`（sha256/16 `04937c35325faa74` 冻结身份）：

- `parse_ui` → 穷尽抽取 → 共享覆盖：16 必需行（002 锚定子集）全覆盖、未知 0。
- 槽位计数独立 oracle：msg variant 9（6 声明 + 3 内联 lambda 铸造 `__evt_*`）、
  model field 3（均 `var`）、design entry 2（theme/mode）、on handler 9、view 元素
  10（col/text/2×row/6×button）、prop 11、event 6。
- 元素 span 与探针冻结值逐一相等（如 col (917,727)、`button "切换明暗"` (1464,112)；
  span 覆盖子元素区到闭括号，tag 词在 span 前）。
- 块锚点顺序（行注释剥离后）：`use themes` < `widget App` < `msg {` < `model {` <
  `design {` < `view {` < `on {`。
- 普通 Node 迁移副本：仅声明头 `widget`→`node` 差 2 字节，其余字节恒等
  （UI 面解析 `widget`；`node` 规范头经 AGE 组件面同 ID 连接，§1）。
- 语料清扫：全仓 1592 个 `.at`（排除 pac.at/target）中 697 个可独立解析源经
  parse+抽取**未知构造拒绝 0**。

## 4. AGE 组件面的 widget 成员接线（DIALECT 批，2026-11-16）

- **grammar**（`auto-source.at`，全部 `profiles: [age-component]` 门控；token 表
  零新增——其余 profile 的 GrammarId 不变）：成员槽位 `msg`/`design`/`named
  view`/`bind`/`routes`/`expose`/`lifecycle`/`computed`/`watch`/`timer`、model
  `var` 前缀、widget 形 `on { .Msg -> { 复合赋值 } }`（与 979 的 `on <Msg> {
  assigns }` 并存，投影为同一 handler 结构）、view 树（元素 `[label] { 项* }`/
  属性行 `key: value`（事件= `on` 前缀键，投影层归类，同 auto-ui 规则）/内联
  lambda `() => { 点赋值 }`/裸与带属性 text）、`use <mod>.<name>: A, B` 导入。
- **f-string**：widget 反引号形 `` `text ${expr}` `` 在 AGE 组件面入口统一源级
  desugar 为 `__fstr(...)`（沿 PLAN-964 机制与边界——f-string 内部 span 可能
  移位，外部字节精确；未闭合/嵌 brace 拒 `source.fstr-syntax`）。
  插值部分接受 `Str`/`int`/`float`，**AGE 面（组件/包/H0）另接受 `bool`**，
  显示为 `true`/`false`（PLAN-131 T-16；执行器 `TEXT_DISPLAY` 有 Bool 分支，
  `av.owned/1` 的 MIR 校验放行，其他 profile 仍拒）。AGE 之外的 text-record
  面仍由共享 `source.fstr-arg` 具名拒，永久 case：
  `plan131_age_faces_display_a_bool_in_a_text_position` 与
  `plan131_bool_in_a_text_position_stays_refused_outside_age`
  （`plan116_bool_property` 文件内；原“文本位 bool 一律拒”的负控按用户裁定退休）。
- **共享 verify**：场景驱动支持 `str` 状态字段（观测仍限 int）；`.field` 自引用
  （投影为 `Field{base:Var("self")}`）与 `!` 一元在脱糖重命名通道内；text-record
  描述符附加 `text_display`/`fstr` case（binder/verify 共享实现原就支持）。
- **永久 case**（`cargo t ace-source`）：`plan980_dialect_full` ——002 冻结副本
  （sha256/16=04937c35）经别名 Accept 全量投影 + 2 实例场景共享 verify + 别名
  关闭原 span 拒 + 字段覆盖闭合/计数 oracle/Node 副本同 ID 集/删行反控；001
  冻结副本（b2763be51）带属性 text 腿；标识符上下文保持；新成员坏形状原位拒。
- **合同演进**：979 的 `text <expr> {}` 空括号冻结面扩为三形（空括号/带属性
  体/裸标签——001 真实语法）；979 反例 unknown-attribute 改无冒号形（979 文件
  内 PLAN-980 注记；具名结构拒绝合同不变）。
- **文本 literal 括号属性（PLAN-125）**。AGE 组件面和包面允许
  `text "literal" (style: "…") {}`。文本 literal 保留在文本叶序列，
  `text` 元素同时保留 label 和括号属性，供消费端投影。原有
  `text "literal" { style: "…" }` 继续通过同一文本叶和属性通道。

## 5. 边界与已知限制（未交付面保持显式）

- `style`/`setup`/widget 级 `use{}` 三槽位在成员 span 具名拒绝
  （KNOWN-DEBT 登记，关闭条件在案）——具名拒绝即交付面，非静默缺口。
  `actions` 已由 AutoUI PLAN-120 交付，见「受检 `actions` 成员槽」。
- `parse_ui` 为单文件语义：多模块工程源（`use store:` 等跨文件引用）独立解析
  报 `undefined variable`——完整批的语料验证按工程闭包入口执行。
- `ViewEvent.inline` 在 parse 输出上恒 `None`（内联 lambda parse 期铸造为
  `__evt` handler；分母行 Optional 并注记铸造去向）；插值文本在 002 形态归一为
  元素 `text` prop（`view.node.text.interp` 行同理）。
- 本切片不含窗口行为（NATIVE）与全模式联合覆盖（PARITY）。组件状态/事件执行
  已由 STATE 批交付（§6），但 DynamicComponent 产品默认链未切换（旧 bytecode
  链并行，退役归 PLAN-987）。
- **r11（2026-11-16 用户裁定）：JET/ARK 后端归 M3（v0.7），v0.6 不含**——
  980 的 B-JET/B-ARK 批与 V-B-JET/V-B-ARK/AC-B-JET/AC-B-ARK 随批迁移（原义务
  留计划 §9 历史）；PARITY 的 v0.6 联合覆盖=现役模式（NATIVE/WEB/RUST/TAURI）。
  WEB（Vue+TS）保留 v0.6（前置 L976）。
- f-string 文本叶（`${int}` → HIR `TextDisplay`）不可在 av.owned/1 车道执行：
  完整文本观察对 f-string 源具名拒绝；状态通道走 states-only（§6）。KNOWN-DEBT
  登记，关闭=profile/接线工作。
- emit/child→parent 路由未接线：属跨组件路由，归 981/IF-981-MODULE 多单元接线
  （KNOWN-DEBT）。

## 6. 组件面状态执行服务（STATE 批，2026-11-16）

PLAN-980 B-STATE-I/V/R 已验：组件形 widget 源的 model 状态与事件执行经
ACE（AGE Schema 场景脱糖 → 唯一共享 verify → AV 真值），替代旧
`handler_codegen` bytecode 合成路径**在本交付面上**的职责。收据见计划 §9
round 8/9（work/review 终核）。

- **states-only 场景编译**（ace-core `compile_component_scenario_states`）：
  发射状态函数与驱动、不发射文本叶求值函数（`instance_texts` 空行）。f-string
  叶的 `TextDisplay` 在 av.owned/1 不可 lowering（整模块 lowering 连带失败），
  状态通道不依赖文本叶——states-only 对 f-string 源可用；完整文本观察保持
  拒绝（`p980_state_fstring_view_leaf_states_observe_text_lane_refuses` 断
  `text-display`；复核反例断言 states-only 工件级无 `__age_c_text`）。
- **逐字段状态观察**（ace-av `observe_component_states` /
  `observe_component_scenario_states`）：按 `__age_state_<i>_<field>` def id
  执行，int/bool/str 全域映射（`ComponentFieldValue`）；与既有 `__age_drive`
  打包编码互补且一致（`p980_state_field_view_agrees_with_packed_driver`）。
- **每实例初值（props 种子）**（`ComponentInitials`/`InitialValue`）：mount 期
  覆盖源内 init（源与 `input_hash` 不变，`desugar_hash` 随初值变化）。拒绝面：
  未声明字段 `component-unknown-field`/类型不匹配与超 i32 域
  `component-unsupported`/单实例重复 `component-duplicate`/覆盖数错位
  `component-scenario`（`p980_state_initials_rejections_are_named`）。
- **scheduler 一次性执行入口**（ace-av `scheduler_run::run_task_source`）：
  968 调度器面（task/on、`Task.spawn`、`await`/`sleep`、虚拟时钟）的进程内
  公共 API——编译 → lower → MIR verify → ABC admit → `execute_sched` 到静止，
  stdout 由 ConsoleCapture 收集（UI 异步宿主；一次性运行，无跨调用状态）。
- **ACE 状态执行桥**（auto-ui-runtime `ui/ace_state_bridge.rs`，生产依赖
  ace-av）：`AceStateEngine`——keyed mount/unmount（世代递增）/晚到事件丢弃
  （`UnknownIdentity`/`InstanceReleased` 可区分）/重挂全新/dispatch 失败回滚
  （引擎不毒化）/props=mount 初值。**MIX-03 无 HTTP 版已验**：
  `spawn_async` 钉 (identity, mount generation)，任务先在 ACE scheduler 真实
  执行到静止（失败具名拒、不可伪造完成），完成回写只落在存活且同世代实例
  （`StaleGeneration` 丢弃对齐 CompletionPorts DropLate；HTTP 实腿归 983）。
  永久 case：`plan041_instance_ownership.rs` `p980_ace_state` 5 项（真实 002
  源；双 App 双实例隔离/store 形 handler/卸载-晚到-重挂/异步世代纪律/失败
  不伪造）。旧 plan041 4 case 不动（两路并存对照）。
- **已验输入**：examples/ui/002-counter 真源（sha256/16=04937c35325faa74，
  lang 侧冻结）经 `LegacyWidgetAlias::Accept` + initials 种子 + 定向 ops。
- **边界**（KNOWN-DEBT）：f-string 文本叶 AV 车道（上）；emit 路由与多单元源
  （host/store 内嵌跨引用）归 981/IF-981-MODULE；产品默认链未切换、旧
  bytecode 退役归 987；观测字段仍须 int（打包驱动口径不变）。

## 7. 首个 ACE AGE Node 文字窗口（HELLO 批，2026-11-16）

PLAN-980 T-HELLO-I/V/R 已验：AGE node 单 text 源 → 真实 Iced 主线程窗口
的全链（H0 共享 verify → AV 真值 → F0 受检调用 → `run_app` 泛型宿主渲染）。
收据见计划 §9 round 11/12。

- **有界决定**：窗口宿主选 `run_app::<C>` 泛型单窗链（View→into_iced 投影、
  Inter 字体、主题服务；ui_hello_loader 等 example 同链）；弃 daemon
  `run_session`（硬绑 DynamicComponent/旧 bytecode 链）。无第二传统接入线、
  无假 VmBridge。
- **桥（`ui/ace_hello.rs`）**：`HelloSession::load`（H0 面）产出 AV 真值文本
  （复制为 UI 所有 String）；`run_f0` **分派时重观察**——快照与新鲜 AV 真值
  逐字节一致（漂移具名红，T-HELLO-R 反例修复），同一文本字节经 967 冻结
  provider 的 `text_byte_len`（969 E0 门面 foreign 车道）证实被接收
  （callee=1/rejected=0）；幂等注册。
- **F0 面现实映射**：967 冻结 provider 计算文本事实不返回文本——窗口文本
  =AV 真值，F0 证同字节抵达，二者分立为已交付接口的既成事实。
- **F0 构建新鲜度缓存**（abi `rust_provider::build_source`）：按
  (provider digest, shim digest, rustc identity)+双产物在位跳过 rustc——
  显式预构建阶段的测试纪律支撑（篡改/缺产物/digest 变化即重建；永久 case
  `plan980_f0_cache`）。
- **真窗 exe（`examples/ace_hello_window.rs`）**：主线程 Iced 窗口 +
  `--prep-only` 预构建模式 + 帧计数/证据 JSON/自动退出（Process.exit 语义）。
  永久 case `tests/ace_ui_hello.rs` 7 项：CPU 面（SCHEMA/BODY/REJECT/
  LIFE 20 轮+teardown/漂移拒绝/坏源退出码）恒跑；窗口+FFI 面
  （`AUTO_UI_ACE_HELLO_E2E=1` 排窗，prep 后执行）：静态 text 与普通函数
  返回中文/ASCII 双 fixture、AV/F0/帧/cwd 断言。命令：
  `cargo test -p auto-ui-runtime --test ace_ui_hello -- --test-threads=1`。
- **fixture**：`examples/ui/ace-hello-minimal/src/front/{app,app-body}.at`。
- **边界**：完整 B0 打包闭包（发行包形态）pending（本批交仓外 cwd/预构建零
  rustc/缺前置具名拒绝最小面）；V-HELLO-LIFE 以 20 轮 CPU 生命周期+每证据
  1 真窗轮实现（进程内二次 iced 事件环被 PLAN-698 禁止；测试内 RSS 断言不稳
  定，具名）；AXR0 同源 A2R 腿归 RUST 批；不改产品默认链。

## 8. 同源 A2R 先行切片（RUST 批 AXR0，2026-11-16）

PLAN-980 B-RUST-I/V/R 已验：同源 AGE 组件经**新 A2R**（902/979 面）生成
Rust → 真 rustc → 真运行 → 窗口派生显示；旧 AST emitter 未替换（边界在案）。
收据见计划 §9 round 14–16。

- **Leg A（同源语义）**：`examples/ui/ace-hello-minimal/src/front/app-a2r.at`
  （node+model+on+单 text）→ 组件场景 A2R 文件集（`ui/ace_a2r_bridge.rs`
  `component_a2r_fileset`：场景编译→SemanticView→lower `__age_drive`→
  record-text 三文件+manifest）→ 构建道真 rustc → `value:2`（冻结场景
  2×Inc）。改 scenario/handler/初值即改产物字节（发射身份 oracle）。
- **Leg B（F0×A2R，967/T-12 桥）**：同一文本字节经 text-record 源 →
  文件集（provider `#[no_mangle]` 符号 + extern 块）→ rustc 链接**预构建**
  F0 provider（新鲜度缓存，零 rustc 于测试）→ `value:9`（"Hello A2R" 字节
  数）——同字节经 provider 的 A2R 侧证明。
- **构建道纪律**：真 rustc 只在显式构建道 `examples/ace_a2r_axr0_build.rs`
  （一次性，回执 `target/ace-a2r-axr0/receipt.json`）；日用例（
  `tests/ace_a2r_axr0.rs` 4 项）只做发射控制+回执消费+排窗窗口腿。
- **窗口腿（V-UI-AXR0）**：`ace_hello_window --a2r-run <exe>` 派生 A2R 产物
  exe、显示其真实 stdout（"A2R value:2"）——零 AV/旧 VM；改函数结果随变
  于 drive 值层。
- **ace-bridge feature 门（结构性）**：STATE/HELLO/RUST 的 ACE 桥生产依赖
  经 `ace-bridge`（默认关）optional 化；交付投影（rust_ui）剥 7 optional
  行+dev ace-av+feature 改写为空（autodown-core 同型先例）——792 受管交付
  闭包保持。AXR0/HELLO/STATE 测试命令带 `--features ace-bridge`。
- **交付闭包修复（driver 43/43 全绿）**：①DIALECT 批 ace-core dev-dep
  越根 → 投影 `strip_dev_deps`（新引擎面，三态幂等）+ compiler 专用 spec；
  ②spec 须全行形态（裸名键取空误入已剥离分支——单测实证）；③bindgen 的
  ace-foreign-contract（967/973 谱系预存）→ DELIVERY_VENDOR_TREES 补
  foreign-contract 树。原工程 runner（PLAN-792 driver V01..V06）真实执行
  **43/43 PASS**（V01 fresh-lock/V02 重定位 locked/V03 负控/V06 全 profile
  矩阵+vm-run；jet/ark 环境门控为 driver 原语义）。
- **边界**：产品级 `rust_ui.rs` 旧 emitter 未替换（多文件 store/组件/
  sidecar/props/msg/route 对齐待 981 面接线，KNOWN-DEBT）；文本不可经 A2R
  出岛（902 冻结 i32 `value:` 协议）——窗口文本腿以 A2R stdout 上窗实现；
  ui_gen::rust 2 例 master 预存红（台账）；AXR0-PACK 完整打包闭包 pending。

## 9. ACE 原生 run 通道（NATIVE 批，2026-11-16）

PLAN-980 B-NATIVE-I/V/R 已验：001 形真源经 ACE 面编译 + AV 真值 + 现有
View→Iced 窗口服务的**原生 run 通道**；`AUTO_UI_ENGINE=ace` 引擎缝接入
`-r vm` 流（旧 vm 通道不变）。收据见计划 §9 round 19–21。

- **免驱动场景编译**（core，980 入口专属）：observed 缺省且 model 无 int
  字段（001 形：str/bool + 文本叶）时不发射 `__age_drive`，texts/states 照
  发；979 冻结打包入口（`compile_component_scenario`/`_observing`→
  `observe_compiled`）保持编译期具名拒（口径不变，p979 16/16 回归实证）。
- **av 面**：`observe_component_states_and_texts`（逐字段 int/bool/str +
  文本叶 Str 真值双观察）+ `project_component_candidates` 再导出（view 树
  消费）。
- **UI 通道**（`ui/ace_native.rs`，feature=ace-bridge）：`AceNativeSession`
  ——001 真源（legacy `widget` 头 Accept 别名）装载：文本叶值（AV）+ 属性
  （style/selectable 经候选投影 view 树按声明序对齐）+ 状态；**状态写**
  =按当前状态重建初值→重编译→重观察（001 的外部 state 写语义），
  `dark_mode` 写翻转窗口主题线程局部（`style_iced_adapter`，与旧链同
  机制）。窗口=`run_app` 泛型宿主（`examples/ace_native_window.exe`：
  帧内状态写/证据 JSON/自动退出；关闭重开=顺序多轮进程级窗口）。
- **引擎缝**（run_vm）：`AUTO_UI_ENGINE=ace` → `run_ace_native_entry`
  （无条件编译，feature 关=具名拒）；出面外源 ACE 面具名拒，不静默回旧 VM。
- **永久 case**（`tests/ace_native_window.rs` 5 项）：001 装载（selectable/
  style 入叶）、状态写主题翻转（CPU 可观察）、出面外具名拒、双叶属性对齐
  反例、排窗 e2e（真窗+帧内写+两轮关闭重开）。命令：
  `cargo test -p auto-ui-runtime --features ace-bridge --test ace_native_window -- --test-threads=1`（窗口面 AUTO_UI_ACE_HELLO_E2E=1 + prep 构建 exe）。
- **V 行点名门**：desktop_behavior 11 过/1 ignored（原条件 P488-D1）+
  image_surface_contract 1/1 不动绿；`auto run -r vm` 隔离工程身份=driver
  V06e 真跑证据复用（vm-session 子进程=本工具 exe，MCP/cancel 全过）。
- **边界**：文字选择/复制、IME、媒体、终端的**真实交互**实测属仓内既有档
  （selectable_text 单测族+手工/环境门控档；宿主适配器安装面已随通道接）；
  路由/页面切换的组件面运行语义未交付（001 无路由；归 981/后续批）；
  DynamicComponent 默认链未切换（沿 STATE 批既定边界）。

## 10. 分母与命令冻结（T-01，2026-11-16，r11 口径）

v0.6 面积（29 任务）的分母/来源/命令/oracle 单表——各批实测冻结，后续批按
此备料开工；漂移即修本表。**r11 裁定后 JET/ARK 归 M3（v0.7）不在本表。**

### 10.1 批次×状态×冻结命令

| 批 | 状态 | 冻结命令（实测） | 输入源（冻结身份） |
|---|---|---|---|
| DIALECT | ✅ 落主 | lang `cargo t ace-source ace-syntax`；ui `cargo test -p auto-ui-dialect --lib` + `-p auto-ui-compiler --test ui_domain_validation` | 002 真源 sha16=04937c35325faa74；ast.rs=1d10f5ff2566422e |
| STATE | ✅ 落主 | lang `cargo t ace-source ace-av ace-host`（ace-host 预存红具名排除）；ui `cargo test -p auto-ui-runtime --test plan041_instance_ownership --test plan033_b1_scope_isolation -- --test-threads=1` | 002 真源（同上）；store 形 fixture（内联冻结） |
| HELLO | ✅ 落主 | `AUTO_UI_ACE_HELLO_E2E=1 cargo test -p auto-ui-runtime --features ace-bridge --test ace_ui_hello -- --test-threads=1`；prep=build example + `--prep-only` 预构建 F0（target/ace-hello-f0 缓存 stamp） | ace-hello-minimal/{app,app-body}.at（仓内 fixture） |
| RUST(AXR0) | ✅ 落主 | lang `cargo t ace-a2x generated-delivery-controls`；ui `--features ace-bridge --test ace_a2r_axr0`；构建道=`ace_a2r_axr0_build.exe` 一次性（回执 target/ace-a2r-axr0/）；driver=PLAN-792 全量（43/43） | app-a2r.at + "Hello A2R"=9 字节；F0 冻结 provider |
| NATIVE | ✅ 落主 | `--features ace-bridge --test ace_native_window`（窗口面同 env 门控）；V 行点名=desktop_behavior+image_surface_contract 原样；run 缝=`AUTO_UI_ENGINE=ace` | 001 真源（examples/ui/001-helloworld） |
| WEB | 待做（976 已归档解锁） | 见 §6 V-B-WEB 行（cargo tu 单进程 + 真实浏览器挂载）；I 冻结 ts provider 消费命令时更新本表 | 待 I 冻结（vue 例程源） |
| TAURI | ✅ 落主（PLAN-1073） | 窗口档 `AUTO_UI_TAURI_E2E=1 cargo test -p auto-ui-tools --features ace-vue --test plan1073_tauri_window -- --test-threads=1`；prep=显式 example `plan1073_tauri_build`；见「Tauri 工程接管」节 | 夹具 `auto-ui/crates/auto-ui-tools/tests/fixtures/plan1073-tauri-notes` |
| PARITY | 待 NATIVE✓/WEB/TAURI；**源面（V-UI-SOURCE）+NATIVE 腿可先行** | 见 §6 V-B-PARITY + V-UI-SOURCE | 001/002 + 覆盖表（V-UI-SOURCE） |

### 10.2 模式网格（r11：v0.6=NATIVE/WEB/RUST/TAURI）

| 格 | 状态 |
|---|---|
| NATIVE | ✅（001 真窗/状态写主题/关闭重开；交互档=既有手工/环境门控档） |
| RUST | AXR0 ✅；多文件 emitter 替换待 IF-981-MODULE 消费（已落主 e352e462b） |
| WEB | 976 provider 已归档（660fe72b5）——适配器切换归本包 WEB 批 |
| TAURI | ✅（真实窗 invoke/Channel 事件/撤权/关闭重开；lane 不派生调后端的 handler，见「Tauri 工程接管」边界） |
| JET/ARK | M3（v0.7）——r11 裁定 |

### 10.3 共享纪律（冻结）

- 前门短窗单写权（979 grammar/schema 共享文件）逐批核取；981 executing 中，
  消费其面时按 979 规约。
- F0 provider 构建走 target/ace-hello-f0 新鲜度缓存（预构建后测试零 rustc）；
  真编译一律显式构建道（978 裁定）。
- 排窗：`AUTO_UI_ACE_HELLO_E2E=1` 单实例串行；GPU/媒体档沿仓内既有门。
- 预存红台账（KNOWN-DEBT）：ace-abi source_foreign 25、ui_gen::rust 2、
  ace-host 13——不判 980、不充 PASS。

### 10.4 W3 语言收据（IF-ACE-A2R-AV-LANGUAGE-PARITY/1，PLAN-1168）

W3 签收以 PLAN-1168 的语言收据为前提：A2R 视图 **533 行**（194 基线 + 339 新增）、
429 AV-only = **337 已采纳 + 91 待办 + 1 AV 红（D-1145-06）**；冻结组
`cargo t case-a2r-language-parity` **533 PASS / 520 SKIP / 956 NOT_RUN，exit 0**；收据
身份取 [1168 归档的证据折叠](../../plans/archive/1168-ace-a2r-av-autodown-parity.md)，包括原收据的 suite/whitelist/run/config/tool 哈希与
`freeze_union`（a2r/ace-a2x/auto-test-case PASS，AV 组具名排除）。图形实证与语言收据并行接收：
语言收据不替代 Iced 工程/真窗口证据；§8 的 AXR0 i32 `value:` 岛边界不变。

## 11. WEB 首切片：976 provider 的 UI fragment 消费（2026-11-16）

PLAN-980 WEB 批首个已验切片（B-WEB 任务保持开放）：生产表达式形态经
**976 TS/JS provider**（fragment 接口）发射+执行+宿主映射成立；完整适配器
切换（ts_adapter 四处旧 TypeScriptTrans 委托替换 + 全 UI 合法表面 + 浏览器
挂载档）为后续步。收据见计划 §9 round 23。

- **桥（`ui/ace_ts_provider.rs`，feature=ace-bridge）**：UI 表达式/语句
  **源文本** → 合成包装函数（core 面：int 域；宿主状态=参数/`var` 可变局部；
  体含 return 不补尾——HIR 块图连通）→ `ace_core::source::compile_source`
  （与 976 tsfrag 同一前门）→ `SemanticView`（按源名取函数事实）→ 976
  `emit_{expr,stmt}_fragment`（checked-helper 模式：操作数住 helper 行、
  表达式本体=临时引用；`a2x_*` helper 义务首用序报告）→ **宿主映射**（两跳：
  发射名→源名→reactive 宿主名，如 `count`→`count.value`——词法整词替换；
  976 合同的反应性/捕获/宿主变量职责在适配器）。
- **真 node 验证**：`run_fragment_on_node` 拼宿主驱动（helper 导入+预声明
  宿主变量+fragment 行+断言）跑真 node（FRAG_OK 协议，`A2TS_NODE` 覆写）。
- **永久 case**（`tests/ace_ts_provider.rs` 4 项）：绑定表达式（count+1→
  count.value+a2x_add+node 42）、赋值语句（var sum 可变局部→node 42）、
  未定位/越界=具名拒绝、源类型错误带 ACE 码透传。命令：
  `cargo test -p auto-ui-runtime --features ace-bridge --test ace_ts_provider -- --test-threads=1`。
- **边界**：str/结构形态与 watch/setup 回调形状未接（core 面 int 域+
  fragment 语句面限制——完整合法表面需 text-record/collections 面扩展或
  适配器组合）；ts_adapter 生产委托未替换；浏览器挂载档未建。**无旧
  emitter 回退**：新车道未覆盖形态=具名拒绝。

## 12. MIN-A-UI 通用 Node 桌面入口（NATIVE r13 批，2026-11-16）

PLAN-980 B-NATIVE-I/V/R（r13 重开范围）已验：通用 Node 项目入口 +
**实际 UI-FFI 效果** + **typed 事件回 AV**。收据见计划 §9 round 24–26；
r11 §9 的快照窗口面保留给自己的测试/exe，但 `AUTO_UI_ENGINE=ace` 产品缝
自本批起指向 `run_ace_node_desktop_entry`（§9 引擎缝行为由此取代）。

- **ui980 provider**（`ui/ace_node_desktop.rs`，hooks trampoline）：依赖
  无关注解源经 `build_source` 构建（root=target/ace-node-desktop，新鲜度
  缓存；lang 侧通用注册面 `auto_lang_ace_host::register_source_provider`）。
  **967 冻结 AV 外呼可调用域 = view + 2×i32（`ViewI32I32ToI32`）**——7 函
  数全部 `(view,i32,i32)->i32`：`ui_open`（tag+instances）、
  `ui_apply_text/ui_apply_str`（view 即载荷，instance\*1000+slot 打包，当前
  session）、`ui_apply_int/ui_apply_bool`（tag+打包+值，当前 session）、
  `ui_poll_event/ui_close`（tag+显式句柄）。具名状态码：-1 未知句柄 /
  -2 过期或未开 / -3 越槽 / -4 坏字节 / -5 错车道标签 / -100 hooks 未装。
  宿主与 AV 经同一 DLL 模块（LoadLibraryW 引用计数）共享 statics；UI
  session 状态（显示模型/typed 队列/世代/证据计数）归 auto-ui-runtime。
- **事件回 AV（业务全在 AV）**：窗口点击→typed 队列（世代纪律）→tick
  受控调用点 AV 外调 `ui_poll_event`（事件编码 (instance+1)\*1000+
  (target+1)）→`AceStateEngine::dispatch`（§6 场景重放）→状态差量经 AV
  外调 `ui_apply_*` 提交实际 UI 更新→Iced（`run_app` 泛型宿主，tick 订阅
  驱动）。`text_byte_len` 不是 UI dispatch（判别力反例已固化）。
- **三类源**：ace-hello-minimal 双源（字面量/函数中文）+ `examples/ui/
  ace-node-counter/src/front/app.at`（002 计数业务派生 node）。文本面两
  段：driverless-full（带 model/on）→静态观察面（无 model 的 Hello 类具
  名回退；静态面拒 `on`=具名）。
- **产品缝**（run_vm）：`AUTO_UI_ENGINE=ace` → `run_ace_node_desktop_entry`
  （feature 关=具名拒；r11 `run_ace_native_entry` 保留为快照面 API）。
- **永久 case**（`tests/ace_node_desktop.rs` 8 项 + 排窗 e2e 1 项）：轨迹
  0→1→0→0 与两实例定向 2:1、hello 双源字节级 FFI、坏 Schema（无绑定
  target/未声明 msg）、坏 ABI（未知句柄/越槽）、close/reopen/late 世代
  纪律、byte_len 反例、撤权/复权、车道标签+跨 session 队列隔离+双重
  close（复核 authored）。命令：`cargo test -p auto-ui-runtime --features
  ace-bridge --test ace_node_desktop -- --test-threads=1`（排窗
  `AUTO_UI_ACE_NODE_E2E=1`，prep=构建 example+`--prep-only`）。
- **边界**：f-string 文本叶在两条文本车道均具名拒（沿 §5 既有债务；计数
  值显示走 int 状态槽呈现）；真实鼠标/IME 交互属手工/环境门控档（沿 §9）；
  打包位为 MIN-A 界内约定（实例 ≤4、槽 <1000）；完整 001/002 主题/全部
  组件/Widgets 归 W1 B-AV。

## 13. WEB 切片 #2：fragment 车道覆盖普查（2026-11-16）

PLAN-980 WEB 批切片 #2 已验：类型域参数（int/bool——str 被 profile 拒）
+ **车道覆盖普查冻结表**（`tests/ace_ts_provider.rs::
p980_web_lane_census_frozen_forms`，11 形态逐项 Ok/具名拒）。收据见计划
§9 round 27。

- **关键事实（切换前置义务）**：976 fragment 车道经 `compile_source`
  （**Core profile**）编译——**比较算子（`>`/`==`）、布尔算子（`!`/`&&`）、
  `str` 类型、f-string 插值、多函数源均不在 profile 内**（具名码
  `source.unsupported`/`source.lex`/`source.syntax`）；非字面 var-init
  （参数引用/表达式初始化）触发 `verify.block-structure` 拒（O-C2 形状
  缺口——字面初始化的两步赋值形态 OK）。今日 OK 面=字面 init 两步赋值/
  return 表达式（int 算术）+宿主 reactive 映射+真 node 执行。
- **推论**：ts_adapter 委托替换的实底不是（只是）AST→HIR 线程化——
  生产 UI 表达表面（比较/布尔/str/插值/调用）**先须扩 fragment 编译
  profile/入口**（976 后继或 richer entry），普查表即该义务的可测分母
  （表变化须具名修订，防静默漂移）。

### §13.1 入口扩域评估结论（切片 #3，2026-11-16）

**组件面 = fragment 扩域可行入口（机制已钉）**：生产形态源（`!` 一元/
str/bool 字段——Core profile 具名拒的形态）经组件面 states-only 编译 →
`SemanticView::from_checked` → 976 fragment 发射器可运行（`p980_web_
component_face_entry_fragments`：span 定位→发射→宿主映射→真 node 读值
FRAG_OK）。**形态=脱糖调用链**：handler 内 model 访问脱糖为
`__age_state_<i>_<field>()` 调用——fragment 为调用形，宿主映射面=
"状态函数调用 `fn()` → reactive 值"（吃括号替换，测试已固化）。**O-C3**：
脱糖 drive 的 span 精度（`!.on` 源段定位落到 count 调用——PLAN-964 span
移位同族边界）：精确 per-handler 定位=适配器接线（切片 #4）前置。结论：
WEB 完整切换不需要 976 后继扩 profile 前置——组件面入口路线成立；剩余=
span 精度/逐 handler 定位 + ts_adapter 接线 + 全量切换 + 浏览器档。

### §13.2 逐 handler 精确定位（切片 #4，O-C3 解除，2026-11-16）

`ComponentFragmentLane`（`ui/ace_ts_provider.rs`）：生产形态源 → 组件面
states-only 编译（ops=**待定位 handler 的 msg 重放**——ops 空则 handler
体缺席状态函数，切片#4 探针实证）→ 状态函数 HIR 的 expr **span=原源坐
标** → `emit_expr_at_span(fn, span)` 精确定位发射。**同 span 多表达式取
索引序最大者=组合形**（`!on` 的 NOT 与纯读形同 span，NOT 在后——
`(!l1___age_s_0_on)` 发射实证）；host 映射（`l1___age_s_0_on`→reactive
值）后真 node 取反执行（!false===true）。逐 handler 区域可分辨（Inc 的
`1` vs Toggle 的 `!on`）；越界 span/无命中/未知状态函数=具名拒。永久
case `p980_web_handler_precise_location`。**WEB 剩余**=ts_adapter 四委托
点接此 lane（源 span 从 widget 提取管线取）→ 全量切换 → 浏览器档。

### §13.3 lane 消费真实生产源（切片 #5，2026-11-16）

`ComponentFragmentLane` 坐标基准明确为 **f-string 脱糖后源**（组件面入口
统一脱糖，`ace_core::source::fstr::desugar_fstrings_widget` 公共出口；
无 f-string 源时与原源一致）——lane 暴露 `desugared_source()` 并提供
`emit_expr_at_text`（文本锚包含定位，同 span 组合形优先）。**真实生产
002 全源**（msg 6 变体/model 3 字段/design/f-string/view 内联 lambda）
经 lane 端到端：ToggleMode 的 `!.dark_mode` NOT 组合形（`l2___age_s_0_
dark_mode` 局部名，字段序即局部序）按脱糖源 span 精确定位→宿主 reactive
映射→真 node `!false===true`；Inc handler 同 lane 在 count 状态函数定位
（002 的 `.count += 1` 首现于 view 内联 lambda——**on 块 occurrence 推导**
是适配器配方）。永久 case `p980_web_lane_consumes_production_002_source`。
**WEB 剩余**：OnHandler 方言层 span 捕获 + LogicPayload 源区间线程化 +
ts_adapter 四委托点接线 → 90 项全量 → 浏览器档（多会话）。

### §13.4 提取携带 span → lane 接线（切片 #6a，2026-11-16）

方言 `OnHandler` 增源 span（`#[serde(default)] (byte_offset, byte_length)`
**原源坐标**；on 块解析捕获，view 内联 lambda 铸造形 None）——DIALECT 字段
清单登记 `widget.on.handler.span`（002 计数 6：声明形带、铸造形缺）。
`extract_handler_spans(decl)`（compiler，零涟漪独立面）→ 真实解析管线
（CompilerSession+Parser+extract）→ 提取区间核验 → lane 区间内文本锚 →
NOT fragment：永久 case `p980_web_extraction_carried_spans_feed_lane`
（ace_ts_provider 9/9）。**O-C4**：span 起点落 pattern 中段小偏移（终点
正确、body 完整）——#6b 校准。**观察**：vue_capabilities 10 红=master
预存（stash 取证，疑 981 邻面；KNOWN-DEBT 在案）。**WEB 剩余**：span
起点校准 + 生成器源通道 + ts_adapter 四委托点接线 → 90 项 → 浏览器档。

### §13.5 O-C4 解除：span 语义=body 覆盖区间 + 接线设计决策（切片 #6b，2026-11-16）

**O-C4 解除（重定义为语义而非缺陷）**：全 6 handler span 诊断实证——
`OnHandler.span` 的捕获语义是 **body 覆盖区间**（起点在 pattern 末 token
至 body `{` 之间（±1 token，随 cur_pos 快照点波动），终点=body 闭括号
后；`.ToggleMode` 含 on 块尾 `}` 的 1 token 余量）。**lane 合同只需
expr 包含性**——对全部 handler 成立（002 六例核验）。精确 pattern 起点
不承诺、不需要。

**四委托点接线设计决策（双路线，#6c 起实施）**：
- **路线 A（表达式级，受阻）**：ts_adapter 两处 Expr 委托点直接换 lane——
  **受阻于旧 AST 无 span**（auto_lang_core::ast 的 Expr/Stmt 枚举零位置
  信息；方言 parse_body 产出旧 AST；为每 variant 加 span=语言侧大手术）。
  文本回印定位需 Auto AST printer（不存在）。不采用（本轮裁定）。
- **路线 B（handler 体级，采纳）**：script 生成器按 handler 携
  **源文本 + extract_handler_spans 区间**整经 lane 发射——状态函数 HIR
  内该区间中的 exprs（原源 span）即该 handler 的表达式集，逐 expr 发射
  +宿主映射组装 handler 函数体。改动面：vue/script.rs handler 生成道 +
  VueGenerator 源通道（`generate_with_source`）——UI 侧自有面，无语言侧
  手术。**剩余**：路线 B 实施 → vue_capabilities 全量双轨 → 浏览器档。

### §13.6 路线 B 核心：lane_handler_bodies（切片 #6c，2026-11-16）

`ui/ace_vue_script.rs`（feature=ace-bridge）：`lane_handler_bodies(src,
path, patterns)` → 每 handler 的 Vue script 函数体行（reactive 语义）。
算法：lane（ops=去点 msg 重放）→ pattern**带箭头**锚定位体区间（view 内
联引用无箭头——排除歧义）→ **写目标=体文本 LHS 首个 `.field`**（所有状
态函数含全部 handler 的重放表达式，span 包含性不可区分写路径——具名边
界：单赋值形 002 族已验，多语句/控制流形体归 #6d 结构分析）→ 区间最宽
RHS 发射 → 宿主映射（`l<i>___age_s_<inst>_<field>` → `field.value`，剥
实例段）→ `[helper 行..., field.value = rhs;]`。永久 case
`p980_web_route_b_handler_bodies`（ace_ts_provider 10/10）：002 五
handler 体全派生（Inc=加、ToggleMode=取反、UseAuto=字面量），**Inc 体
真 node 执行 41→42**（a2x_rt helper 就位）。**WEB 剩余**：SFC 拼接
（#6d）→ 全量双轨 → 浏览器档。

### §13.7 SFC 拼接（切片 #6d，2026-11-16）

`splice_lane_handler_bodies(sfc, bodies)`（`ui/ace_vue_script.rs`）：lane
派生体替换编译器 SFC 内对应 handler 函数体——锚=`function <Variant>():
void {` 括号配对；pattern 去点=Variant；只动 handler 体，**锚外段落字节
不变**（模板/状态声明区前后对账断言）。永久 case `p980_web_sfc_splice`
（ace_ts_provider 11/11）：002 真实编译器管线（parse→extract→
VueGenerator SFC）+ 六 lane 体 → splice——Inc/其他 handler 体替换、
template 与 pre-state 区 byte-identical、ToggleMode 取反体就位。
**WEB 剩余**：`generate_sfc_with_lane` 一体化入口 + 90 项全量双轨 +
浏览器挂载档。

### §13.8 一体化入口 + 覆盖普查 v2（切片 #6e，2026-11-16）

`generate_sfc_with_lane(src, path)`（`ui/ace_vue_script.rs`）：源文本 →
真实编译器管线 SFC + lane handler 体拼接，一调返回 `(sfc, bodies, absent)`
——**absent 中的 handler 保持编译器旧道体**（双轨期合同：缺席不拒绝）。
**覆盖普查 v2 冻结表**（`p980_web_unified_entry_census_v2`，代表性能力族
语料，2026-11-16 实测）：msg 引用赋值族全覆盖（counter-3h=3 spliced、
str 字面量=1）；无 on 块/watch-only=passthrough（0 spliced）；
**参数化 handler（`.Add(t) ->`）= lane 缺席，旧道保持**（#6f 扩面：参数
进入 lane 体）。ace_ts_provider 12/12。**WEB 剩余**：参数化 handler 扩面
→ 90 项全量双轨 → 浏览器挂载档（013/017 playwright 先例）。

### §13.9 参数化 handler 域缺口具名（切片 #6f，2026-11-16）

**结论**：参数化 handler（`.Add(t) ->`）与内联 lambda 铸造 handler 的 lane
覆盖**不是 UI 适配器可闭合项**——根因=组件面 `ScenarioOp::Send` **无
payload 字段**（参数化事件不可场景重放，状态函数 HIR 无从携带参数）+
铸造形无源锚。属**语言侧后继义务**（979/981 谱系扩展 ScenarioOp 或参数
绑定面）。双轨期合同下二者永远走编译器旧道直至语言侧交付。普查 v2 冻结
表已扩两行（param-handler/inline-lambda-only=absent；ace_ts_provider
12/12）。**WEB 剩余（UI 侧）**：90 项全量双轨（普查表=分母仪表）+
浏览器挂载档（013/017 playwright 先例）。

### §13.10 全量双轨普查 + 语言侧前置清单（切片 #6g，2026-11-16）

**双轨普查冻结聚合表**（`p980_web_full_dual_track_census`，ace_ts_provider
13/13）：vue_capabilities 全部 83 源语料（文件级 r#"…"# 提取）经
`generate_sfc_with_lane`——ok=72 / err=11（2 store + 9="duplicate view
block"族=**master 预存红同族**，归 triage）/ spliced=0 / absent=23。
**state-slot 同长归一化**（`state {`→`model {`，5↔5 字节 span 零位移）
已入 lane compile——匿名 msg+state 形态可进 lane。

**语言侧前置清单（组件面语法域缺口×3——非 UI 可闭合，979/981 谱系）**：
①`ScenarioOp::Send` 无 payload（参数化事件不可重放）；②具名 msg 语法
（`msg Msg {...}`）不在组件面槽位语法——真语料主导形态；③参数绑定面
（铸造 lambda handler 无源锚）。三者交付前，真语料 handler 体全部走编译
器旧道（双轨期合同——缺席不拒绝）。**WEB 批 UI 侧状态**：机制链全通
（组件面→HIR→span 定位→发射→reactive 映射→函数体→SFC 拼接→一体化
入口→双轨仪表），交付切换的语言侧前置已具名；浏览器挂载档待做。

### §13.11 浏览器挂载档（切片 #6h，2026-11-16）

`examples/ui/ace-web-lane/tests/test_lane_browser.mjs`（013-todo 先例：
playwright 解析→无头 chromium→DOM 断言）+ 永久 case
`p980_web_lane_browser_mount`（排窗 `AUTO_UI_ACE_WEB_E2E=1`）：002 的
lane 派生 Inc handler 体在**真实浏览器** reactive 宿主（`{value, notify}`
对象 + DOM 更新回调）中执行——点击按钮 → `a2x_add(count.value, 1)` →
`count.value = t0` → DOM 文本 41→42。a2x_rt helper 内联（ES module 的
export 语句剥除/checked-add 语义按 rt_body.js 冻结式手写——`<script>`
非 module 环境限制）。ace_ts_provider 14/14。**WEB 批 UI 侧全部项已交**
（机制链 + 双轨仪表 + 浏览器档）；真语料 spliced 切换待语言侧前置×3
（§13.10）。

### §13.12 参数环境 + 内联 lambda origin：981 B-W1 消费（切片 #6j/#6k，2026-11-17）

981 B-W1（IF-981-EVENT-PAYLOAD-B/MSG-B/PARAMS-B 落主）后，WEB lane 消费
三接口恢复并扩展带参/内联 lambda 覆盖：

- **param handler=声明级检查函数道**（#6j）：`Send` 对载荷变体是 arity 域
  错误（981 语义）→ ops 只含 unit handler；带参 handler 的发射源=组件面
  为每个 handler 铸的 `__age_hv_<n>_<h>_<pos>` 检查函数（形参=真 handler
  形参，载荷类型来自声明拼写）。lane 以 span 相交发现（`check_fn_covering`），
  发射后 `___age_hv_` 发射名按位映射到 SFC 函数签名形参名（`p<i>___age_hv_
  <n>_<h>_<pos>` → `params[pos]`）。无代表值、无假数值：str 载荷 owned
  转移=`a2x_str_clone`（单次求值拷贝，PARAMS-B 语义）；多载荷
  `(int,int)`=双参参与求值（`a2x_add(dx, dy)`）；bool 直读；float 等不可
  承载载荷不铸检查函数=具名缺席（fail-closed，981 派发守卫同族），旧道承
  载。无参数环境（unit spec 求导载荷变体）=编译期具名拒（arity 域错误，
  零效果）——不再像 981 前拼接常量体（"spliced=1 不等价动态载荷支持"的
  判别由 `p980_web_param_environment` 分列承担：typed/fragment/splice/
  node + 双负控）。
- **view 内联 lambda=值函数道**（#6k，V-EVT-B-ORIGIN 与 981 LANGUAGE 联
  合）：语言侧（`age_component.rs` 组件面）为 view 树（含命名 view）的
  每条 `Lambda(assigns)` 铸 `__age_vl_<seq>` 值函数（DFS 序；字段 init
  let + 赋值体（`.field`→实例局部，无参环境）+ return 首字段；赋值 RHS
  **原源 span** 保留；`__age_vl_` 入保留名表）。UI 侧：脱糖源 `=> {` 区
  间清单（`lambda_body_regions`，`desugared_lane_source` 公共坐标出口与
  lane 同基准）↔ 带体 `__evt_*` 铸造 handler（方言 mint 计数序；空体=
  bare-input sync/空 lambda 不配对）——计数失配全体缺席（fail-closed，
  不猜测配对）。SFC 合成 `__evt_*` 函数体经 lane 拼接（真实 body/origin：
  原 span→值函数→发射→SFC 一一可追）；负控：拼接体不得是旧 TS fallback
  形（`n.value += 1`——lane 形=`a2x_add` helper）。002 真源端到端 9/9
  （6 on-block + 3 view lambda 全 lane 派生）。
- **lambda 体结构化（PLAN-980 lambda-if 刀，2026-11-19）**：值函数道从
  assigns-only 扩为**结构化语句面**——`Lambda` 投影携带 `stmts`
  （Assign/If 序保持；`assigns`=深平铺兼容面；调用形仍 foreign 不铸，
  #6p 合同不变）；`lambda_value_fn` 对 `If` 递归降版 `Stmt::If`（分支
  独立、view-stmt 方言无 let=无 scope 遮蔽；cond 与分支 RHS 原源
  span），HIR→a2x-ts `if/else` 文本经 `stmt_fragments_in` **If 整语句
  发射**（on-if 刀 e 环机械复用——分支赋值不裸喷成无条件序列、条件不
  丢；UI 侧零产品代码改动实证）。深验证面：通道值位置拒与 frontdoor
  绑定收集覆盖 If cond+分支 RHS（`walk_stmt_exprs` 模块级共享）。
  **零文法改动**（grammar-id 零漂移，ace-source 冻结面实证）。永久用
  例：core `plan980_lambda_if`（5：结构化投影/序保持/else-if 链/嵌套/
  调用形 foreign）、av `plan980_lambda_if`（4：铸造可判别 `__age_vl_0`
  /分支未声明字段拒/cond 未绑定名拒/调用形不铸负控）、UI
  `p980_lambda_if_lane`（区间发现+If 整语句片段+a2x_add 判别器+缺席
  负控）+浏览器排窗档 `p980_lambda_if_browser_mount`（toggle 两分支
  真实走到）。005 语料归因：str `!=` 条件铸造绿；整例缺席=use/style/
  design 既名墙连带（剥离墙片段 3/3 派生）。
- **浏览器档**：`test_lane_browser_params.mjs`（真实 input 事件实读参/
  多载荷点击/bool 点击）、`test_lane_browser_lambda.mjs`（真实点击
  5→6）与 `test_lane_browser_lambda_if.mjs`（toggle 两分支真实走到）
  ——playwright 无头 chromium，排窗 `AUTO_UI_ACE_WEB_E2E=1`。
- **census 具名修订**：v2 表 #2（param-handler 0→1 恢复拼接 + param-read/
  float-payload 行）、#3（inline-lambda-only 0+absent→1）与 #10
  （2026-11-19 lambda-if 行新增——if 体 lambda 翻转为结构化铸造+If 整
  语句 lane 发射；005 族，判别力=`p980_lambda_if_lane`）。全量普查聚合
  (83 源 ok=72/err=11/spliced=0/absent=23) **未变**——真语料阻塞形非
  param/lambda（其主导形=无 on 块结构源/多语句体/store/computed 族，#6d/
  #6g 具名边界保持）。
- **边界（诚实）**：单赋值 handler 家族（002 族）为已验面；多语句体/控制
  流/局部 var 归 #6d 结构分析；真语料全量 spliced 切换仍是 WEB 批剩余义
  务（B-WEB-I/V/R 勾选前置）。981 冻结 hash 已由其 owner 重基线（grammar
  零改动，#6i 语义差注明）——r41 两红已闭，非 980 面。

### §13.13 V-B-WEB 处置：text-leaf 门放宽 + state 别名 + 多赋值发射 + census taxonomy（切片 #6l，2026-11-18）

- **text-leaf 形状门只约束文本观测车道**（lang `age_component.rs`：`emit_view_texts=true` 才要求 view 含 `text` 叶）——states-only 车道（状态/检查/值函数，无文本叶发射）不依赖文本叶；button/input-only 真实工程视图（vue_capabilities 主导形态）经 states-only 可编译可拼接。完整文本观察车道保持原门。
- **方言 `state` 槽位别名=model**（auto-ui `declarations.rs`/`grammar/widget.rs`）：与 lane/ACE 侧 #6g 同一别名在方言层落定。此前 `state {}` 落 widget 体 fallback 臂被误解析为**视图元素**，真 `view {}` 随之伪报 "duplicate view"——vue_capabilities parse 族 3 预存红（cap_unused_handler/cap_null_init/cap_event_arg，898-N5 时代已知债）的根因。`model`+`state` 并存仍按重复拒绝。ACE 语法零改动（UI 侧归一化承载不变——无 grammar-id 扰动）。
- **多赋值逐语句发射**（lane `stmt_fragments_in`）：按 Assign RHS 表达式 span⊆handler 区间选取、语句序=源序、`emit_stmt_fragment` 逐句发射。HIR Stmt 无 span（按 value 表达式 span 过滤——字段 init/return 的 span 在区间外天然排除）。**语法层只收平铺 `.field (=|+=|-=) expr`**（`age-view-stmt`）——控制流/let/调用在语法层被拒，**不可能被静默展平**（错误语义防线）。片段临时名按片段改号（`t3`→`t{k}_3`）防多片段同域 `const t0` 撞声明（片段文本里裸 `t<digits>` 只可能是发射器临时名——其余名字族走 `l<i>_*`/`p<i>_*`/宿主映射名）。
- **976 片段接口缺口（#6l 实测）**：owned 局地的赋值/返回语句片段引用函数域簿记变量 `a2x_ret_owned_skip`，其 `let` 声明只在整函数发射路径——片段文本裸引用。宿主边界统一补声明（引用才补）。同族：`a2x_str_free` 等簿记 helper 由宿主按需内联（JS-string 宿主归约=no-op）。
- **`widget_emit_set` 名册精化**（vue/mod.rs）：prop 派生 Pascal emit 只有 handler 体**实际调用**（`on_x(...)`/`props.on_x(...)`）才入名册——声明而未调用的 prop 让父侧名册谎报（`@Delete` 永不发射，真名=消息变体 `DeleteBlock`；cap_444_callback_channel 直通断言红）。
- **census 具名修订 #4**：(72,11,0,23)→**(75, 8, 1, 27)**——state 别名解锁 parse 族 3 源（err-3）；[15]（无 text 叶源）spliced（+1）；新 parse 通源 handler 入缺席分母（absent+4）。
- **缺席分母 taxonomy（七族具名，逐族归属）**：①`$event` 视图实参/元素括号属性行（`input (placeholder: …)`）等**年龄面语法缺口**族——语言面收敛决策（跨 981 冻结语法，非 UI 适配器可闭）；②float/f64 模型字段与 float 载荷——981 明确不支撑域（fail-closed）；③双 widget 同文件源——组件面单 node 形状（IF-981-MODULE 域）；④控制流/let/var/调用 handler 体——组件面只收平铺赋值（语法层拒，需语言面体模型扩展决策）；⑤空体 handler（无可发射语句——语义 no-op）；⑥引号事件键/handler（`."save"` 形——语法缺口族①）；⑦store/HTML 片段伪源（提取伪影，非 widget 源）。
- **vue 门（V-B-WEB 具名命令）**：72/82→**77/82**——余 chart×5=PLAN-643 契约分歧陈旧断言（chart 元件已降 name-only（tier=package_origin），官方组件包持真契约；测试仍断言内建 vue mapping——归属 chart/官方包线处置，不单方弱化）。vmodel_fold 断言刷新至 Plan 008/DEBTS #6 单参取文本的后来设计。
- **边界（诚实）**：语料全量 spliced（1→全覆盖）剩余=七族 taxonomy——①④⑥为年龄面语法/体模型收敛（多年面、跨 981 冻结 grammar-id，需语言面 owner 决策）；②为 981 不支撑域；③为 IF-981-MODULE；⑤⑦语义上无可拼接。B-WEB-I/V/R 勾选前置于上述族的归属处置。

### §13.14 年龄面语法收敛 I：事件绑定调用形/事件键修饰符/元素括号属性（切片 #6m，2026-11-18）

- **语法**（`auto-source.at`）：`age-event-key`（ident 基名+`age-event-key-mod` 尾规则链，`onclick.self`——双 AGE 面）；`age-event-binding`（`.Msg(args)` 调用形+`age-event-binding-args`/`age-event-arg`——仅 age-component；**多步 opt 不被组合器支持**，括号段/体块段归子规则）；`age-element-props-block`（`input (placeholder: "s") { … }` 括号属性行+可选体块——仅 age-component）。
- **`$event` 承载**：UI 侧**同长归一化**（`$event`→`nevent`，6↔6 字节 span 零位移，沿 state→model 同法；lane 编译链与公共坐标出口双接线）——不引入全局 token（首版 evt-dollar token 实测扰动**全部 15 个 profile** 的 grammar-id，撤回）；归一化后按普通 ident 进 pratt 实参。**投影保留实参**（PLAN-106 改判，2026-11-22）：事件绑定调用形投影为 `MethodCall{recv: self, args}`——**作者载荷**（`onclick: .SelectCity("beijing")`）随参数保留，AV 桥按钮载荷据此派发；`$event` 归一化通道形（`nevent` ident）在消费侧 fail-closed（点击时读状态具名拒），本面不求值不验证。
- **grammar-id 具名重基线**（981 `plan981_grammar_scope` 内注明，975 先例法）：仅 `age-component`（1fb56340…，前值 96ecc437…）与 `age-package`（874a32e1…，前值 14561796…——共享 age-event-key 规则族）两值漂移；**其余 13 profile 逐字节不变**（实测对照冻结值）。
- **census 具名修订 #5**：(75,8,1,27)→**(75,8,4,24)**——[4]（modifier 键）、[18]/[59]（$event 绑定，含括号属性形）spliced；absent-3。
- **剩余缺席族**（taxonomy 更新）：③双 widget（IF-981-MODULE）、④控制流/let/调用体（语言面体模型扩展）、⑤空体、⑥引号事件键/handler（引号键族——本批未收，方言层合同）、②float 域、⑦伪源。①的括号属性/修饰符/$event 子族已闭。
- **永久用例**：lang `plan980_web_grammar_6m.rs`（四形编译）；UI `p980_web_event_arg_forms`（三形端到端 lane 拼接）。

### §13.15 ③ node 选择器（切片 #6n，2026-11-18）

- **语言面**：`compile_component_scenario_states_at(src, …, node_index)`——多 node/widget 同文件源按声明序**选一编译**（越界具名拒）；None 形态保持单 node 形状门。命名仍单 node 形（`__age_state_0_<field>`——非选中 node 不进本编译）；**无组合/跨引用语义**——完整多 node 组合=IF-981-MODULE 域边界保持。
- **UI 面**：lane `compile_at`/`lane_handler_bodies_spec_at`；`generate_sfc_with_lane` 逐 widget 生成并**聚合** bodies/absent（单 widget 源行为不变）。
- **census 具名修订 #6**：(75,8,4,24)→**(75,8,4,26)**——[65][66] 第二 widget（空体）经选择器入分母；两源第一 widget（载荷声明+参数 handler）**仍缺**：widget 头参数表（`widget N(props)`）不在年龄面语法+④调用体/`;`分隔——[65]/[66] 全解锁的下一层（w1 独立编译已证选择器机制正确）。
- **永久用例**：UI `p980_web_multi_widget_node_selector`（逐节点发射/一体化聚合/越界负控）。
- **剩余边界（④/⑥ 终局陈述）**：④控制流/let/调用体=**外部名面**（`fs.read_dir`/`listusers`/`complete`——back.api 导入+FFI/方法/动态值；无外部名的纯结构扩展零语料收益）——需 use-import/foreign-contract（967/973 谱系）设计决策后才有安全承载，不做未验证旁路；⑥引号键族实查**零拼接收益**（全为空体/PARAMS-B 受阻源）。widget 头参数表+`;`分隔=④ 子项随该决策一并评估。

### §13.16 调用语句域合同：fail-closed 承载（#6o）+ 通道调用完整承载（#6p，2026-11-18）

本节合并落档 #6o 的调用语句 fail-closed 合同（其收据引用的 §13.16 此前未写入规范——#6p 补档并实装）与 #6p 的通道调用承载。

**事实修正（#6p 探针证伪 #6o 前提）**："wide-ops 无调用后缀"不成立——pratt 调用后缀一直在场（文法 `call` 块 + 引擎 WantOp 臂）：`.x = on_select(1)` **解析通过**、在 **Bind** 阶段以 `source.undefined` 拒；调用**语句**形经 #6o `age-view-call-stmt` 解析。#6o 后实况缺口（master 在场）：①通道调用（callee=widget 头参数/宿主通道 prop）无承载——检查函数只铸赋值，**调用语句被静默丢弃**（[65] `.Bump` 拼接体只有 `n.value = next;`，`on_select(next)` 丢失）；②`handler_check_fn` 不守 `body_foreign`（#6o 收据声称"检查函数不铸"，实际照铸→部分体 verify+部分拼接）；③域外调用 handler 进 ops=整 lane 编译失败=**兄弟 handler 连带全体缺席**。

- **通道调用（语句位）完整承载**：callee ∈ widget 头参数 → 投影为 `ComponentChannelCall` 行（channel/args 原源 span；具名实参不收=fail-closed）；**实参经检查函数死 let 验证**（无注解推断；形参/字段可见性+类型/ownership 共享 verify 真核——`on_x(typo)` 红 `source.undefined`；未验证拼写绝不进拼接体）。lane 发射：赋值片段与通道行按**源 span 序 merge**；通道行=emit 契约事件形（`on_x` 去 `on_` 的 Pascal 形 ∈ msg 变体 → `emit('<Pascal>', args)`）或回调 prop 形（`props.on_x(args)`）——老道 PLAN-668 R-23/Plan 444 同约定（SFC defineEmits/defineProps 声明机制承载）；实参按精确 span 经 a2x-ts 发射+宿主映射。
- **fail-closed 闭合**：`body_foreign`（let/if/非头参数调用——④外部名面族）handler **检查函数不铸**（#6o 合同实装）→ lane 具名缺席（旧道承载）；**值位置**（赋值 RHS/通道实参嵌套）通道调用=效应作值，域内具名拒 `source.age.component-unsupported`（非泛化 `source.undefined`）；**ops 派发**通道 handler=零效果具名拒（场景重放车道无宿主，不做丢通知的部分重放）；view 内联 lambda 体含非赋值语句→值函数**不铸**（此前静默跳过调用语句=部分拼接丢句，同族闭合）。
- **ops 豁免（兄弟保全）**：lane 侧方言预扫描——handler 体含调用语句（裸 `f(...)` 表达式语句）的 unit handler 不进 ops（通道走检查函数道；域外走缺席）；此前任一调用体进 ops=编译失败=全体缺席。
- **census 具名修订 #8**：聚合 (75,8,7,23) **不变**——[65] 计数在 #6o 已计入（部分拼接态）；本切片修**内容正确性**（`.Bump` 体补全 `emit('Select', next);`）与兄弟保全语义；判别力由 `p980_web_channel_call_lane` 六臂断言承担。
- **永久用例**：lang `plan980_web_6p_channel_call.rs`（六例：行投影/值位置拒/ops 拒/死 let 判别力/域外标记/foreign lambda）；UI `p980_web_channel_call_lane`（完整体文本/混合兄弟/props 形/RHS 缺席/lambda 缺席）。
- **剩余边界（具名）**：④完整承载（外部调用 `fs.read_dir`/`listusers` 等进受检体）=976 后继目标域决策（a2ts.foreign-unsupported 域合同变更，§13.15 终局陈述保持）；lambda 面通道调用承载=后续切片（本批只闭"不铸"防丢句）；watch/lifecycle 体调用语句仍按方言合同跳过（#6o 边界）；`on` 块/lambda 体多语句单行形（`a; b` 不换行）=`list-nl` 文法既定边界。

## 14. UI-W1-AV 接收（PLAN-1071，2026-11-19）

- **接手关系**：980 §0 移交表——B-AV-I/V/R 与 981 SESSION/LANGUAGE/PROOF/FUSION/CONTENT 中传统 UI、Widgets 与 UI 基线混合见证所需 AV 格归 1071（UI-W1-AV，GOAL-002）。本计划承接 980/981 已交基础，按组件组先交正式子面；游戏与扩展场景完整 AV 由 1075 接。
- **U01 输入子面（正式交付）**：980 phase fold #14（lang `95b0ccb49`/ui `91d549ea`）——`ace_node_desktop` 11/11（CPU+真窗）、`p980_u01_window_input_e2e`（真窗键入 i0 `你好Auto`/42、`abc` 具名拒零效果、i1 `乙侧`/-5、两实例隔离）、`p980_node_desktop_permission_revocation_refuses_before_dispatch`（撤权）、关开/late/双关。
- **981 W1 五组证据汇入**（绑定 `3047b3481`，980 §9 :1070 入账）：G-INSTANCE 双实例 2:1、G-LIFECYCLE 关开、G-VIEW/FRAME/INPUT 75/75、G-BADEDIT 坏编辑保旧（会话侧语义归 auto-ui R64-1）、G-RESOURCE 会话腿资源归零（AGE 节点资源面归 UI058/1068）。
- **生产入口收据（1071 实跑，2026-11-19）**：`ace_ui_hello` 7/7（含真窗 e2e）、`authoring_session` 4/4、`mixed_regions_lifecycle_flow` 7/7、`desktop_behavior` 11/11、`image_surface_contract` 1/1、`plan041_instance_ownership` 4/4、`plan033_b1_scope_isolation` 2/2、`theme_scope_isolation` 4/4、lang `ace-source` PASS / `ace-av` 1426/1428。
- **010 列表字段边界（交 1072 共享接口）**：`010-contact-form` 的 `faqs`（list-of-structs）为**仅视图数据源**（model 只读、`for` 渲染、无事件写）；列表字段在生成面按只读数据源处理（Vue v-for/等价），不作为可变 state 通道；AGE 列表语义归 collections owner 单写。
- **预存红台账（具名排除）**：lang `ace-av` `host_console::{av_console_entry_selection_cannot_bypass_main_policy, av_console_owned_front_door_enforces_console_entry_only}`（981 §9 既有漂移）；UI `gallery_vue_golden`（auto-os widgets-gallery 源↔auto-ui golden 基线跨仓漂移，V-B-PARITY 面归 985/auto-ui owner 线，983 r25 已点名）。
- **边界（保持）**：U02–U06 示例级 AV 完整逐例仍压 980 ④-A 解锁路径（980 §9 :1739「B-AV-I 保持未勾——全分母仍压 ④」）；`UI-W1-AV` 最终汇总收据由 980 `B-AV-R` 签发（981 §9 交接约定），本接收记录其已交子面与生产入口证据，不冒全包完成。
- **PLAN-104 补记（U02 AV harness 能力与边界，2026-11-19，merge 落地）**：AV 组件面 `ace_node_desktop` 的显示模型 harness 现支持——①view 条件项按实例状态求值可见性（不可见叶不呈现、叶序保持）；②元素 label（`h2`/`span` 族）作为展示行（不占 AV 叶编号）；③`view for` 循环体叶按仅视图数据（`ComponentViewDataField`）展开为具体叶（010 faqs：4 项×q/a=8 叶），不支持形状具名拒；④`style` 面不被 harness 消费（按原字节空白化，样式由 A2Vue/1072 负责）；⑤`ui_apply_bool` 的 Auto 面标量为 `i32`（0/1）。**保持边界**：foreign handler（`print` 等，D-④-4）在 AV 与 Vue lane 均具名缺席（`absent`/零效果拒）；entry-λ `oninput` 与无消息输入在 AV **场景面**无派发面，输入类格以 A2Vue 收据为准（2026-11-19 用户裁定；**事件车道上的入口 lambda 输入已由 PLAN-131 T-22 放开**，见下条）；U02–U06 示例级 AV 完整逐例仍随 ④-A 解锁路径推进。
- **PLAN-131 T-21/T-22 补记（AGE 组件面事件车道，用户裁定 2026-11-27）**：
  - **`math.round(f64) -> f64` 受检宿主名合同**：签名 `round(x double) double`，纯函数、无副作用；取最近整数，**中点远离零**（与旧 VM `Math.round` 即 `f64::round` 逐位一致，`round(-0.25)` 为 `-0.0`）。合同登记在 `stdlib/ace/age/math.at` 的文档块，执行体在事件车道上以 AST 铸成（包面词法没有 `double` 类型词）。组件面上 `math.round(args)` 绑定到它；f32/int 实参与 arity 错是具名拒绝，不做宽度转换；未登记的 `math.*` 名字 `source.import.unresolved` 点名拒绝，库里的 f32 族（`math.floor`/`sin`/…）在组件面 `source.import.unsupported`（登记在包面）。永久 case：`av/tests/cases/plan131_math_round.rs`。
  - **入口 lambda 输入的派发面**（追认范围：003 所需的 AV 组件输入事件）：视图事件位上的 `() => {…}` 在事件车道上编成隐藏 handler（`__age_view_lambda_<序>`，序＝视图遍历序）。输入框绑定了字段时，**绑定字段先接收类型正确的值，再执行 lambda**；键入文本按字段类型解析（double 按 f64），非法输入报错且字段与事件状态都不变。永久 case：`plan131_entry_lambda_inputs_dispatch_and_take_f64_literals_on_operators`、`plan131_entry_lambda_writes_the_bound_field_before_the_lambda_body`。
  - **浮点字面量按上下文定型**（追认范围）：仅当运算另一侧已是 `f64` 时，**无后缀十进制浮点字面量**按原文直接定型为 `f64`（事件车道编译入口按 span 登记，不经 f32 中转）；显式 `f32` 字面量与已定型的 `f32` 值仍按原规则拒绝混宽运算，普通 Auto 入口沿用现行规则。`double` 字段的不带后缀字面量初值同理按字段声明类型定型。永久 case：`plan131_f64_literal_typing_stays_within_the_ratified_scope`。
  - **PLAN-1151 补记（作用域更正，2026-11-28）**：上面两条 T-21 规则里的 `math.*` 改名与嫁接**只属于组件面事件车道**。包面与场景车道里的 `math.cos`/`math.sin`/`math.floor` 等仍按 PLAN-116 由绑定器层的 `std::age_math` 嫁接解析，不改写成 `__age_math_<f>`；未登记的名字在包面仍是具名拒绝。包面的 `math.round` 不在 `std::age_math` 嫁接里（`unknown function std::age_math.round`），是既有的具名边界，本补记不改。T-21 的实现曾把改名写进两条车道共用的表达式重命名，使包面上的 `math.cos` 落成 `unknown function __age_math_cos`（画廊 donut-chart 页因此退出 4）。
  - **PLAN-1151 补记（`List` 值参数的类型）**：legacy widget 头上的 `List` 值参数（`(data: List, …)`）按默认值定型——没有默认值与空默认 `= []` 同为裸 `List`（元素 `Dyn`）；非空默认值给出元素类型（`["v"]` → `List<str>`）。此前没有默认值即判「无类型」，master 上的表现（实测）分两种：有调用点且传字面量数组（`AreaChart (data: [1, 2])`）被 `source.age.widget-prop-type` 具名拒绝；没有调用点（画廊外壳只导入图表组件，实例化在页面里）时参数不生成输入形参，handler 里的 `.data` 读无法改写，留下 `self`（画廊图表组件的 `.Init`）。有调用点且实参是父组件的模型字段时（如 `data: .rows`）此前就能通过：`widget_lists` 的调用点推断按调用方的列表类型给参数定型，字面量与局部量不触发这条推断（实参是字面量时见上，省略该参数是 `source.age.widget-prop-required`）；行为不变。现在三种情况都可编译，与 `= []` 一致。永久 case：`core/tests/cases/plan1151_package_value_params.rs`。按字符串键读取 `Dyn` 行的值（`var v = d[f]`）不在本条内，由 [PLAN-1152](../../plans/archive/1152-age-dyn-row-field-reads-in-package-handlers.md) 裁定。

### PLAN-117 的 W1 U05 接收（Windows AV/Iced）

AutoUI `fdde1591`、AutoLang `249e836b2` 提供下列入口。实窗回放使用 AutoUI `8894c9ef`、AutoLang `c3593fe12`、AutoOS `cdb4883`、AutoDown `45b642d` 和 AutoWeb `26d085f`。AutoLang `30780612c` 收窄普通短路表达式的临时值作用域，受检 AGE 包执行路径保持一致。交付源码与复审源码逐字节一致，实跑明细见 AutoUI PLAN-117 §9。

| W1 原入口 | 实窗接收结果 |
|---|---|
| 029 Photo Gallery `src/front/app.at` | 浏览真实目录、打开嵌入视口并再次返回列表。含保留字符的目录请求在 503 后可返回根目录并重新进入，首扫也可单独恢复。移走原图触发 `OnError`，放回触发 `OnLoaded`。各次会话正常关闭。 |
| 031 Image Viewer `src/front/app.at` | 载入 320×240，观察 1.25 倍缩放、−40 px 平移和视口裁切。确认坏图恢复及 JPEG、PNG、WebP、Alpha、EXIF。关闭查看器或撤销授权时回收私有媒体访问。 |
| AutoOS Widgets Gallery 原 Carousel 页 `src/front/pages/carousel.at` | 从原侧栏打开，验证 Basic、Sizes、Spacing、纵向手势、横向误拖、首尾循环，以及离开路由后重新挂载。原画廊首页仍报 `expected fn, found widget`。 |

本次接收限定为上述三条 Windows 行，其余 U05 行保留在原 W1 分母。语言阶段原固定组结果为 4,215/4,239，显式准备运行时后同归档 Native 原用例复放通过，有效结果为 4,216/4,239。AutoUI 为 86/87。计划收据保留整体命令的非零退出，以及 23 条已登记语言失败和 1 条已登记 Chart 失败。

### PLAN-121 的 W1 U06 接收（Windows AV/Iced）

原入口、实窗回放及两仓验收基线见 AutoUI PLAN-121 §9。

| W1 原入口 | 验证结果 |
|---|---|
| 021 Blog Viewer `src/front/app.at` | Iced 使用原声明的应用后端，实窗读取种子列表、筛选、打开详情并返焦。验证点赞往返、编辑发布、删除和缺失文章后重试。外壳和路由页共享应用 Store。活动会话拒绝重复打开，关闭后释放旧会话，重开后恢复原种子。 |
| AutoOS Widgets Gallery `src/front/pages/navigationmenu.at` | 从原 Gallery 外壳打开。方向键移动，Enter 打开内容，Escape 和子项激活恢复触发器焦点。离页释放页面组件并拒绝迟到事件。键盘行为由原 Iced 窗口组件及 AccessKit 回读验证。 |

### PLAN-122 的 W1 U06 接收（Windows AV/Iced）

028 Launcher 通过原 `src/front/app.at` 及 `ace_node_desktop_window --source` 进入受检 AGE 包，装配原 096 CommandPalette。原窗口及后续冻结候选的执行版本与记录见 AutoUI PLAN-122 §9。

| W1 原入口 | 验证结果 |
|---|---|
| 028 Launcher | 列表回放核对查询、方向键和确认，独立宿主的 Stopwatch 具名拒绝后可继续编辑。两次 Escape 依次清词及关闭，关闭会话后丢弃迟到事件。Thumb 确认后读回 Notes 启动请求和最近项，Launcher 隐藏（`visible=0`），窗口运行器退出 0。受检 Iced 验证双向 Tab、查询和焦点保留以及两态遮罩覆盖 1280×800 内容区。 |

原 096 Settings 的 local 模式按 VM 的顺序过滤同一组命令，作为组件对照。其余 U06 项沿 980 原验收范围跟踪。

### PLAN-116 的 W1 U05 接收（Windows AV/Iced）

原样播放器入口为各自的 `src/front/app.at`。两仓可消费提交、依赖版本及复审真窗收据见 [AutoUI PLAN-116](../../../../auto-ui/docs/plans/archived/116-autoui-media-players-av-vue.md)。

| W1 原入口 | 实窗接收结果 |
|---|---|
| 020 Music Player | 原生代理扫描真实曲库 393 首。实窗验证播放、暂停和恢复、前后换曲、进度定位及自然曲末续播。列表末尾播放完毕后停止。切曲后接收当前来源的回报，关闭清除模型和绑定。 |
| 030 Video Player | 原生代理扫描 14 个视频并显示 3 个目录分组。实窗验证播放、暂停和恢复，50% 定位到 24.7145 秒并更新进度，关闭清除模型和绑定。受检 AV 的本地文件对话框按取消处理。 |

### PLAN-1146 的 W1 U03 接收（Windows AV/Iced，015-notes）

原入口为 `examples/ui/015-notes/src/front/app.at`，经 `ace_node_desktop_window --project … --back-origin http://127.0.0.1:8080` 进入受检 AGE 包面；后端是应用自己的生成 Rust 服务（`auto service --server rust`，自示例目录启动）。原入口、回放命令与两仓交付身份见 [PLAN-1146](../../plans/archive/1146-age-component-notes-015-av-replay.md) §9 round 7；适配清单见下文「015 Notes 原样装载的包面适配」。

| W1 原入口 | 验证结果 |
|---|---|
| 015 Notes | 原样源装载并渲染（`frames_rendered=1`、`errors=[]`、116 个元素、31 个动作站点）。Init 链取回 6 条种子笔记并算出标签与文件夹词表。真实回放并逐项核对后端：文件夹筛选（`st_active_folder=pinned`）、标签筛选、搜索（`st_search=…`，列表收窄）；选中笔记（`st_active_id` 与草稿随之切换）；编辑标题后在切换笔记、置顶前落盘（`update_note`）；置顶翻转（`toggle_pin`，PATCH）；新建（`create_note`）；删除经确认对话框（`DeleteArmed` → `DeleteConfirmed`，`delete_note`）。每次回放 `errors=[]`。 |


### PLAN-1153 的 W1 源码解析与包绑定补接收（Windows AV/Iced；011/018/026/007）

原入口、冻结预期、回放命令与两仓交付身份见 [PLAN-1153](../../plans/archive/1153-age-w1-source-parsing-and-binding.md) §6 与 §9。四例都是 `examples/ui/**` **零改动**的原源经 `ace_node_desktop_window` 进入受检 AGE 面；修复只在语言仓与宿主（包面 prep、SQLite 宿主桥、窗口示例）。包面的视图文本在证据的 `frames[].labels`（壳件）与 `routes.page.frames[].labels`（路由页），不在 `sessions[].labels`——`errors=[]` 不足以判定路由页通过，还要看 `routes.error`。

| W1 原入口 | 真窗接收结果 |
|---|---|
| 011 Calculator `src/front/app.at`，`--project` | **已接收**。五次 click 回放：`SetMode`→programmer、`PDigit` 2/5/5、`PBase`→HEX；终态 `pbase=HEX`、`pnum_lo=255`、`perr=""`。帧标签读回 `DEC  255`、`HEX  FF`、`BIN  11111111`、`OCT  377`。`--source` 组件入口另差四项组件面能力，未接收（债务 D-1153-01） |
| 018 Book Reader `src/front/app.at`，`--project`（split 拓扑，应用自带后端） | **已接收（路由页 `/`）**。壳件标签 `Library`、`Settings`、`📖 AutoRead`；书架页标签 `3 books` 与三本书的标题/作者/进度，`book_count=3`、`cont_label="33%"`。另三条路由未通过（债务 D-1153-04） |
| 026 Database `src/front/app.at`，`--project` ＋ `--sqlite-db` | **已接收**。`SaveNewRow → CommitTx` 后独立连接读到 16 行（新行 id=16）；`SaveNewRow → RollbackTx` 后仍 15 行；桥事件 `SaveNewRow{ok, affected:1, in_tx:true}` → `CommitTx{ok}` / `RollbackTx{ok}`；帧标签含表体行与事务状态文案 |
| 007 Stats Board `src/front/app.at`，`--source` | 原入口已有能力，复验通过（60 条 label）。包面的 `style-call` 按裁定不处理 |

已验证的规则（永久用例在 `experimental/ace/crates/{core/tests,av/tests}/cases/plan1153_*.rs` 与 AutoUI `ace_source_prep`）：

- **嵌套条件值**沿值表达式规则解析，保留分支惰性；legacy 中缀数值转换 `x as T` 在包面解析，非数值目标词仍是语法错。
- **legacy widget 的 int↔float 提升面**覆盖局部初始化、二元操作数、赋值右值，以及**调用实参**（`pct(.cont_progress)`）；提升面之外的调用点（普通 `node`、模块函数）保持严格同型。
- **动态接收者**的 `.str()` 与 `.to_string()` 是同一个显示物化节点；带实参或类型词仍拒。
- 包内 helper 的合法调用在其声明的包可见性内绑定；外包同名私有访问仍具名拒绝。
- 宿主 prep 把以下写法表达为受检形：`is_digit`/`to_float`/语句位 `pop`/读后 pop/推入 `to_string()` 结果；被 handler 写入的无类型 `= []` 字段定型为 model 列表；列表局部移入字段后其余读改指字段。
- SQLite 宿主桥在每次派发前取状态快照；包面会话的 `last_states` 装载时为空，快照回退读引擎当前真值。

### AGE 文本叶：属性括号＋字面量花括号体（PLAN-1162，2026-11-29）

画廊首页的两处文案写成「标签带属性括号、花括号体内只有一个字符串字面量」：

```
text (style: "text-base md:text-lg text-muted-foreground max-w-2xl mx-auto") {
    "A collection of beautifully designed, fully responsive components."
}
```

这个形状在此前两个 AGE 面上都没有臂（`--source` 报 `source.age.structure: expected \`spacer\` at the declared \`bare-tag\` slot`，包面路由退化成 `expected \`fn\`, found \`widget\``），是 `UI-W1-AV` 里 index 一行缺收据的唯一原因（D-985-W1-06）。

- **文法**：新增 `age-text-attrs-literal-body`（`profiles: [age-component, age-package]`），在 `age-view-item` 里排在 `age-text-item` 之前（与 `age-text-literal-body` 同一条理由：`age-text-item` 要求花括号体为空）。头名走 `age-text-head`，所以**只有 `text`** 这个文本标签收这一形；花括号体必须是**恰一个**字符串字面量。
- **语义**：与既有的 `text "<label>" (属性)` **同义**——标签是文本叶，括号内的属性行是该叶的条目。永久用例 `plan1162_text_attrs_literal_body` 的等价断言直接比较两条臂的发射文本（逐字节相等），而不只是「都能编译」。
- **负例**：`text (style: "abc") { "hello" style: "xyz" }`（字面量与属性行混写）不在本臂，仍以既有的项首诊断具名拒绝（组件面 `source.age.structure` / 包面 `source.syntax`）。
- **身份**：两个 AGE 文法 ID 重钉——age-component `20f7af84…` → `0ba5be47…`、age-package `77cf35fc…` → `29f47f82…`；`plan981_grammar_scope` 逐行冻结证明 12 个非 AGE profile 逐字节不变。
- **收据**：index `--source`（W1 登记入口）退出 0、`errors=[]`、20 帧，两段原本被拒的文案在 `sessions[].labels/texts` 读回（PLAN-1162 V-04）。
- **边界（另债）**：包面路由 `--project …/front/app.at` 越过 index 后停在 `official::filetree: unknown module components.tree_util`——用 master 二进制把 index 改写成既有拼写同样复现，与本臂无关，登记 D-1162-01。

### AutoUI PLAN-131 的 W1 补收据（39 行，2026-11-27）

[AutoUI PLAN-131](../../../../auto-ui/docs/plans/archived/131-w1-av-missing-row-receipts.md) 按 [1071 冻结分母](../../plans/archive/1071-autoui-w1-av.md) 为 39 行无收据的行补页级/例级收据。35 个 Widgets 页此前只有装载级结果：AV 宿主把多数控件族按静态子节点画出来、没有可派发站点。AutoUI PLAN-131 因此补了宿主能力（规范见 AutoUI `docs/specs/runtime/ace-package-widgets.md`「Gallery control projections and script activation」）：开关族、浮层族、选择族、输入族、`tabs` 与静态展示族的控件投影；任意标签上的 authored `onclick` 收进事件按钮表；带 authored 按钮的预览页走控件视图；脚本步 `tick:control:实例:序号` 与 `tick:typecontrol:实例:序号:文本` 走与键盘/指针相同的派发路径，回放不注入操作系统输入。入口为 `ace_node_desktop_window --source auto-os/widgets-gallery/src/front/pages/<页>.at --instances 1 --min-frames 2`，带 `P105_MEM_BACKEND=1`，读回取证据 `sessions[0].widget_state`。

| W1 原入口 | 实窗接收结果 |
|---|---|
| U02：form、select、combobox、radiogroup、checkbox、switch、datepicker、dialog、alertdialog、popover、sheet、drawer、hovercard、tooltip、dropdownmenu、contextmenu、tabs | checkbox 勾选翻转（`checks`），禁用项具名拒绝；switch/toggle 按下态；radiogroup 互斥选中（`radios`）；select 选项推进（`selected`）；combobox 触发器打开并经 `command-item` 派发 `PickVue`、模型 `selected="Vue"`；dialog/alertdialog/popover/sheet/drawer/tooltip/dropdownmenu/contextmenu/datepicker/hovercard 打开与关闭（`overlays`/`disclosure`，alertdialog 经模型 `show` 绑定）；dropdownmenu 经菜单项关闭；tabs 切换面板（`pages`）；form 与 input、textarea 键入回读（`inputs`） |
| U03：calendar、sidebar、toast、sonner | calendar 静态月网格（展示级）；sidebar 折叠触发器切换分组（`bindings`），菜单按钮派发 `AddProject`/`MessageMore`；toast、sonner 的提示卡与彩色字均画出（展示级） |
| U01：button、label、input | 页面与控件画出（展示级）；input 键入回读 |
| 未进冻结表的页：aspectratio、textarea、toggle、togglegroup | aspectratio 比例图框画出；textarea 键入回读；toggle 按下态；togglegroup 单/多选按下（`expanded`） |
| U02：menubar | **未收**：装载退出 4，`source.age.leaf-expr: FStr interpolation admits Str/int parts, found bool` |
| 画廊 index | **未收**：装载退出 4，`official::area_chart:89:22: no local named self`；回退落在 auto-lang `8fd9a357e..ad02fc2f8`（PLAN-120 批次），待 AutoLang owner 复核 |
| U01：003-converter | **未收**：装载退出 4，组件切片不收 `double` model 字段 |
| U01：011-calculator | **未收**：装载退出 4，`button f"OCT  ${.poct}" {` 裸标签位被拒 |

具名边界：alertdialog 的 `Cancel`/`Continue` 与 toast/sonner 的触发按钮，处理器体调用外部 `toast()`，AV 车道不编译这些处理器；sidebar 的 `open: .projOpen` 触发器没有 authored 处理器，只更新宿主侧绑定（组件车道没有模型字段回写）；combobox 序号 2 一次连带派发其余四项，待查。`UI-W1-AV` 仍不能签发：menubar、index、003、011 四行未收，003/011 与 11 例不可复现的示例已按用户裁定走 AutoLang 实现刀。

`017-chat` 通过 `ace_node_desktop_window --project src/front/app.at --back-origin http://127.0.0.1:8080 --stream-route "Typing=St_Typing,NewMessage=St_RefreshMessages"` 接入受检 AGE 包面。原入口、实窗回放、正反回归及两仓交付身份见 [AutoUI PLAN-110](../../../../auto-ui/docs/plans/archived/110-autoui-chat-av-vue.md) §9。

| W1 原入口 | 实窗接收结果 |
|---|---|
| 017 Chat `src/front/app.at` | 对接真实 Rust HTTP 后端，验证发送（键入、快捷 chip、Emoji）、空草稿及纯空白守卫（T4；纯空白由受检会话用例 `plan110_empty_draft_guard_blocks_the_child_channel_call` 覆盖，真窗脚本的 argv 会 trim 文本）、发送后清空输入（T5）、联系人切换（T10）、Bot 回复（T12）、在途与正常关闭（无晚到写回）、断连具名报错与重启恢复。携带显式路由时连接 `/api/stream`（T7），`Typing` 以记录载荷派发并显示输入提示（T9），`NewMessage` 通过推送触发 `St_RefreshMessages` 呈现远端新消息（T6）。 |

**具名差异与运行交接边界**：
- **显式流路由要求与安全默认**：宿主只派发通过 `--stream-route 变体=根消息` 显式配置的流事件；未配置路由的变体跳过并计入 `streams[].skipped`（可据此核对配置），不引发默认回声写列表陷阱。运行 017 AV 窗口须传入 `--stream-route "Typing=St_Typing,NewMessage=St_RefreshMessages"`。
- **D1（T6 刷新呈现）**：017 的 `messages` 为动态列表，`Http.get_json` 返回动态 JSON 对象，若向其直接追加 `NewMessage(Message)` 的 typed 记录会导致后续视图/过渡触发 `DynTypeMismatch`，因此 AV 端通过 `--stream-route NewMessage=St_RefreshMessages` 以推送触发 HTTP 刷新呈现新消息（外部可见结果与 T6 一致，机制不同于 A2Vue 的单条追加）。
- **D4（失败原地列表变更不回滚）**：受检包面发生运行时错误时，失败的原地列表变更不会自动回滚。本计划未处理该性质；是否属车道既有行为尚未独立归因，按 T-04 复审裁定作为具名车道项交接。
- **R-09（流事件出队节奏）**：宿主流队列按窗口帧步进逐帧出队。空闲窗口帧率较低时，高并发连发的派发会随之变慢（事件保留在队列、不丢失；给足时间后全部按序派发），T-04 复审已记录该观察。

### W1 分母逐行台账（35 示例＋70 Widgets 页；985 r41 沉淀，2026-11-29）

本节是 `UI-W1-AV` 的**单一消费入口**：985 T-08[B] W1 切片按此账逐行核收据，不再回读 AutoUI 104–126 的归档计划正文。分母与身份：

- **示例 35 例**＝1071 §9 T-01 冻结表实列（1071 文字写「36 目录」，其表与 980 的 35 例 census 一致，按 35 计）。
- **Widgets 页 70 页**＝`auto-os/widgets-gallery/src/front/pages/` 的磁盘页数；1071 的表只列了 63 页，`aspectratio`/`textarea`/`toggle`/`togglegroup` 4 页此前无 owner，本台账一并登记（分母按磁盘 70 页固定）。
- **025-sys-monitor 具名移出**（2026-11-27 用户裁定）：112 明写 `ace_node_desktop` 不再是 025 的 AV 入口，走 VM 桌面路线；对真实源 `--package`/`--source` 均退出 4。本页不计入「已收」。
- 每行的「收据」只记**收据落点**（归档计划 §9 或本规范节＋交付提交）；实跑细节在各自计划里，985 §5「W1 AV 收据对账」按行对账。

**AC W2 的对应入口（2026-12-01）**：`UI-W2-AC` 由 [1097 §0 r60](../../plans/archive/1097-ace-ac-autoui-w2-and-age-host.md) 签发，985 在 `m2-certification` 计划 §0 r43 接收。**本台账的 W1 行不动**；AC W2 的分母与边界以 [`native-instance-state.md` §8](../auto-ac/native-instance-state.md) 为准：**104 = 82 通 ＋ 2 合同排除（treeview/filetree）＋ 20 转出**（五类能力面，交付时按原 W1 行在 AC 入口复验后回补）。W1 走 AV 入口已收，不等于 AC 入口已收——这是两套分母，不得互相抵扣。W2 转出项和原入口真窗复验按 [985 r44](../../plans/985-ace-m2-certification.md) 逐行接收，W3 使用 [1074](../../plans/1074-autoui-w3-a2r.md) 自己的 A2R 证据。

**示例（35 例）**

| 示例 | owner 计划 | 登记入口 | 收据 / 状态 |
|---|---|---|---|
| 001-helloworld、002-counter | 980 #14 fold（lang `95b0ccb49`/ui `91d549ea`），1071 复核 | 组件面＋真窗 | 已收（1071 §14 U01 子面） |
| 003-converter | AutoUI 131 | `--source` | 已收（f64 状态面、`math.round(f64)` 合同、入口 lambda 派发；真窗双向编辑七组脚本，非法输入具名拒且零效果） |
| 004–010（7 例） | AutoUI 104（ui `5a862d46`/lang `2fb094483`） | 真窗 | 已收；005 键入/010 展开与 006/008/009 的 `print` 交互格按 2026-11-19 用户裁定归 A2Vue，AV 行记「不适用」 |
| 011-calculator | 1153（auto-lang `89550449c` / auto-ui `d4c7a7af`） | `--project` | 已收（`SetMode`→programmer、`PDigit` 2/5/5、`PBase`→HEX，帧标签 `DEC  255`/`HEX  FF`）；`--source` 另差四项，用户裁定按包面结案（D-1153-01） |
| 012-clock | 105（`0b754af59`/`fe2dd4f1`）＋1155（包面存储）＋1158（`96e82404`）/1159 | `--source`＋`P105_MEM_BACKEND=1` | 已收（组件入口退出 0、`errors=[]`、40–43 帧，两次 `ADnH` `a_h 7→6→5`；包面 `storage.get/set` 写→宿主→读回闭环） |
| 013-todo | 105＋131（toggle 面） | `--source`＋包面 | 已收（组件面两次 `ToggleAll` 4→0；包面取 1112 的 ASE 入口 `ase_native_todo` 1/1） |
| 014-weather | AutoUI 106（`292575164`/`f9542a9d`） | 真窗 | 已收 |
| 015-notes | 1146（auto-lang `339de86a1`/auto-ui `10045cc1`） | `--project`＋真实 Rust 后端 | 已收（`frames_rendered=1`、`errors=[]`，六类 handler 链回放并核后端落库） |
| 016-calendar | 105 | 真窗 | 已收 |
| 017-chat | AutoUI 110（`0546fe137`/`37f44b380`） | `--project`＋`--back-origin`＋`--stream-route` | 已收；具名项 T13（原源既有缺口）与 D1/D4/R-09 车道项见本节「017 Chat」 |
| 018-book-reader | 105＋1153 | `--project` | 已收（路由页 `/` 读回 `3 books`＋三本书标题/作者/进度）；另三条路由具名边界 D-1153-04 |
| 019-video-app | AutoUI 115（`bb690f003`/`78f1e62e`） | 真窗 | 已收 |
| 020-music-player | AutoUI 116（`081794df7`/`0d4f4c24`）＋1154（`38a40b7a`）/1159 | 真窗＋libmpv | 已收（seek 0.5→161.61089 后 `OnTime` 连续递增、FLAC `OnDuration` 即到、暂停冻结、关闭清空） |
| 021-blog-viewer | AutoUI 121（`5c0ac8a89`/`9be7364f8`） | 真窗 | 已收 |
| 022-kanban | 105＋124（routes/outlet） | 真窗 | 已收（装载级＋路由挂载） |
| 023-realworld | AutoUI 111（`673881e9d`/`a1d65278`） | 真窗 | 已收 |
| 024-charts | AutoUI 107（`dd5f3eff5`/`fb343c48`） | 真窗 | 已收 |
| ~~025-sys-monitor~~ | AutoUI 112（`5d4f7dfe6`/`72b78803`） | — | **具名移出** AV 分母（2026-11-27 用户裁定） |
| 026-database | AutoUI 113＋1153 | `--project`＋`--sqlite-db` | 已收（`SaveNewRow→CommitTx` 后 16 行、`→RollbackTx` 后 15 行，独立连接核对） |
| 027-file-manager | AutoUI 114（`0046408c5`/`3dbdc756`）＋1159 | `--project` | 已收（9 个 `BootTick`、`booting=false`、`item_count_str "2 个项目"`、159 帧，关闭后清空；写操作/根外拒绝按 114 原收据） |
| 028-launcher | AutoUI 122（`19d96ce9f`/`289679ba4`） | `--source` | 已收（查询/方向键/确认、两态遮罩、Thumb 读回 Notes 启动请求且 Launcher 隐藏） |
| 029-photo-gallery | AutoUI 117（`d13488b7e`/`ca7197b1`）＋1156＋1159 | 真窗＋`AUTO_PHOTO_ROOT` | 已收（`total 4`、`4 项内容`、关闭 `closed=true` late/stale 0）；组件入口 store 绑定具名边界 D-1154-01 |
| 030-video-player | AutoUI 116＋1155 V-06 | `--project`＋真实媒体 | 已收（装载 `errors=[]`、`OnDuration 49.429`、seek 24.7145 逐位、暂停冻结、关闭清空；`dialog_open` 合同恢复，选档按取消契约） |
| 031-image-viewer | AutoUI 117 | 真窗 | 已收 |
| 031-paint | AutoUI 118（`15e3f08c9`/`674871374`）＋1154（`9616da91c` 线） | 真窗 | 已收（V-04 全链、工作队列防御界随槽位缩放） |
| 032-handler-async-probe | AutoUI 108（`541623c42`/`011a1b11`） | 真窗 | 已收；流式 SSE/结构化返回按接口核对 |
| 038-minesweeper | AutoUI 119（`6219ce5ea`/`44ba33956`） | 真窗 | 已收 |
| 041-auto-edit | AutoUI 120 | 真窗 | 已收 |

**Widgets 页（70 页）**

| 页 | owner 计划 | 登记入口 | 收据 / 状态 |
|---|---|---|---|
| absolute、alignment、center、col、flex、grid、grid-span、position、responsive、row、sizing、spacing、kitchen-sink | AutoUI 123 | `--source` | 已收（13 布局页；123 §9 逐页） |
| accordion、collapsible、scroll、scrollarea、pagination、progress、slider | AutoUI 125 | `--source` | 已收（7 页；125 §9 逐页） |
| area-chart、bar-chart、line-chart、donut-chart | AutoUI 107＋1151（`ab02e2f97` 的 verify 放行）/1159 | `--source` | 已收（donut 的 `math.*` 越界由 1151 修；四页 6–7 帧，r41 复放 area-chart 29 帧 `errors=[]`） |
| flow-diagram | AutoUI 107＋1159（auto-os `6881fb4`） | `--source` | 已收（补边/节点的 `line/head/tail`、`shape`、`label` 列后 42 帧；r41 复放 22 帧 `errors=[]`）；同页第二个有状态实例为具名边界 D-1159-02，页面按单实例口径 |
| datatable、table | AutoUI 113 | `--source` | 已收 |
| filetree、treeview | AutoUI 114 | `--source` | 已收 |
| carousel | AutoUI 117 | `--source` | 已收 |
| code-editor | AutoUI 120 | `--source` | 已收 |
| navigationmenu | AutoUI 121 | `--source` | 已收 |
| command | AutoUI 122 | `--source` | 已收 |
| button、label、input | AutoUI 131 | `--source` | 已收（控件投影＋派发；input 键入回读；r41 复放 button 28 帧 `errors=[]`） |
| form、select、combobox、radiogroup、checkbox、switch、datepicker、dialog、alertdialog、popover、sheet、drawer、hovercard、tooltip、dropdownmenu、contextmenu、tabs、card、avatar、badge、breadcrumb、alert、separator、skeleton | AutoUI 131 | `--source` | 已收（131 §9 逐页「操作＋读回」：勾选/按下/互斥/选项推进/浮层开关/菜单项/tabs 切换/键入；r41 复放 form 29 帧、alertdialog 30 帧 `errors=[]`） |
| menubar | AutoUI 131 | `--source` | 已收（另补 FStr 插值收 `bool`） |
| calendar、sidebar | AutoUI 131 | `--source` | 已收（calendar 静态月网格；sidebar 折叠触发器切换分组、菜单按钮派发 `AddProject`/`MessageMore`） |
| toast、sonner | AutoUI 131（展示）＋1155（处理器面） | `--source` | 已收（1155 V-01 toast 13 处理器全派发、2 s 到期、在栈快照；V-02 同文连发不去重；r41 复放 26/27 帧 `errors=[]`） |
| aspectratio、textarea、toggle、togglegroup | AutoUI 131 | `--source` | 已收（四页不在 1071 的 63 行表内，本台账补登记：比例图框、键入回读、按下态、单/多选） |
| **index（画廊首页）** | PLAN-1162（`28a636eb5`） | `--source` | **已收**：新增 `age-text-attrs-literal-body` 后退出 0、`errors=[]`、20/21 帧；两段原本被拒的文案在 `sessions[0].labels`/`texts` 读回（见本节「AGE 文本叶」）。包面路由 `--project` 另停在既有的 `components.tree_util` 模块解析缺口（D-1162-01），不属本行门槛 |

**账面对账（r42，签发）**：示例 35/35 已收（025 具名移出，不计）；页 **70/70** 已收（index 由 PLAN-1162 补齐）。`UI-W1-AV` 已按此账签发（985 §0 r42/§9）。具名边界不充收据、按各自债务在册：D-1153-01（011 组件入口）、D-1153-04（018 三条路由）、D-1154-01（029 `--source` store 绑定）、D-1159-02（flow-diagram 第二实例）、D-1162-01（包面路由模块解析）。

## 15. Vue 与生产 TS/JS 接管（PLAN-1072，2026-11-19）

- **交付来源**：[PLAN-1072](../../plans/archive/1072-autoui-vue-web.md)（归档件；冻结门 `cargo t ace-source` 923/923 PASS、`cargo t ace-av` 1426/1428 仅预存 `host_console`×2、UI 受影响 10 套件全部零失败、`plan1072_component_style` 19/19 通过）。
- **语言侧（`ace-core` & `auto-source.at`）**：
  - **组件面 `style` 惰性替换路径**（依 981 r18 会签 (c)3）：`style-head`/`style-item` 对 `[age-component]` 开放字面量声明（参数化/`pub` 仍由 `style-params` profile 门控留在包面），并补全 `age-event-key` `type-kw` 键臂（承接 `type: "password"`）；投影期 `apply_component_face_styles` 收集模块内 `style` 字面量表，并经共享 `replace_style_in_entry_expr`（`frontdoor.rs`）递归替换 view 内 `ComponentEntryValue::Expr` 与 `ComponentEntryValue::If`（`then_value` / `else_value` 两臂），统一对导入样式名、未声明 `style` 键标识符与带参调用形（`ExprKind::Call`）执行 `source.age.style-call` fail-closed 拒绝（不生成 `Item::Const`/`Fn`，不触发 resolve/全局表三条件）。
  - **条件样式与 `view-for` / 仅视图数据字段（010 边界）**：`age-view-for`（双名形 `for i, f in .expr`，两 AGE 面）投影为 `ComponentViewItem::For`（循环体文本叶不平铺进 `texts`）；`age-view-data-lit` 仅限无类型列表字面量投影为 `ComponentViewDataField`（沿 PLAN-1071 §14 仅视图数据边界，不进 `fields`/state/scenario）；**handler 重写 view-data 字段=惰性收据**（PLAN-106 授权改判，2026-11-22：`.hourly = [\n { … },\n …]` 多行列表经专用语句面解析，bind 可过、不落 state cell、hook_stmts_lower 跳过发射——展示读 view_data 初值；内联列表仍走 pratt，类型化 List 字段（114 expanded）保持真实列表表达式、空 `[]` reset 合法）；`age-entry-value` 新增 `if` 条件样式值（两臂均经 `replace_style_in_entry_expr` 受检，else-if 链臂同检）；native/desktop 与包面 SFC 渲染腿分别以 `view-for-unsupported` 与 `sfc-view-for` 具名拒。
  - **`expose` 成员语法对齐**：`age-expose-member` / `age-expose-item` / `age-expose-name-tail`（`profiles: [age-component, age-package]`）并容 `.name`（如 `expose { .Inc, .count }`、多行无逗号 `.Inc\n.count`）与裸名（`expose { alpha, beta }`）；`AgeComponent` `grammar-id` 更新至 `fad57c5f81b4ee3ca191a472b952778f4666692e3760ed186e3f137c6ba164a1`、`AgePackage` 更新至 `06809c843671b91fe57ad77ddb6126a5bd094efc263cf0fc4beda4cdfb87111c`，13 个邻居 profile 逐字节保持不变（`plan981_grammar_scope` 4/4）。
- **UI 侧生成、运行时与冷生成修复（`auto-ui-runtime` & `auto-ui-tools`）**：
  - **`marshal_str_boundary` 统一 str 边界（收口 980 §10-1 `owned-wrap`）**：宿主（Vue `ref` / SFC 形参）以普通 JS 字符串承载；rt 文本值（`Uint8Array` / `A2xOwnedStr`）仅存于求值内部。宿主映射层对 `a2x_str_*` 行读取经 `wrap_host_reads` 包裹 `a2x_str_lit(...)`（跟踪单/双引号与反斜杠转义，绝不误改字符串字面量内容），写入经 `a2x_str_utf8(...)` 解码并释放 owned 副本，清理 `owned-swap` 快照与旧值释放块；状态函数道/检查函数道/λ 道三道统一经本层（`p980_web_param_browser_mount` 亦迁至官方 `script_runtime_body`）。
  - **配方注册显式化与 `__bind_*` 隔离**：`generate_sfc_with_lane` / `generate_sfc_with_lane_product` 在生成前显式调用 `prepare_file_style_recipes` / `replay_file_style_recipes`，使独立入口也能将 `style: NAME` 展开为字面 class 串；`__bind_*` 方言合成键排除出 lane handler 规格表以免误扰整组件 lane 派生。
  - **冷生成 `a2x_rt.mjs` 落盘与错误保旧恢复**：`VueProject::from_workspace_reads`（`components/*.at` 路径）继承 `ace_vue_rt` 且 `VueProject::generate` 补调 `self.write_ace_vue_rt()?;`，确保冷目录 `--gen-only` / `gen_vue_project` 完整写出 `src/a2x_rt.mjs` 及脚手架（`@vue/compiler-sfc` + `esbuild` 编译通过）。`incremental_compile_changed` 与 `gen_vue_project` 在语法错误（non-strict watch 返回 `Ok(0)` 告警 / strict 返回 `Err("Failed to compile")`）或 lane 拒（`Err("ace.vue-lane-unsupported")`）下均逐字节保留既有 `App.vue` 与 `a2x_rt.mjs`，修复源码后可恢复编译。
  - **005/010 整例翻转与双产品浏览器实证**：`005-login`（6/6 handlers, `absent=[]`, `test_005_login.mjs` 7 判据）与 `010-contact-form`（3/3 handlers, `absent=[]`, `v-for` over `faqs` + `field_col` 展开）在产品 lane SFC + 官方 `a2x_rt.mjs` 下全绿；`test_p1072_lifecycle_watch_expose.mjs` 实证 `setup` 严禁重入仅执行 1 次 + `ext_imports`、`watch` 触发与 `unmount()` 停听、`defineExpose` `.Inc()` 调用与 `style` 展开。
- **残余四项记账收口**：①`n_assigns`（`ace_ts_provider.rs:315-320, 392-397`、`ace_vue_script.rs:490-496`）取语言侧 `flat_handler_assigns(&stmts)` 跨分支深平铺计数，唯一消费者 `needs_fn` 在含分支赋值时保守为真、零语义漂移；②`AC-LIF-07`（生命周期全项）随 `plan1072_vue_web` + `.mjs` 浏览器实证闭合；③§10-1 `owned-wrap` 由 `marshal_str_boundary` 收口；④`#6p` 分支内调用形（`ace_ts_provider.rs:1619` 具名缺席 `.__evt_onclick_1`）与 `ace_package_sfc` 多分支控制流重放边界（`sfc-handler-stmt`、`sfc-view-for`）登账入 `KNOWN-DEBT-AND-RISKS.md`。
- **实现与验证边界（不超宣称，与 PLAN-982 / 后继计划分工）**：
  1. **开关与路径边界**：仅在 `auto-ui-tools --features ace-vue` + `AUTO_UI_ACE_VUE=1` 下对 `app.at`（`vue.rs:4173, 7684`）与 `components/*.at`（`vue.rs:4495`）启用 ACE lane 替换；默认构建、`front_dir` 兄弟文件（`vue.rs:7398`）、`pages/`（`vue.rs:4350`）、`widgets/`（`vue.rs:7757`）与 `stores/` 仍走旧 `VueGenerator` / `ts_adapter::TypeScriptTrans`。
  2. **双轨拼接边界**：`generate_widget_with_lane`（`ace_vue_script.rs:796-884`）基于 `VueGenerator::new().generate_sfc(&widget)` 仅拼接替换受检 `on` / `__evt_*` 体；`computed`、`watch`、`setup`、`ext_imports`、`.Init`/`.Destroy` 与 `absent` 处理器仍由 `VueGenerator` 发射（如含 `setup`+`use{}` 的 `Widget B` 维持双轨 fail-closed，`absent=[".Bump"]`）。
  3. **夹具与联合门边界**：1072 产品验证以 Rust `gen_vue_project` / `incremental_compile_changed`、`@vue/compiler-sfc` + `esbuild` 与 Playwright Node `http`（`test_010_form.mjs` stub `@/components/ui/*`、`test_p1072_lifecycle_watch_expose.mjs` stub `BOOT_EXT_STUB`；`plan980_010_form_short.rs` 浏览器腿仍挂旧 `App.vue`，而 `p1072_010_product_browser_mount` 挂 lane `App.sfc` 测三字段 `v-model` + `Submit`）为边界；公开 CLI `auto gen` / `auto build` / `auto run` 派发与完整 `pnpm` / Vite 打包运行由 **PLAN-982** 联合门与后续 `V-TS-CONSUMER-UI` 收尾任务承接（均登账入 `KNOWN-DEBT-AND-RISKS.md`）。

### PLAN-117 的 U05 接收（A2Vue / Chrome）

使用同一组 AutoUI `fdde1591`、AutoLang `249e836b2` 的受检接口。原项目在隔离目录用 `auto build --render vue` 冷构建，经真实 Chrome 核验。实际运行版本及输入身份见上节和 AutoUI PLAN-117 §9。

| 原入口 | 生产生成与浏览器接收结果 |
|---|---|
| 029 Photo Gallery | 原图库目录浏览、嵌套 Unicode、保留字符、503 恢复、嵌入视口。移走并放回同一原图时，资源请求依次为 200、404、200，最终恢复显示 64×48。 |
| 031 Image Viewer | 原查看器加载 320×240，实际接受 1.25 倍缩放和 −40 px 平移并裁切视口。坏图 422 后可换图恢复，覆盖 JPEG、PNG、WebP、Alpha 和 EXIF。切换资源和关闭会话后，旧私有租约返回 404。 |
| AutoOS Widgets Gallery `/carousel` | 原路由产物保留按钮、拖动、间距、按轴键盘操作、首尾循环和宽窄视口。离开再进入恢复原始位置。附带的浏览器 404 来自 `/favicon.ico`。 |

### PLAN-122 的 U06 接收（A2Vue / Edge）

原 028 Launcher 在 `AUTO_UI_ACE_VUE=1` 下经 `auto build --render vue --gen-only` 生成受检 SFC，离线安装依赖并完成生产构建。原输入、工具和浏览器版本、冻结组合回归及运行证据见 AutoUI PLAN-122 §9。

| 原入口 | 生产生成与浏览器验证 |
|---|---|
| 028 Launcher | Edge 核对筛选、导航和回退，Tab 双向切换保留查询和焦点。两态遮罩同色并覆盖 1280×800 视口，面板使用同一主题色。独立宿主的拒绝保留编辑能力，Thumb 提交 Notes 后，关闭和重新加载均读回最近项。 |

原 096 Settings 通过同一生成和生产构建链，浏览器复核 local 模式的命令顺序、关键词匹配和缺省项，与 VM 输入一致。

### PLAN-116 的 U05 接收（A2Vue / Chrome）

两份原项目分别生成并经 Vite 构建，真实 Chrome 通过 Rust 原生媒体代理播放测试资源。每个浏览器用例含启动与退出均在 10 秒内。实际输入与错误、关闭结果见 [AutoUI PLAN-116](../../../../auto-ui/docs/plans/archived/116-autoui-media-players-av-vue.md)。

| 原入口 | 浏览器接收结果 |
|---|---|
| 020 Music Player | 11 项检查通过，覆盖曲库、播放、暂停恢复、进度定位、音量和静音、换曲、循环模式、曲末续播及页面异常检测。 |
| 030 Video Player | 10 项检查通过，覆盖视频分组、真实解码、暂停、进度定位、倍速与音量控制、坏媒体恢复及本地文件选择器的 Blob URL。 |

### PLAN-121 的 U06 接收（A2Vue / Chromium）

两个原入口都通过 `auto build --render vue --strict --gen-only` 和 Vite 生产构建。原输入、依赖版本和双端验收见 [AutoUI PLAN-121](../../../../auto-ui/docs/plans/archived/121-autoui-blog-viewer-av-vue.md)。

| 原入口 | 浏览器接收结果 |
|---|---|
| 021 Blog Viewer | 原 VM 后端与受检路由外壳配合运行。原八项验证覆盖筛选、详情、双向点赞、发布校验与成功发布、确认删除和跨路由主题。同时验证离页取消请求、返回原卡片焦点、GET 断线恢复及已发出写请求后的重试保护。 |
| AutoOS Widgets Gallery `/navigationmenu` | 原路由使用已注册的 Vue NavigationMenu 控件，保留 `#overview` 与 `#buttons`。键盘能打开和激活链接，Escape 和链接激活恢复触发器焦点。离页卸载控件，重新进入从关闭态开始。 |

双应用对照验证了应用级 Store 跨路由保留、页面本地状态随路由新建、并行应用隔离及卸载后旧事件拒绝。同一路由上的请求错误显示和清除保留当前页面实例及本地状态。

### PLAN-110 的 U04 接收（A2Vue / Chrome）

`017-chat` 经逐单元组件面预处理、去重 Store 组装与 `generate_sfcs_with_lane_product_stores` 生成四件组件 SFC 与 `useChatStore.ts`，完成 Vite 冷构建并在真实 Chrome 对接真实 Rust 后端验证。原输入、驱动、永久回归及浏览器收据见 [AutoUI PLAN-110](../../../../auto-ui/docs/plans/archived/110-autoui-chat-av-vue.md) §9。

| 原入口 | 生产生成与浏览器接收结果 |
|---|---|
| 017 Chat | 18/18 浏览器检查通过，覆盖基础 13 项（种子联系人与消息、键入/快捷 chip 发送、空草稿守卫、发送后清框、Emoji 追加、联系人切换、Bot 回复与后端持久化）及 5 项双标签真实 `/api/stream` SSE 检查（T7 双标签建连、T6 跨标签 `NewMessage` 实时追加、T9 跨标签 `Typing` 提示、连续发送状态保持及零脚本错误）。T2 的双向气泡方向由同目录 `check-t2-t13.mjs` 定点探针（6 右 / 4 左）与 AV 侧渲染共同覆盖，不在这 13 项内。 |

**原源既有缺口（Q6）**：原验收 `acceptance.atd` T13 要求搜索框动态过滤联系人列表，但原冻结源码 `chat_sidebar.at` 仅触发 `on_search(.local_query)` 而未在列表渲染中按 `search_query` 过滤 `for c in .contacts`；本计划保持原示例零改动，T13 记为原源既有缺口。

## 16. U03 本地应用语义批（PLAN-105，2026-11-21 已交付）

> 来源：[PLAN-105](../../plans/archive/105-autoui-u03-local-interactive-apps-av-vue.md)
> （T-07 终审 pass，冻结 auto-lang `8809bccc9`）。本节只写**已验行为与接口**。

### 16.1 AGE 组件面 store 语义（S1）

`store <Name> { model/msg/on/… }` 在组件投影出口内联为共享状态：字段→`st_<f>`/
消息→`St_<m>` 前缀、`.store.<f>` 读改写为前缀字段、`store.<Msg>(args)` 展开为
store handler 体（形参替换、深度上限、未知方法具名拒）。跨单元
`use <unit>: <StoreType>` 由 auto-ui `ace_source_prep` 抽块内联（组件面可解析
才前置，不可解析保持具名 `.store` 边界）。内存后端（`use back.api`）按
`P105_MEM_BACKEND=1` 内联为 remove/insert shim；shim 实参里的
`.todos[<idx>].field` 读**先于 remove 捕获**（改写为对已移除记录的读取——
下标左移/末位越界的实证修复）。

### 16.2 文本元素/字段的非破坏读（LIST_FIELD_VIEW）

新指令 `LIST_FIELD_VIEW`（opcode `0x37`，`av.collections/1`）：owned-Str 元素
字段（`path` 可空=元素本体）的**非破坏借读**（`StrViewSrc::Share`，列表不动、
无 epoch bump；越界 trap `av.trap.list-index`）。verify 契约：dst 必须反引
`StrView`、终字段必须 owned `Str`。配套语义：
- record **字段位**与列表**元素位**的 plain `str` 映射落 **owned Str**（borrowed
  视图不可作字段/元素——`mir.field-borrow`/`mir.type.list-elem`）；表达式位
  str 的视图语义不变。
- record ctor 的 StrView 文本实参经 `StrToOwned` 收敛；**循环体内 ctor 反复
  消费 owned-Str 局部是拷贝语义**（语言无隐式 move），回边重读不触发
  `mir.use-after-move`。
- 文本 concat（`TextConcat`）操作数与 `xs.get(i)`/`xs[i]` 的整文本元素读走
  LIST_FIELD_VIEW；owned 位再 `StrToOwned`。
- Call 实参按被调签名位 Str/StrView 双向调和（`View`/`StrToOwned`）。
- 能力位：AGE 组件面 `ac.age.elem-view.v1` 放行整元素视图；place 机制
  （LIST_PLACE/PLACE_GET）继续承载非文本 owned 元素的视图读。

### 16.3 验证预算按面分档

`MAX_VERIFY_ANALYSIS_BYTES=16MB` 基线不变；携带 `ac.age.elem-view.v1` 的
AGE 组件面走 `MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT=64MB` 档
（`MirModule::verify_analysis_budget()`；ownership 与 env-alias 检查点接入）。
背景：真实组件 handler（012 Tick 形）的 root 矩阵随视图/占位槽数二次增长。
二次 blowup 门在两档均有效。

### 16.4 文法面（AGE 组件/包）

`generic-atom`（`List<T>.member` 原子）规则 + condition-atom/atom-expr 两处
alt 的 age-component profile 在案（W85 手工重建时曾丢失，回归修复）；handler
局部 `var` 拼写、连字符键/标签、单行逗号 entry 体、单变量 view-for 等在案
（回归组：av `plan105_list_handlers` 13 例 / core `plan105_component_entries`
26 例 / census 4/4，age-component 契约哈希 `ac48cc92…`）。

### 16.5 消费证据锚（六 app，2026-11-21 终审口径）

AV 桥六 app 装载+交互（012 ADnH×2 a_h 7→6→5、013 ToggleAll、016
PrevMonth，frames≥1 errors=0）；浏览器腿五 app 门 failures=0（012/013/
015/016/022）。逐例证据与复跑命令见归档 PLAN-105 收据（§9 W111/T-06）。

## 17. Checked chart widgets

An AGE package can infer a legacy widget's required bare list parameter from
a directly supplied caller model field with a known scalar or nominal record
element type. A widget in its own module outside the entry can specialize
multiple static call sites individually when each site is outside a view loop
and supplies those traceable types. Other call sites use the ordinary checked
package binder. Specialized sibling chart instances can accept different
nominal records, and a literal key outside a typed record is diagnosed at its
source span. A sparse anonymous row inferred for a legacy widget uses an empty
string for a missing optional text field and the legacy zero value for a
literal key absent from the entire sparse shape.

Widget state handlers check indexed updates, iteration and typed message
arguments before execution. Pointer messages use the declared f32 payload and
preserve fractional values in AV and A2TS. Assigning a record's text field to
an independently owned handler local copies the text, allowing both values to
be released separately.

A live view call materializes its checked widget model at most once and reuses
it for model reads within that call. Widget inputs and state dispatch remain
scoped to their instance, and replay uses the ordinary verification and
resource limits.

## 图表页的数据列完整性与单实例边界（PLAN-1159）

- **动态键缺键即陷阱。** 受检包面里异构记录列（对象字面量行，`Dyn`）的按键读取是
  `ObjectGet`；键不存在时运行期 trap `av.dyn.object-missing`（PLAN-964 / m2-dynamic）。图表类组件的
  可选列（`label`/`line`/`head`/`tail`/`shape` 等）因此必须由**作者数据显式给出**：文本列用
  空串（`label ""` 表示不画边标签，`line ""` 表示实线），枚举列用中性值
  （`head`/`tail` `"none"` 表示不画字形）。「缺字段 = Int 0」只属于 §17 末段的 legacy sparse
  行（同一字面形状内推断出来的匿名行），不覆盖异构记录列；组件不能靠它容忍缺键。
- **`json.has_key` 在组件视图里不可用。** 组件视图中把整条 loop 元素作为值传给
  `json.has_key(nd, …)` 会撞 `verify.view-escape: a whole owned element is not a value`；
  有状态组件的容错读法应在宿主/prep 面或数据面解决（本计划取数据完整性）。
- **单实例边界。** 受检桌面车道按组件名挂有状态实例；同一页的第二个有状态组件实例被
  `ace.desktop.widget-state-sites: repeated stateful component` 拒绝（无状态组件可重复）。
  Gallery 页的验收口径是**单实例**；多实例（每站点独立状态）是独立能力缺口（D-1159-02）。
- **实测锚（PLAN-1159 §6 V-02）。** flow-diagram 原页在补列前退出 5、`ObjectMissing`
  （span 7623–7631，首错为边列的按键读）；节点 `shape` 与边 `label/line/head/tail` 补齐、
  页面改单实例后退出 0、`errors=[]`、42 帧，视图含 5 个 rect、5 条 `path` 与标签
  `开始/就绪?/执行任务/重试/结束/yes/no`。

## 16. 文件管理器与画廊树组件（PLAN-114）

AGE 包按入口绑定实际导入的组件和辅助模块。原 Widgets Gallery 的
`/filetree` 与 `/treeview` 各有独立的受检组件闭包。嵌套记录和列表携带节点
ID、标签、子节点与 badge。展开和选择使用所声明的节点 ID。子组件绑定的属性与
事件载荷经共享检查，无效组件引用、缺失声明和不匹配的载荷会产生具名诊断。
路由保留目标页的诊断及其他可装载页面。

AV 和 A2Vue 根据已受检的模型与事件函数生成视图。文件管理器的目录结果通过
`file:list` 回复为 `DirListing`，目录项保留 `u64` 大小和 `i64` 修改时间。
`file:mutate` 与 `file:open` 绑定当前实例的宿主请求与回复。文件访问由宿主在
实际读写或打开前按活动授权检查。实例关闭后，旧请求和回复失效。Windows 受检
桌面可打开同一已授权根内的普通文件。A2Vue 的打开动作返回桌面使用提示。

## 同包跨单元 Store（PLAN-1112）

受检 widget runtime 从同包 `use <module>: <Store>` 选择实际 Store 声明。
一个消费单元绑定一个 Store。导入字段使用 Store 命名空间，普通组件字段随各自
挂载。共享消费者根持有同一 Store，子组件进入事件和生成视图前同步它，子事件的
Store 改动并回同一根。独立挂载各持有一份 AV 模型。绑定或类型不兼容时具名拒绝，
旧场景重放也具名拒绝这种 Store。外部 Store 代码的消费端诊断锚到导入位置。

受信宿主的 `service:todo` 回传绑定进入受检 handler。字段、类型、挂载与
绑定匹配后才执行，普通 widget 输入无法调用这个完成入口。已验真实 013 的两组件
共享、动态列表和 typed 完成，细节见 [ASE 原生 Todo 与本地持久化](../ase/native-todo-persistence.md)。

Iced 路由的外壳和页面可以通过应用所有者共享 Store。各页以独立的 AV
程序和模型挂载。Store 字段跨程序时校验声明布局，并按目标程序的类型索引
重建值和 owned 资源。处理器和视图都成功后，Store 变更才可提交。提交要求
页面仍挂载且 Store 版本仍是本次处理读取的版本。应用退出时释放所有 Store 值。

同名页面字段与 Store 字段保持各自的绑定。直接字段名读取页面字段，限定到
Store 的字段名读取应用 Store。

A2Vue 的受检 widget 执行体将含 owned 文本的记录写入列表时保存独立的值。
赋给 owned 局部变量的隐式转移按受检所有权事实清空来源。动态值的空值检查
保留后续读取同一个动态值的能力。应用 Store 可在不同 SFC 的文本资源账本间
传递文章列表及可选记录。

受检 `input` 或 `textarea` 的输入事件可以显式接收文本。当控件直接绑定可变
文本字段，且 `oninput` 使用无载荷回调时，受检转换先更新该字段，再调用原回调。

### 受检路由动作（AutoUI PLAN-121）

受检 widget handler 保留 `router.push(path)` 与 `router.back()` 的执行位置。
`path` 按文本表达式检查，可以读取当前消息载荷、模型和局部变量。
成功的 AV 会话转换按执行顺序交出导航请求。未执行的分支与失败回滚的转换
不会交出请求。应用宿主消费已提交的请求并管理实际路由历史与挂载生命周期。

### 受检可选记录（AutoUI PLAN-121）

受检 AGE 包面的模型字段和函数注解用 `?T` 表示可选值。对可选记录 `x`，
`x != None` 的真分支与 `x == None` 的 else 分支可读取同一记录的成员。
检查跟随原接收者，嵌套条件保留仍有效的检查。给接收者重新赋值会使检查失效，
随后读取或写入成员需要对当前值重新检查。无法证明存在性时，编译器在成员处报告
`source.age.option-presence`。

AGE 包 handler 在受检分支内可用 `.field.member = value` 更新可选模型字段。
提交前核对目标成员与赋值类型。提交保留 `Some` 活臂、其他记录成员及其 owned 值。
视图读取通过独立的受检投影保留原模型，分支内的字段更新结果可供后续读取。
AV 会话和 A2X TS 使用同一受检语义。

### AC 状态根 Store 裸列表与可选记录投影（PLAN-1174）

- **裸列表唯一元素型投影**：在 AC 状态根车道，Store／模型中的裸 `var xs = []` 仅在所有写点可唯一证明同一具体元素型时才投影为 `List<E>`：
  1. 语言前门（`age_component.rs::infer_bare_list_fields`）：当所有 handler 的 `.xs.push(...)` 与 `.xs = [...]` 均指向同一已声明记录或标量元素型且无歧义项时，投影为 `[]E`；无推导信息、含不可推导 `Dyn`/`Http.get_json` 源、或元素类型冲突时保留 `[]`，由受检前门具名拒（`source.age.component-unsupported`）。
  2. AutoUI 工程准备（`ace_back_api::project_store_http_lists`）：当 Store 裸 `var xs = []` 的全部赋值均为 `.xs = Http.get_json("<path>")` 且 `src/back/api.at` 存在唯一无参 `GET <path> -> []Record` 受检契约时，投影为 `List<Record>` 并重写为受检 `back.api` 调用（`.xs = <fn>().wait`）；无匹配、多端点歧义或类型冲突时保持裸 `[]` 具名拒绝。
- **可选记录 `?Record` 状态根载体**：AC 状态根准入 `?<T>`（`TypeRef::Optional`，已声明记录与标量叶）；`resolve.rs` 为 `module.global.set` 的裸 `None` 构造子按 cell 声明的 `Option<T>` 重标类型（错型 `Some(Other)` 保持 `source.type-mismatch` 具名拒）；`ace-native`（`emit.rs`、`lower.rs`、`acmod_state.rs`）以 16 字节集合 `Cell`（`TAGGED` 节点，`mn_coll_variant_{pack,disc,project}`）承载 `Option<T>`，沿用 0/1 元素读回与双实例快照隔离（`0`＝`None`，`1`＝`Some(Record)`）。同时修复 stateful 车道 `MirInstr::DynIs` 缺失 `uextend(I32)` 的既有缺陷。
- **回归绑定**：`ace-core::plan1174_store_field_projection`（5 例）、`ace-native::acmod_state_lane::a_store_bare_list_and_optional_record_roundtrip_with_instance_isolation`、`auto-ui-runtime::ace_back_api::plan1174_store_projection_tests`（2 例）、`auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_projects_bare_store_list_and_optional_record_with_two_instances`。原页 `017`/`018` 清除 `field st_* is []`（推进至 `try/catch` `mn.invoke`，D-1174-01）；`021` 清除 `?Article` 并构建出完整 AC PE DLL（推进至 10 字载荷帧上限 `St_AddPost`，D-1174-02）。

### 视图内联事件 lambda 的包面绑定（PLAN-1176）

- **合法作用域**：视图事件位上语句面完整（非 `foreign`）的内联 lambda（`oninput: () => { … }`、`onclick: () => { … }`）在包面与 AC 事件前门绑定到确定性合成消息 `__age_view_lambda_<index>`，序号＝视图遍历序（主视图，然后命名视图按声明序；元素直接 lambda 先于嵌套元素的），与宿主 `ace_node_desktop` 的键入路由同序。lambda 体含 `if { … }` 嵌套块合法；宿主 widget 无 `msg`/`on` 块时同样合成。
- **载荷**：`oninput` lambda 所在输入框绑定了可承载类型的模型字段时，载荷为该字段类型，第一条语句把载荷写进字段再跑 lambda 体（"先写值、再派发"）；未绑定字段的 `oninput` 载荷为 `str` 且不绑定；其余事件键为无载荷。AC 派发受既有载荷帧合同约束（仅 `i32` 标量与借用 `Str`）：`float`/`double` 载荷在机器码之前以 `acmod.call.rejected` 具名拒，与具名 handler 同规则。
- **具名拒绝**：视图语句文法不能表达的 lambda 体（如含 `let` 绑定）仍按 AGE 组件回退诊断（`source.syntax: expected \`fn\`, found \`widget\``）拒绝，绝不静默绑定；`foreign` lambda 不绑定。
- **实现**：`age_component::synthesize_view_lambda_handlers`（幂等）在包绑定（`packages/binding.rs`，早于 `bind_widget_packages` 与 `add_widget_runtime_state`）与事件派生两处调用；`live_view::event` 为合成消息发射 `event` 行（`oninput` 于 `input`/`textarea` 另发 `input-text` 行）。AV 车道对 lambda 的既有处理不变。
- **复验入口**：`ace-core::plan1176_inline_view_events`（4 例）、`auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_dispatches_inline_view_lambdas_from_the_package_face`（`load_app` 包面装载后直接派发合成消息并读回机器状态）。原页 `005-login` 在 `--project` AC 入口 `exit=0`；`003-converter` 越过视图绑定拒绝，后续卡 `math.round` 未接线与 `float` 载荷帧（D-1176-01）。

## 028 Launcher 与 CommandPalette（AutoUI PLAN-122）

028 通过包导入装配 096 CommandPalette 和两个原辅助模块。AV/Iced 与 A2Vue 消费同一受检包描述。列表重排时使用声明的键关联组件实例与动作。传入的分类和网格控件保持 Launcher 的消息归属，CommandPalette 在当前挂载内处理输入、方向键、确认和关闭。

Iced 在可编辑输入进入活动视图时处理 Launcher 的聚焦请求，通过输入控件已注册的按键通道派发上下键和提交。Escape 由活动模态收到，显式禁止外部关闭的模态隔离外部点击。列表有查询时按 Escape 清词并重新挂载列表，空查询时按 Escape 关闭。原生组件订阅保留声明的 Ctrl+Space 绑定。分类和网格入口在普通 `flex-wrap` 横排中按可用宽度折行。受检对话框将未处理的 Tab 交给窗口绑定，已声明的输入聚焦会落到原生编辑器。单实例受检根声明全视口布局时占据窗口内容区。Launcher 的两态使用主题底色与半透明黑色遮罩，保留外点关闭和各自的键盘语义。受检网格消费声明的列数和像素间距。

A2Vue 将受检弹窗渲染为浏览器模态，禁用的编辑器恢复后可取回原有焦点。浏览器的静态图标按名称导入，动态名称从本地图标目录解析。已检查的包入口可把旧字面量存储键接到浏览器宿主的存储绑定，Launcher 在初始化业务模型前恢复最近使用项。

独立模式的 palette 将确认请求交给 Launcher 校验实例、会话和结果版本。宿主缺席时，组件显示 Launcher 返回的拒绝信息并返回编辑。成功的网格动作写出原 `__desktop_cmd` 请求格式。关闭和重挂载以当前实例处理后续事件。可复跑入口为 `ace_node_desktop_window --source src/front/app.at` 和启用 `AUTO_UI_ACE_VUE=1` 的 `auto build --render vue --gen-only`。

## 包内 Store、受控媒体和 HTTP（AutoUI PLAN-116）

同包跨单元 Store 的 handler 可以用 Store 名调用其消息。无类型且以空列表初始化的 Store 字段可以写入，受检视图可以读取该列表。受检 handler 中的裸 `return` 提前结束当前 handler。

受检包面的模型字段和 hook 局部量以 `[]` 初始化 `[]str` 或 `[]Str` 时，元素沿用 `Dyn` 兼容规则。组件面及受检包面其他显式元素注解按声明定型。括号注解使用解析得到的元素和长度，类型周围的空白与块注释遵循语法的 trivia 规则。

受控 `video` 和 `progress` 可以通过 `$0` 或 `$event` 转交宿主媒体事件的载荷。受检消息按事件类型及实例校验。其他宿主元素继续使用既有准入规则。

运行中包会话有已获授权的宿主 HTTP provider 时，初始化及后续事件派发均可使用 HTTP。关闭会话取消待处理的 HTTP 工作。

## 受检 `actions` 成员槽（AutoUI PLAN-120）

AGE 的两个包编译入口（组件面 `age-component` 与包面 `age-package`）接受 widget 的 `actions { … }` 成员。此前该槽位在成员 span 具名拒绝，原样 041 因此在入口报 `expected fn, found widget`。

- **语法**：`actions` 进入 contextual 声明表；`age-node-member` 增加 `age-actions-member` 备选。条目体接纳下列词元形式：`action (id: …, handler: .Msg, title: …, icon: …, shortcut: …, enabled_if: …, checked_if: …)`、`toolbar { item (action: "<id>") | sep }`、嵌套块，以及 ident、int/`affix-num`、字符串、`sep`、`.`/`:`/`,`/括号/`-`/`+`。布尔关键字 token（`true`/`false`）不在其中。`sep` 在两个 AGE profile 中是软关键字（ident 拼写 `age-bare-sep`），须单列。属性值位置的 `.Msg` 拼写由条目体接纳，无需单独规则。条目体不参与受检执行。
- **投影**：投影行为 `role: "actions"`，`text` 取花括号之间的原文；条目与工具栏顺序由宿主侧解析（AutoUI `ace_actions`），不在语言侧建注册表模型。
- **校验**（按作者书写形扫描 `action (` 与首个 `toolbar {`；均在引用的源位置具名拒绝）：
  - `handler` 未命中本 widget `on` 块声明的事件 → `source.age.action-handler`；
  - `id` 重复 → `source.age.action-duplicate`（消息带首次声明的字节位置）；
  - `toolbar` 的 `item (action: "<id>")` 引用本成员未声明过的 id → `source.age.action-toolbar`，位置落在该 id 值。
- **两端触发语义**：
  - 快捷键：带 `shortcut` 且 handler 为零载荷 `on` 事件的动作并入窗口级快捷键表（Iced `ace_shortcuts::widget_shortcuts` 与 Vue `createCheckedWidgetView` 的 `onShortcut` 读同一张表）。同一键 `bind` 优先；带载荷 handler 不进表；拼写按旧 `action_config::normalize_shortcut`：只认 `Ctrl`/`Control` 与 `Alt` 修饰键并前置，`Shift` 拼写被忽略，单字符键一律小写（`Ctrl+Shift+Z` → `Ctrl+z`），多字符键保留原拼写（`Alt+F4`）。Iced 的命名键通道目前不含 `F4`，`Alt+F4` 的实际派发只在 Vue 侧成立。
  - 工具栏：视图里没有子元素的 `toolbar` 元素按 `actions.toolbar` 的**显式** `item` 顺序合成按钮，`sep` 渲染为分隔符字形（Iced `│`，Vue `|`）；按钮与快捷键派发同一 handler。合成行不应用元素自带的 `style`。`actions.toolbar` 自身为空时得到空行，不合成按钮——不从动作清单自动补项。
  - 条件：`enabled_if` 对合并根状态求值，支持字段读（`.store.x`/`.x`/`x`，导入 store 字段兼容 `st_` 前缀）、整数与布尔字面量、比较、`&&`/`||`/`!` 与括号；读不到或认不出按禁用处理。指向同一 handler 的多条动作都声明条件时须全部为真。禁用时快捷键与按钮都不派发；Iced 按钮置灰，Vue 按钮带 `disabled`。
  - `checked_if` 仍只解析、尚无消费方；菜单勾选态由 `menubar-checkbox-item` 的 `checked` 属性承接。
  - 未声明的 action id 在渲染面点名（`ace.actions: unknown action …`）；源位置校验先拒后，渲染面只留防御。
- **未声明 `actions` 的应用**：快捷键表为空；无子元素的 `toolbar` 仍走占位渲染并得到空行（不合成按钮）；其他元素行为不变。

## 受检编辑器与宿主内建（AutoUI PLAN-120）

受检 AGE 的编辑器与宿主调用有唯一目录 `core/src/source/widget_host_ops.rs`
（能力键 `widget.editor/1` 与 `widget.host/1`），源面解析、HIR intrinsic、
AV MIR 准入/执行与 A2X TS 发射都读这张表。

- **编辑器内建（`widget.editor/1`）**：`code_editor_text`、`code_editor_set_text`、
  `code_editor_cursor_line`、`code_editor_cursor_col`、`code_editor_selection_len`、
  `code_editor_undo`、`code_editor_redo`、`code_editor_select_all`、
  `code_editor_cut`、`code_editor_copy`、`code_editor_paste`、
  `code_editor_fold_toggle`、`code_editor_fold_hidden_count`。参数与返回类型按目录
  固定；未登记函数仍以 `source.module-symbol` 具名拒绝，参数个数/类型不匹配报
  `source.widget-host-argument`。局部声明遮蔽目录名时按遮蔽后的符号解析。
- **宿主内建（`widget.host/1`）**：`console_log`/`console_lines`/`console_clear`、
  `fs.tree`/`fs.join`、`File.exists`/`File.read_text`/`File.write_text`、
  `Env.get`、`Process.exit`。源面同时接受裸名与 `fs.`/`File.`/`Env.`/`Process.`
  点号形；包绑定与 handler 调用检查把它们当受检调用，不再算外来调用。
- **执行面**：内建经 `WidgetHostProvider` 执行；provider 缺席时在调用点具名
  拒绝（不静默成功）。编辑器键经 `code_editor::storage_key` 归一，宿主内建与
  受检帧渲染的是同一注册表条目；读不到键时 `code_editor_text` 以
  `no editor registered for key` 具名失败，`code_editor_set_text` 可在元素构建
  前建实例。`Process.exit` 记录进程级退出码，窗口壳读到后以该码真实退出。
- **Node 面**：A2X TS 把内建发射为 `a2x_widget_host_call("auto.widget…")`；
  Node 运行时从 `globalThis.__a2xWidgetHost` 取宿主，缺席时抛具名 `A2xTrap`。
- **浏览器面（A2Vue，PLAN-120 T-06）**：生成的 Vue 工程在 `src/lib/widgetHost.ts`
  安装 `globalThis.__a2xWidgetHost`（`main.ts` 先于 `App.vue` 导入），与桌面
  `UiWidgetHostProvider` 同一目录、同一缺省语义。**每个生成的 Vue 工程都会安装
  该 provider**（未走受检车道的工程只是多一个惰性全局；`regenerate_source_files`
  与自愈路径同步补写该文件，旧工程再生成不会出现悬空导入）：
  - `Env.get` 未命中返回 `""`；`File.read_text` 读不到返回 `""`；`File.write_text`
    恒成功（失败经随后的读回观察）；`Process.exit(code)` 记录 `__AUTO_UI_EXIT`
    并返回 0，浏览器不终止页面。
  - 浏览器没有文件系统：`fs.tree` 与 `File.*` 落在**虚拟工程树**上；宿主页可在
    挂载前注入 `globalThis.__AUTO_UI_ENV`（`Record<string,string>`）与
    `globalThis.__AUTO_UI_FILES`（`path → text`）。`fs.tree` 的 JSON 形状与
    `av-core::widget_host::fs_tree_json` 一致（id=相对根的全路径、`kind`/`icon`/
    `is_leaf`/`badge`、目录优先排序、跳过点文件与构建目录）。
  - 编辑器内建仍经 `editorBridge`：生成壳把 CodeMirror 原语挂到
    `globalThis.__a2xEditorHost`，受检 `code_editor` 元素按键注册/注销。
  - `FileDialog` 包的 `fd_command`/`fd_view`/`fd_event` 邮箱在浏览器面由生成视图的
    `pumpFileDialogs`（100 ms）驱动（桌面面为 Rust `CheckedFileDialogIo`）；读路径
    投影（active/currentDirectory/entries/selected/canAccept/mode/saveName 等）与
    `DialogModel` 同形，`accepted`/`cancelled` 经同一通道回父件。**具名 hold**：
    浏览器泵暂不实现 overwrite 确认臂（`confirmOverwrite`/`overwriteBack` 返回
    nil）与非法命令的 `error` 事件（`invalid_path`），这两项只在桌面面成立。
  - 能力键与准入不变：`widget.host/1`/`widget.editor/1` 的源面目录、参数与返回
    类型在浏览器面同表校验，未登记调用仍具名拒绝。
- **动态行装载**：`json.to_value(<text>)` 走 `json.parse`，`fs.tree` 返回目录
  记录；宿主整体填充的无注解列表归一到动态元素列表，记录字段经动态行投影读。
  041 的 `tree_nodes` 与 TreeView/FileDialog 的记录列表依赖这条车道。

**2026-12-03（PLAN-1190，041 dock-layout）**：checked JSON 值域补三处（AV 与 AC 同语义、同一目录登记）：

- `json.object_i32(raw, key, fallback)` / `json.object_text(raw, key, fallback)`：对 JSON **文本**取整型/文本字段，缺失、非对象或类型不符一律回 `fallback`；AC 以 in-module 原语 `mn_json_object_i32` / `mn_json_object_text` 实现（无宿主）。
- `json.has_key(value|text, key)`：操作数可为动态对象，也可为 JSON 文本（`has_key(json.stringify(obj), key)` 的 VM 方言）；AC 的 `mn_json_has_key(bits, key, words)` 先解析文本再查键。
- 动态值索引：`dynList[i]` 在 AGE 受检面按「i32 键的对象读」建模；运行时的对象读取在键为整数且对象位是（盒装）LIST 时按列表下标取值（`mn_coll_object_get`），越界仍报缺失；目标为 `Dyn` 时接受任意盒装条目（`allow_dyn`）。
- 文本局部：`var name str` 被赋予 owned 文本（`name = name + "-"`、`let digits str = json.stringify(v)`）时绑定/赋值位把局部提升为 owned（`Str`）槽，lowering 以 MOVE/`StrToOwned` 落位，消除 `mir.copy-type`/`mir.mut-conflict`；typecheck 在 AGE 面允许 Let 的文本跨借用/owned。

**2026-12-04（PLAN-1217，`a68fe28060` + `auto-ui 9b2c1d21f5`）**：闭合 `041-auto-edit` AC 动态值面（`D-1190-03`）与 `treeview`/`filetree` A2R 递归记录（Design 69 r2）：

- AC 动态值面：`collections-runtime` 支持嵌套 `DYNAMIC` 拆箱（深度上限 `256`，超限具名 `OBJECT_CYCLE`）与 `mn_coll_object_get` 动态装箱（`allow_dyn`），`native/lower.rs` 打通 `MirInstr::DynTake` 的 `List<Dyn>` / `List<T>` / `Object<Dyn>` 物化与 `auto.widget.console.*`，`auto-ui` `UiAcHostProvider` 补齐 `editor.*`/`fs.tree.v1`，`041-auto-edit` AC 与 AV 原页对账均 `errors=[]`。
- A2R 递归记录：`a2x-core`/`a2x-rust` 落地 Design 69 r2（`MAX_RECURSIVE_TYPE_NODES = 256`、`MAX_RECURSIVE_BACK_EDGES = 256`、`A2X_REC_MAX_DEPTH = 256` RAII 守卫与 `A2X_MAX_DYN_DEPTH = 256`，同时保持 `D-1190-06` `collections_runtime_source` 零 `A2xDyn` 引用）；`age_package.rs` `ModelRecordLiteral::expand` 流式展开嵌套列表（`filetree` A2R 产物 ~184 MB → ~4.8 MB）；`ace_a2r_guest.rs` 支持单 `str` 跨 2-word 载体派发；`treeview`（AV/AC/A2R 4 动作逐状态一致）与 `filetree`（AV/AC/A2R 均 `errors=[]`）达成三端闭合。

## 受检通知通道与包面宿主存储/时钟（PLAN-1155）

- **通知（W1，复用 legacy `__toast` 通道）**：外部 `toast()`/`toast.<variant>(msg,
  position:, duration:)` 的 handler 闭包由 AutoUI **组件面** prep
  （`prepare_component_source_for_target`）归一化为受检 `__toast`
  模型字段的**追加赋值**（记录格式与 legacy 通道同：`\u{1E}` 分隔、
  `kind\u{1F}msg\u{1F}position\u{1F}duration_ms` 四段；消息保持作者字面量原样作
  拼接操作数）。桌面桥在 `diff_and_apply` 按每实例**消费水位线**只解析新增尾巴
  入队（事件道无宿主清空回写，追加+水位线代替）；宿主编排拍压栈、按
  `shown_at + duration_ms` 清扫到期（200ms 下限与 legacy 同）；desktop shell
  腿与 legacy `__toast` 通道共用堆叠（上限 8），node Component 腿（本组验收
  窗口）为进程级展示栈，无 8 条上限。
  未登记变体（如 `toast.custom`）不改写——handler 具名缺席
  （`no on <msg> handler is declared`），不静默成功。受检宿主效应路线
  （通知 op 进宿主目录/AV spec/provider）不在本组扩：事件道 Atom 描述子无
  `eval` 语句形/`unit` 类型且授予集不含 `widget.host/1`（116 R-23 记过名的
  语言面，实测双重边界拒）。
- **包面存储宿主（W1）**：`storage.get(<key>)`/`storage.set(<key>, <value>)` 登记为
  `widget.host/1` 宿主内建（dotted 接收者 `storage`，符号
  `auto.widget.storage.get.v1`/`auto.widget.storage.set.v1`），包面 handler 直达
  拥有存储的宿主。组件面仍走 PLAN-105 的模型字段仿真（事件道无宿主执行腿）；
  组件面存储守卫对**已登记**动词放行、未登记动词仍
  `source.age.handler-effect: storage calls require the owning host` 具名拒。
  宿主语义：进程级、随宿主生命周期；键为作者命名空间（如 `clock.alarms.*`）；
  读未写的键回空串（legacy localStorage 口径）；空键/带通道保留分隔符键/超长值
  具名拒绝；provider 缺席在调用点具名失败（fail-closed）。生命周期=进程级、
  不跨重启（W1 具名边界）。
- **包面宿主时钟（W1）**：`Time.now_sec()` 登记为 `widget.host/1` 内建（符号
  `auto.widget.time.now-sec.v1`），组件面仍走 105 的种子字段仿真。
- **TS 面**：上述三符号在无宿主附着时走进程内回退（存储回退图读未写键回 `""`、
  时钟回退 `Date.now()/1000`），不 trap。
- **load_app 单元链**：`load_front_package` 对每个单元在 `prepare_store_units`
  之后补 `rewrite_vm_natives`（`dialog_open(…)`→`""` 按 116 R-23 取消合同、
  `file_basename`→注入 helper），幂等；`--project` 入口因此与
  `prepare_package_source` 链同口径。
- **事件文档预算档**：组件事件程序的 MIR 携带 `ac.age.elem-view.v1` 标记
  （与 collections 变体同纪律），W110 给 AGE 组件面的 64MB verify-analysis 档对
  Auto/owned 腿同样生效（012 Tick 形巨型 handler 的所有权分析在该档内）。

## 包面通道载荷、输入回写与记录流派发（AutoUI PLAN-110）

受检 AGE 包面支持分支与循环体内的子组件通道调用，并按源代码所在分支守卫位置发射出站事件；无状态子组件的常量载荷通道（`unit_callback_literal`）通过 `handler_forwards` 携带作者字面量载荷，并保留字面量种类（`"42"` 仍是文本、`7` 仍是整数、`true` 仍是布尔，不按文本回推类型）。子组件向父组件转发的根消息在非 HTTP 包内维持同事务内联回滚语义，在声明 HTTP 的包中入队由宿主重放调度。

`input (value: .field)` 在组件无文本载荷 `oninput` 或与文本输入联动时，由会话为模型文本字段合成受检 setter 并在 `dispatch_input` 中先于 handler 写入。`computed` / `watch` 成员中的 `.store.*` 引用及 `if` 表达式递归与视图保持同源重命名，视图事件实参支持点前缀循环变量。

顶层 JSON 数组经 `Http.get_json` 写入无类型动态列表字段（`List<Dyn>`）时，类型检查、MIR 校验与所有权检查放行该赋值，运行时移动指令将 `Dyn` 包裹的 JSON 数组解包为列表句柄。`json.from_value` 在包面映射为 `auto.json.stringify.v1`，`av.text.scan/1` 能力统一按 HIR 内建实况派生并放行包面 `StrTrim`。`WidgetProgram` 为单标量记录载荷根消息提供 `payload_messages` 与 `dispatch_fields` 宿主派发入口。

## 受检包面动态列表里的标量与插值显示（PLAN-1149，2026-11-28）

> 来源：[PLAN-1149](../../plans/archive/1149-age-dyn-list-values-and-interpolation.md)（用户裁定 Q1=A、Q2=A）。

- **入槽前装箱**。受检 AGE 包面里，`f32`、`f64`、`int`、`bool` 经 `push`／`insert` 写入元素类型为 `Dyn` 的列表（`var xs List = []`）时，入槽前装箱为 `Dyn`，保留具体类型和值，浮点按位保留。从列表读出的元素仍是 `Dyn`。局部列表与 model 列表同一条规则；同型赋值（`Dyn` 列表到 `Dyn` 列表）原样转移。文本元素与 JSON 值沿用各自的既有通道。
- **插值时格式化**。`${x}` 中的 `Dyn` 若持有上述标量或文本，按装箱内实际类型的既有显示规则产出文本（`7.5`、`13`、`true`、`false`、原文本），与同类型具体值的插值一致。格式化只发生在这个插值入口，不改动列表里的值和类型；同一元素可重复读取。AV 执行器与 A2X-TS 后端（生成 Vue/SFC 的运行时）给出同样的文本，只有下面这一处边界不同。
- **A2X-TS 的数值边界**。未启用 JSON 能力时，TS 运行时里的动态值是普通的 JS 数字，不带 f32／f64 标签。恰为 f32 可表示的数字按 f32 规则显示，其余数字（只能是 f64）按 f64 的控制台规则显示。因此一个恰为 f32 可表示的 **f64** 值在 TS 侧按 f32 规则显示，而 AV 按它实际的 f64 类型显示。例如 f64 的 `1.0000001192092896`（1＋2⁻²³）在 TS 显示 `1.0000001`、在 AV 显示 `1.0000001192092896`；f64 的 `Infinity` 在 TS 显示 `inf`、在 AV 显示 `Infinity`；f64 的 `-0.0` 在 TS 显示 `-0`、在 AV 显示 `0`。2²⁴ 以上 f32 可表示的大整数同样受影响：f64 的 `1073741824.0`（2³⁰）在 TS 显示 `1073741800`、在 AV 显示 `1073741824`。启用 JSON 能力时动态值带类型标签，显示按标签走，没有这条边界。
- **拒绝的边界**。装箱的是不能直接显示的载荷（列表、记录等）而进入插值：AV 执行器返回具名语言陷阱 `DynTypeMismatch`，TS 运行时抛同名陷阱；不是基础设施故障。包面上列表元素的静态类型就是 `Dyn`，所以这种拒绝只有运行时陷阱一种情形，没有编译期诊断。插值之外的 `DynTake` 式强制类型提取、落到具体类型注解位的取值，继续按各自既有规则校验，不因本节放宽：其中 `Dyn` 落到 `float` 注解位沿用既有的 JSON 数值取值（`int` 42 取成 f32 42，PLAN-1149 裁定 Q3=A）。按变量名从混合类型的记录列表取字段（`row[field]`）仍是编译期的 `is arm type mismatch`，与本章无关。

## 包面 handler 里按键读取 `Dyn` 行的值（PLAN-1152，2026-11-28）

> 来源：[PLAN-1152](../../plans/archive/1152-age-dyn-row-field-reads-in-package-handlers.md)。
> 画廊图表组件的 handler 形：`for d in .data { for f in .fields { var v = d[f] … } }`——
> `.data` 是无默认值的 `List` 值参数（元素 `Dyn`），`f`/`f2` 是 `str`。原源零改动。

- **读取的形状与类型**。`d[f]`（`Dyn` 基座、变量字符串键）降到 `ObjectGet { base, key }`，结果静态类型是 `Dyn`；编译期不按字段类型分支（混合类型记录按变量名取字段的推断不在本条，仍是 1149 的 `is arm type mismatch`）。键的物化（`List<str>` 循环头的文本元素读）与 `var color = cs[ci]` 一类文本元素值读，在受检 AGE 包面（Auto profile 的 elem-view 变体）是 sanctioned 的消费：整读产生只读副本，不破坏源列表。
- **取值与比较沿用现行规则**。`var v = d[f]` 后的 `Dyn` 与具体类型比较、赋给具体类型局部，走既有的单侧 `Dyn` coerce（按对侧具体类型提取；载荷不符 → 具名陷阱 `DynTypeMismatch`）；`var vf float = d[f]` 落到 float 注解位沿用 1149 Q3=A 的 JSON 数值取值。`${d[f2]}` 沿用上一节的插值显示。
- **具名边界**。键不存在 → 运行时具名陷阱 `ObjectMissing`（PLAN-964 的动态键读取合同）；键存在但载荷不支持目标位 → `DynTypeMismatch`；都不是基础设施故障。记录/变体元素的整读出仍按 `view-escape` 拒绝（既有守卫，PLAN-1146）；本放行只作用于文本元素，且只在包面 Auto profile 准入——collections 组件面、纯 Auto 面与冻结窄面不变。
- **永久 case**：`crates/av/tests/cases/plan1152_dyn_row_field_reads.rs`（三形状执行、具名边界两例、场景/检查函数路径编译代理；变异检查：回退放行后重放回 16 条 `verify.view-escape`、正用例红）。

## 015 Notes 原样装载的包面适配（PLAN-1146，2026-11-27）

> 来源：[PLAN-1146](../../plans/archive/1146-age-component-notes-015-av-replay.md)。
> 本节只写**已验行为与边界**。原源零改动，下列适配全部发生在宿主 prep、宿主入口与
> 三处编译器规则上。
>
> **现状（阶段二）**：015 原样源已在 `ace_node_desktop_window --project` 装载并渲染
> （`frames_rendered=1`、`errors=[]`、116 个元素（种子数据）、31 个动作站点），Init/新建/编辑/筛选
> （文件夹、标签、搜索）/置顶/删除六类 handler 链各有一次真实回放，后端落库逐项核对。
> 入口为 `--project …/015-notes/src/front/app.at --back-origin <真实后端 origin>`，
> 后端是应用自己的生成 Rust 服务（`auto service --server rust`，自 `examples/ui/015-notes`
> 启动）。进程内的旧 VM 后端替身对记录列表回 `[null, …]`，不可用于本例；
> `auto service --server av` 不接受 `api.at` 的 `pub` 项，本例未用。
> **入口已变（2026-12-07 复核）**：`ace_node_desktop_window` 此后移除了 `--back-origin`，默认拓扑是「合并」（进程内受检后端、零 TCP）。当前入口为 `--project …/015-notes/src/front/app.at`，复核结果：退出 0、`frames_rendered=6`、`errors=[]`（装载级；六类 handler 链的交互收据仍取自上面的 `--back-origin` 入口）。

### 宿主 prep（auto-ui `ace_source_prep` / `ace_widget_packages`）

| 适配 | 触发条件 | 行为与边界 |
|---|---|---|
| `view fn` 片段在调用点内联 | 行首的 `view fn Name(p: T, …) { … }` 声明 + 独占一行的调用 `Name(key: expr, …)` | 形参名换成 `(实参)`；片段里未被形参覆盖的名字（调用方的循环变量）原样保留。属性键位（行首，或紧跟 `{`/`,` 之后，且后随 `:`）不替换；字符串与行注释跳过。缺实参、调用行带尾随记号、声明畸形时原样留给 AGE。**一轮展开**：片段体内对另一片段的调用，只有被调片段声明在调用方之后时才展开 |
| 兄弟单元声明的组件包 | 应用任一 `app` 单元含 `use { package: … }` | 逐单元收集并装配（此前只看入口单元）；同包按 `package::id` 去重 |
| 对象字面量的保留字键 | 组件包模块源里，花括号前一个非空白字符为 `( = , : [ ? & \|` 或 `return` | 顶层键若为 AGE 保留字（如 `tag`）改写成字符串键 `"tag"`；JSON 键名不变。嵌套在值里的对象不递归 |
| 元素字段写重建取兄弟单元的记录表 | `.字段[下标].成员 = 值` 的记录类型声明在别的单元 | 既有 `xs.set(i, R { … })` 重建照常执行；本单元声明优先 |
| 字符串字面量拼整数字段 | 纯 store 单元里 `"字面量" + .<int 字段>` | 补 `.to_string()`。int 字段名取 model 与各单元 `type` 声明的并集 |
| 记录类型同一性 | 单元已从 `back.api` 导入，且自带 `type R { … }` 与后端记录**逐字段同构**（`str`≡`Str`、`[]T`≡`List<T>`） | 改为 `use back.api: … R`，去掉副本。不同构或未导入后端的单元不动 |
| owned 字段读进字符串局部 | 纯 store handler 里 `f = .<str 字段>`，`f` 是已声明的字符串局部 | 补 `.clone()`（与既有的实参位、`var x str = .field` 同理） |
| 存入后仍要读的局部列表 | 组件包模块 handler **顶层**的 `.字段 = 局部`，局部在本 handler 以 `List` 或 `List<…>` 声明，且同一 handler 后续语句（字符串之外）再出现 | 先 `for e in 局部 { 拷贝.push(e) }` 逐元素拷贝，再 `.字段 = 拷贝`。其余保持转移语义（见下） |
| prep 注入的文本谓词 helper 形参借用（PLAN-1158） | `<recv>.contains(<arg>)` 被改写成注入的 `__p105_str_contains(recv, arg)` | helper 形参声明为借用视图 `str`（`__p105_str_contains(hay str, needle str)`），调用点不转移调用方的 owned 字符串；helper 只读 `len`/`slice`/`==`。own `Str` 形参会把 `.fired.contains(cur)` 的 `cur` 移走，使同一 handler 余下的 `+ cur` 视图读报 `mir.use-after-move (view source)`。注入的 `__p117_str_split_*` 同纪律 |

### 后端合同绑定与宿主入口（auto-ui `ace_back_api` / `ace_node_desktop`）

| 适配 | 行为与边界 |
|---|---|
| PATCH 与文本列表请求体 | 方法 `PATCH` 走 `Http.patch_json`；必填的 `[]str`/`List<str>` **请求体**参数落 `List<Str>` 并进 JSON 载荷。查询/路径上的列表参数仍具名拒 |
| GET/DELETE 的参数走查询串 | 非路径参数拼成 `?名=值&名=值`（整数 `to_string()`），不再把 JSON 载荷接在 `?` 之后；无参数时仍是 `?`。**没有 URL 编码**：值按原样拼接，含空格、`&`、`#` 或非 ASCII 的查询值不被支持（具名限制）。GET/DELETE 上带 bool 或列表参数的端点无法拼进查询串，保持原先的 JSON 载荷写法（`url + payload`），应用照常装载；这类请求本身不被真实后端接受（013 `remove_completed(done bool)`） |
| `--back-origin` 作用于生成的绑定 | 宿主的地址改写同样作用于生成的后端绑定单元；`"auto:back:/api/…` 改写为 `"<origin>/api/…`，调用直达真实后端，不经进程内代理 |
| 逐单元收集组件包 | 见上表 |

### 编译器规则（auto-lang `ace-core`）

| 规则 | 行为 |
|---|---|
| Store 声明预筛 | 只有**行首**（仅空白前导）的 `store` 记号才算声明了 Store 的单元；注释或调用实参里的 `store` 不再触发 Store 声明投影 |
| 借来的元素存进未定型列表 | 元素类型为 `Dyn` 的列表在 `push`/`set`/`insert` 处同样拷贝整元素视图（文本克隆、记录按值拷贝），此前只有同型列表的 `push` 会拷贝。同型列表在 `set`/`insert` 处的既有规则不变 |
| 只读槽的读取拷贝 | 状态快照槽 `__age_s_*` 与 widget 输入参数槽 `__age_p_hidden_input_*` 同规则：`let` 绑定、调用实参、容器写入与**赋值**位置的列表/owned 文本读取一律拷贝，槽保持可读（`.base_tags = .tags` 之后仍可遍历 `.tags`） |

### 保持不变的所有权规则

「**局部**列表存入模型字段是一次转移」不变（PLAN-107）：`.last_tags = arr` 之后再读 `arr`
仍报 `mir.use-after-move`，重叠的两次转移仍必须报错。VM 作者源里的这种写法由宿主 prep
改写（见上表），不在语言层放宽。

### 已知缺口（具名）

- `view fn` 内联：实参表达式按出现次数重复内联（无一次性求值）；无逗号换行的对象条目不加引号。
- 字符串字面量拼整数按字段名并集匹配，另一记录的同名字符串字段会被误加 `.to_string()`；`var f str = .field` 的声明即初始化写法不在克隆规则内。
- GET/DELETE 查询值没有 URL 编码；记录同一性共享与 `Dyn` 列表在 `set`/`insert` 处的拷贝没有端到端用例。
- 以上几条 prep 适配的限制连同 `view fn` 实参无一次性求值、`var f str = .field` 不在克隆规则内，在册为 [D-1146-02](../../plans/KNOWN-DEBT-AND-RISKS.md)（遇到实际语料触发时连同用例一并修）。
- 存入后仍要读的局部列表的边界：只看 handler 顶层语句，嵌套块里的存入不改写；「之后再出现」按名字匹配——存入之后对该局部的 `push` 也会触发拷贝，此时模型字段里是存入当时的快照，看不到后续 `push`（与 VM 的引用别名语义不同）；改写发生时会丢失 handler 臂之间的注释与空行。
- 赋值位置的只读槽拷贝只接顶层赋值（对象键赋值 `obj["k"] = .tags` 另经容器写入规则拷贝）；可选记录成员赋值（`x.f = .tags`）走另一条路径，不做拷贝。
- **只对包面 `--project` 有效**。组件面 `--source` 装载 015 没有收据：场景重放车道对没有受检承载的 handler 调用报 `handler calls require a declared widget message, same-unit store method, or checked list operation`，回放车道不展开同组件的 handler 调用（PLAN-1146 T-04，按 2026-11-27 裁定不做，触发条件「有页的 handler 无法靠点击触达」未出现）。**2026-12-07 PLAN-1254 更新**：单元源组件面上 store handler 体内不带限定的自调用 `.Msg(…)` 现已归一成 `Store.<Msg>(…)` 并按 store 内联展开（`normalize_store_self_calls`，走 PLAN-116/105 既有通道；形参/局部量/循环变量遮蔽与宿主裸调用同名时不改写；未声明调用名、递归、实参数不符仍具名拒）。015 的 `--source` **仍未装载**（退出 4、同一句诊断）：实测其自调用抵达内联时已是 `store.<Msg>()`，首错是 store handler 体内对 `use back.api` 后端函数的调用 `update_note(…).wait`——回放车道没有后端提供方，属另一类缺口（曾记 KNOWN-DEBT D-1254-01）。**2026-12-07 PLAN-1273 关闭**：`--source` 入口现在识别「依赖应用自己后端」的源——最近的 `pac.at` 工程里有 `src/back/api.at`，且源导入 `back.api`，或调用了合同里声明、源里没有本地定义的端点——并把它装到包面的 merged 拓扑上（`back::api` 合同单元 + 进程内后端会话，零 TCP，即 `--project` 同一路径）。015 经 `--source` 退出 0、`frames_rendered=42`、`errors=[]`；022 同样由失败变装载；013 由组件面的内存后端改走真实后端。源导入 `back.api` 而工程没有合同时具名拒（`source.age.back-api: missing back/api.at`）；不依赖后端的源行为不变（012、016 收据逐字相同）。**边界**：这不是让组件面承载后端调用——组件面在记录列表所有权读写与顶层函数列表类型上的缺口仍在（D-1273-01），启动器车道标签仍记 `single_file`（D-1273-02）。事件车道一侧另有独立的正确性改进：调用本单元已声明函数的 handler 不再整段缺席（在被调帧挂起/恢复），带类型化列表字段的组件放行 `Http`/`json`，挂起快照按字段名对齐（修掉列表字段在末尾时的越界 panic）。列表 model 字段本身已由 AutoUI PLAN-131 承载（`plan131_event_lists`）。
- 脚本回放的动作序号随状态变化（键入、筛选后动作表会变），六类 handler 链是分多次回放逐项验证的，没有一条脚本跑完六类。

## 14. W1 类型与所有权补证（PLAN-1154，2026-11-29）

### 14.1 纯 store 单元的 helper 结果位归一（prep 合同）

`front_package_units_with` 把无 `widget` 声明、含顶层 `store` 的单元判为**纯 store 单元**，
与消费单元同享 PLAN-116 R-20 的顶层 helper 结果位归一（`normalize_store_helper_results`：
列 0 `fn`/`pub fn` 的结果词 `str` 等长改写为 `Str`，参数位借用 `str` 不动；跳过字符串与
`//` 注释）。020 `player_store` 实证：store 作为 `app::player_store` 独立模块编译，
`fn fmt_clock(sec float) str` 的 owned 拼接返回不再被 `expected str, found Str` 拒。
受检包面"结果位 `str`＝借用结果"的语言边界不变（内存安全的 `verify.borrow-escape`）。

### 14.2 AGE 包面模块 fn 体的 try/catch

模块级 `fn` 体（含包模块函数）在 age-package 面受理 `try { … } catch { … }`
（`try-stmt`/`catch-clause`/`finally-clause`/`catch-bind`/`r-finally` 对 age-package
开臂；resolve 走 PLAN-117 的 text 面 Try 降低）。029 `photo_gallery_validate_json`
的 `json.parse` 失败恢复族实证。`finally` 与 `catch e {` 错误绑定形在 AGE 面仍
**具名拒**（`source.unsupported`，fail-closed；全 aggregates 面才有）。

### 14.3 标量控件属性直读＝标量读（owned 克隆门）

布尔/整型等 **Copy 标量**的控件属性直读（model 字段与 widget 头形参同；
029 `disabled: .locked`、027 `tabindex: .revision` 实证）是普通标量读，**零克隆**。
只读槽（`__age_s_*` 快照、`__age_p_hidden_input_*` 输入参数）在 `let`/`var` 声明位的
克隆门收敛为 `vt_is_coll_owned`：只对真正持有资源的值（owned 集合/文本/owning 记录与
元组）包 `OwnedClone`；标量保持纯读。此前"任何非文本值一律 OwnedClone"把 bool 误包，
落到 Atom 描述符 `expr.owned_clone` 无对应案例（`source.internal`）。VM 作者侧的
`disabled: .locked == true` 规避拼法保持兼容但不再必要。


## 029 原页在受检双车道的装载、窗口消费与规模（PLAN-1156，2026-11-29）

- **宿主 prep**：`rewrite_package_list_params` 的参数括号只取紧跟 widget 名字的 `(`；此前把
  记录里的 `: []` 当作参数表信号而错位改写（D-1135-12 的真因，回归例
  `plan1156_list_params_paren_follows_the_widget_name`）。
- **受检后端的请求形**：有受检后端的车道上，页面的相对路径并入 `auto:back:` 作用域形；进程内
  会话的 GET/DELETE 接受页面自己的查询文本（非 `{` 开头者原样透传，与 split 线上写法一致），
  无查询也接受。整条原生照片臂（scan/thumb/full/窗口查询）按会话的应用身份直答。
- **`/api/photos/scan?entries=0`**（目录摘要）：`entries` 恒为 `[]`，仍带 `dirs` 与
  `root_missing`；服务端照旧列目录，省的是传输与前端解析。窗口视图的页面只请求这一形
  （整目录应答约 559 字节/项，10,000 项超出受检前端的 JSON 值节点上限 65,536）。
- **窗口行交给 AssetBrowser**：受检 AV 车道上定型记录不是动态对象，页面须把已载入窗口的行
  转成对象字面量再发布（只转窗口内的行，r2 记录形状）。语言层的「定型记录可作动态对象读」
  需另立合同。
- **官方 CollectionView**：`rows` 是模型缓存，由 watch 写入；每帧用语言自身的 `==` 逐字段比较
  条目与列（`cv_same_items`/`cv_same_columns`），值变了才重建行与绑定（父组件每帧传入新列表，
  所以「变了」按值判定）。每一行（卡片或占位）按页内逻辑位置作 key。效果：27 张卡片的帧
  从每事件约 130 ms 降到约 55–70 ms（debug）。**未验**：原地修改列表元素（如
  `.items[i].label = x`）是否触发该 watch。
- **页面的两条产品规则**：① 窗口读取失败交给 Store 的失败臂，同一窗口最多发 3 次，放弃后在
  页面自己的状态行写明（不写浏览器的 `errorMessage`，那会让浏览器拒绝一切区间请求）；
  ② `dir:` 目录只可能是页面自己发布的目录树里的，其余目录请求在发出任何读之前按名拒绝
  （受检两车道与旧 VM 车道都适用）。**具名边界**：受检桌面子车道上后端的 HTTP 失败是不进 `catch` 的语言层
  `Error`，处理器就地中断；收藏夹视图是整目录的客户端列表，实测 10,000 项目录下切换收藏夹失败
  （1,000 项正常），见 D-1156-01。
- **验收证据的口径**（细节与逐例耗时见 PLAN-1156 归档件）：Iced 车道 13 例是**进程内驾驭**
  （merged/split），视口几何与卡片点击由宿主投递，不是真窗滚动；真窗只有首帧模型证据。
  Chromium 1 例在真实浏览器里跑生成的受检 SFC（选择、进查看器、失败提示是门槛；键盘 End
  是报告项，D-1135-15）。未验：卸载结算（沿用 1135）。规模：1,000 与 10,000 项在固定需求下
  的窗口请求数、取行、驻留与在途完全相同（10 次请求、请求 `limit` 之和 150、驻留 ≤26、
  在途峰值 1），冷启动只建一次索引；耗时随目录变大的是冷启动。「输入到帧」是进程内驾驭的口径：
  从投递输入到页面采纳新窗口后第一帧标签发生变化，读数等于窗口采纳时间加至多一步，不含真实
  窗口的绘制与呈现延迟。

## Tauri 工程接管（PLAN-1073，2026-11-30）

Tauri 桌面工程（`render: "tauri"`）的生成、构建、启动、权限与失败语义。真实工具链：`tauri 2.13` / `tauri-build 2.8` / `tauri-cli 2.13` / WebView2（Windows）；其余平台未验证。

### 入口序列

- `generate_ui("tauri")`：Vue 增量编译与工程生成（`app.at`、`components/*.at` 在 `AUTO_UI_ACE_VUE=1` 且构建带 `ace-vue` feature 时走 ACE Vue lane，见 §15 边界）→ IPC 客户端与 Tauri 命令（`auto_api_gen::api_gen::generate_api(root, "tauri")`）→ 后端 crate（`tauri_backend::generate_tauri_backend`）。
- `run_ui("tauri")`：上述生成 → 依赖安装 → `tauri init` → 再生 IPC → `wire_tauri_shell` → `tauri dev`。`build_ui` 不服务 tauri（`tauri dev` 自带构建）。
- 契约或后端生成失败一律返回错误；不再降级为警告后继续启动。

### 后端 crate（`gen/back/rust`，包名 `<工程目录名>-back`）

无 `api.at` 契约时不生成。有契约时整体先在内存规划，再暂存到 `gen/back/rust.pending` 换入；规划期任何失败都是 `tauri.backend.*` 具名错误且**零写入**，既有 crate 保持不变。重复生成逐字节确定（收据无时间戳）。

| 文件 | 内容 |
|---|---|
| `src/types.rs` | 契约类型，`serde` 派生，`int`→`i64`（与 a2r 存储视一致） |
| `src/api.rs` | 适配层：命令调用的 `api::<fn>`，签名按 IPC 类型映射生成（`auto_lang_core::api::targets::tauri::tauri_ipc_type`，`int`→`i32`、`str`→`String`） |
| `src/api_impl.rs` | `api.at` 去掉 `#[api(...)]` 行后的 a2r 转译；与契约同形的 struct 提升为 `pub use crate::types::X` |
| `src/db.rs`、`src/<stem>.rs` | `db.at` 与伴生模块的 a2r 转译（经 `auto_generation_core::shared_generation` 的公开后处理） |
| `generation.json` | 收据：输入 fnv1a、端点、命令清单、包名 |

契约类型只支持记录：枚举、别名或无字段的类型在写入前具名拒绝（`tauri.backend.type-shape`）。标量 `int` 返回按 IPC 类型 `as i32` 收窄（超过 2^31 会回绕，记录为债务 D-1073-06）。适配层把 IPC 值桥接到转译实现的形状：`i32↔i64` 等整数宽度（含可选与列表元素）、`String→&str`、拥有记录→借用、`Vec<Item>` 或 `impl Stream<Item>` 源；无法桥接的形状在写入前具名拒绝（`tauri.backend.adapter: endpoint …`）。`types`/`api`/`api_impl`/`db` 为生成器保留模块名，伴生 `.at` 不得占用。依赖按生成代码的实际引用添加（`once_cell`、`futures`、`async-stream`、`tokio`、`a2r-std` 等路径依赖）。

两条 a2r 既有缺口由机械后处理兜底（根因仍归 a2r）：被 `for x in &p` 迭代的 `&[T]` 参数改为拥有 `Vec<T>`，其委托调用处补 `.to_vec()`；提升后的公共类型需带 `PartialEq`（`!= None` 比较）。

### IPC 契约（Tauri 2 运行时事实）

- **参数键**：Tauri 2 按 camelCase 解析 IPC 参数到 snake_case 的 Rust 形参。TS 客户端发送 camelCase 键（`{ noteTitle: note_title }`），TS 形参名不变。
- **流式端点**（`~Stream<T>`）：Rust 命令为 `async fn f(…, on_event: tauri::ipc::Channel<serde_json::Value>)`，以 `futures::StreamExt::next().wait` 消费适配层并以 `send` 逐项推送；TS 客户端为 `function f(…, onEvent: Channel<T>)`，Channel 由调用方持有。Channel 的 IPC 线格式是 `__CHANNEL__:<callback id>`，消息信封为 `{ message, index }`，流结束为 `{ end: true, index }`。
- **可选类型**：Auto 前缀 `?T` 与后缀 `T?` 均映射 `Option<T>`。
- **类型单源**：接线形态下 `commands.rs` 首行为 `use crate::api;`，契约类型为 `pub use <backend>::types::*`，不再内联定义。默认 `TauriGenerator::generate()` 输出只有两处变化：流式命令（原输出不可编译）与前缀可选类型 `?T`（原样透传为非法 Rust）。

### 壳工程接线（`gen/front/vue/src-tauri`）

- `Cargo.toml`：`<package> = { path = "<相对 gen/back/rust>" }`（可解析；旧 `../../rust` 行被移除），流式命令存在时加 `futures`。
- `src/lib.rs`：`mod commands;` 与 `use <lib_ident>::api;`，`tauri::Builder::default()` 换成 `commands::register_commands(...)`。
- `build.rs`：`tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&[…])))`，命令集取自 `commands.rs` 的 `generate_handler!`。声明 AppManifest 后应用命令**默认被拒**。
- `capabilities/default.json`：向窗口 `main` 授予 `core:default` 与恰好已注册命令的授权（生成器自有的文件每次按已注册命令重生成）。授权标识由 tauri-build 从命令名派生，`_`→`-`（`list_notes`→`allow-list-notes`；标识符不允许下划线）。用户手写的 capability 保留原内容，只追加缺失授权。
- 后端 crate 缺失而 `commands.rs` 存在时接线拒绝（`tauri.shell.backend-missing`），不产出编不过的壳。

### 验证入口

- 显式构建车道 `cargo run -p auto-ui-tools --features ace-vue --example plan1073_tauri_build`：生成→安装→`tauri init`→接线→`vite build`→内嵌 dist→`cargo build`，产出 `app-allowed.exe`、撤权变体 `app-denied.exe` 与来源 `stamp.json`。日用测试不触发编译。
- 真实窗口档 `AUTO_UI_TAURI_E2E=1 cargo test -p auto-ui-tools --features ace-vue --test plan1073_tauri_window -- --test-threads=1`：invoke 形状、Channel 事件、撤权拒绝、WM_CLOSE 关闭与重开、lane 前端存活，以及 **V-TS-CONSUMER-UI 的 Tauri 格**（生成界面 handler 点击 → 生成客户端 `await add_note(…)` → 页面显示后端返回记录；负控=撤掉该命令授权后同一点击不产生记录）。预备缺失或陈旧为具名失败。门控未设时不执行（条件排除，不充 PASS）。

### 边界

- ACE Vue lane **不派生**在 handler 内调用后端 API 的 body；此类 handler 由**受检旧道体承载**（具名诊断 `ace.vue-lane-carried`，逐名在案，不静默回落）：`use back.api: …` 的契约函数调用与 Http 效应族同等视为承载的有效原因，承载体经旧道基稿发射 `import { … } from '@/lib/api'` 与 `await …`。其它域外调用仍是具名缺席硬拒。handler body 的 **lane 原生派生**（而非旧道承载）仍归 1072 `#6p` 残余（债务 D-1073-01）。
- 后端函数体沿既有 a2r 转译道；多文件 ACE A2R 后端闭包归 PLAN-1074，983 的 ACE A2R 腿未接入本面。
- `tauri dev` 的开发服务器支路（`beforeDevCommand` 启动 Vite、`devUrl`）由终审一次性实跑成立，无永久用例。
- 契约调用承载只服务**无 store 单元**的前端源。含单元 use（`use <unit>: <Store>`）或包面 use 的源在文件级再加 `use back.api: …` 时，由包面生成器具名拒绝（`ace.vue-lane-error: 包面 SFC 生成失败 …`），而不是逐 handler 缺席——债务 D-1073-08。
- 模块形态 `use back.api`（无符号清单）+ `api.<fn>(…)` 不进承载判定（具名缺席）——承载只认 `use back.api: <符号清单>` 形态。
- 存在同名文件级 `fn` 时该名字不参与承载：该文件中的调用保持具名缺席（fail-closed，不静默改调客户端，也不用本地函数顶替）。
- 用户自写的 `src-tauri/build.rs` 会被生成的 AppManifest 版本覆盖（capability 则是合并）。

## 15. UI-W3-A2R 接收（PLAN-1074，2026-12-01）

### 收据

- **ID**：`UI-W3-A2R`；生产者 PLAN-1074（auto-lang `plan-1074-dev` + auto-ui `plan-1074-dev`）；消费者 [982](../../plans/982-ace-m2-man-gen.md)（Iced CLI 联验）、[985](../../plans/985-ace-m2-certification.md)（B 最终门）、[1068](../../plans/1068-ace-m2b-three-backend-parity-and-aac-proof.md)（三端证据）。
- **落地**：auto-lang master `d538a06b66`（`--no-ff` 合入 `plan-1074-dev`）、auto-ui master `95b5dd93`（同分支）。
- **分母**：**82 = 80 通 ＋ 2 转出**。分母取 1097 `UI-W2-AC` 的 82 通（15 示例 ＋ 67 Widgets）；[2026-12-01 用户裁定](../../plans/archive/1172-ac-host-stateful-services.md) 将 `012-clock`（`auto.widget.storage.get.v1` 宿主 storage）与 `013-todo`（`ace.desktop.todo-binding` 本地 Todo 服务）转出到 **PLAN-1172 线**，二者不充 PASS。
- **覆盖**：示例 **13/15**：001/002/004/006/007/008/009/010/011/014/016/024/038；Widgets **67/67**（`code-editor` 属 W2 转出、`treeview`/`filetree` 属 W2 合同排除，不计 W3 分母）。
- **平台**：Windows x64；真 Iced 窗口；`AUTO_UI_ENGINE=a2r`。

### 接口与身份

- 生成物：`a2r.mod/1` cdylib（`a2r.init/seed/call.<ord>/text.<ord>/cell.<ord>/str.<ord>`），receipt 绑定 source SHA-256、module SHA-256、entry/cell 表；`ace-a2x-rust::module` 由事件程序 `CheckedModule` 经 `SemanticView` 降低，list 走 collections lane，scalar/str cell 由模块 static 派生。
- 构建道：`cargo run -p auto-ui-runtime --features ace-bridge --example ace_a2r_module_build`（写 `target/ace-a2r-mod/`，真 rustc cdylib）；日用测试只消费已发布 pair。
- 宿主：`AceA2rGuestEngine`（每实例一份 DLL 副本、init/seed/handler、cell/str 读回、`guest_dispatches`）；`AUTO_UI_ENGINE=a2r` 或 `NodeDesktopBridge::load_a2r` / `load_package`；package 页保留 package 引擎作整页 view/text 投影，A2R 作为 `a2r_overlay` 接管 state/handlers（evidence `engine=a2r`）。

### 证据（本地 plan-artifacts，merge 后折叠删除，哈希留此）

- 页级台账（**master 合并树实跑**）：示例 `master-sweep-windows.json` sha256 `1e2ad70d1946a17eb1a7d3951c84876503f203eb190bfb196a184c77c35617f1`（13/13 通）；Widgets `master-widgets-windows.json` sha256 `b2aaadd97b2ff22086cb99684a74c6926f64f67e5f9235846846eb37c578f94a`（67 通 / 3 load_fail＝转出或排除）。每页 `engine=a2r`、`frames_rendered>=2`、`errors=[]`。
- A2R 派发代表页：002（5 次 Inc/Reset/Toggle/Solarized）、`alertdialog`（openDialog/cancelAction，toast 状态）、`combobox`（PickVue/PickReact）、`datatable`（toggleSort*）、`sidebar`（AddProject/MessageMore）；counter/theme-counter fixture 各 2–3 次。证据 `w3-interact-*.json`（sha256 见下）与 `a2r-window-00{1,2}.json`。
- 生命周期：002 `close → reopen` 得 gen1 closed / gen2 closed，`late_dropped=0`，状态跨代可见（`w3-lifecycle-002.json` sha256 `f370061d014310bef22421143c9025df27b38ac60bd4119186f79687549e300f`）。
- 交互证据哈希：alertdialog `1b94d559…`、combobox `f390c621…`、datatable `9bcec3f9…`、sidebar `0b8eafc9…`。
- 错误面：模块 receipt/source 不符 `a2r.module.mismatch` 在 UI 效果前拒（宿主用例 `a2r_node_desktop_refuses_a_module_its_receipt_does_not_describe`）。
- 语言收据：`cargo t case-a2r-language-parity ace-a2x` 两替 PASS（parity 2009 = 533 PASS / 447 SKIP / 1029 NOT_RUN；ace-a2x 421/421, 9 skipped），master run `run-krppa89s`。SKIP/NOT_RUN 相对 1168 归档的 73 行分类漂移见 PLAN-1074 §9，T-04 复核保留。
- 门禁：`ace-a2x-rust` 全量 PASS；`ace-syntax-grammar` 56/56；A2R 宿主日用例 5/5；包 lane 显式用例 PASS。

### 具名边界（不充 PASS）

- **隐藏记录 free 兜底**（**已由 PLAN-1192 关闭**）：原未解析 `T<id>` 的 free 泛型 no-op 兜底已移除，现由 `a2x_coll_dyn_free` 实名释放 `Object`/`Dyn`（含 owned `Str` 与唯一持有的 `List`/`Object`），未解析 `a2x_coll_free_T*` 在模块构建期以 `a2r.module.unresolved-free` 失败关闭。
- **package 视图由宿主承载（`D-1074-02` 已按对称口径裁定关闭，2026-12-03 PLAN-1068）**：`a2r_overlay` 保留 package 引擎的整页 view/text/list 投影，A2R 负责 state/handlers（PLAN-1192 已交 `038-minesweeper` A2R 真窗 `engine=a2r`/`frames_rendered=42`/`elements=175`/`states=17`/`dispatch_log=2` 实证）。2026-12-03 用户裁定：接受 `a2r_overlay` 对称口径（与 AC `D-1097-05` 一致）满足 W3 静态/标量页 required；仅在 A2R handler 改写列表/记录且视图依赖读回时另立状态读回项，不再据此阻塞 W3/1068。
- **交互覆盖为代表性**：80 页均有真窗帧/零错误；A2R 派发只在上述 5–7 页实证，其余页未逐页注入交互。W2 的逐页交互分母不自动继承到 W3。
- **982 CLI 联验**：W3 交生成/宿主/证据；`auto gen/build/run` 的公开 CLI 联合结果仍归 982（其 Iced 工程验收以本收据来源为准）。

### 2026-12-06 PLAN-1249 桌面 A2R 模块车道修复

- **落地提交**：`auto-lang master @ a01d7ae5fe8287354130489569bb41d40679ec51`、`auto-ui master @ deb0d921649657288cf9021c682e7d3d3b47ebf4`（承接 [PLAN-1249](../../plans/archive/1249-ace-a2r-desktop-module-lane.md)，解除 `D-984-08`）。
- **记录/文本 A2R 车道（`ace-a2x-core` / `ace-a2x-rust`）**：
  - `semantic_view.rs` 在 `TextRecord` 域准入单位效果 `Stmt::Eval`，新增 `has_text_scan()` 标识；
  - `lower.rs` 新增 `#[inline(never)]` 冷函数 `lower_eval_stmt`（显式拒绝丢弃 `StrOwned`/`Record`/`List`/`Variant` 拥有值）与 `lower_text_scan_call`（`__ace_text_find` 等文本查找族）；
  - `rt.rs` / `module.rs` / `provider.rs` 按需追加 `RT_TEXT_SCAN` 运行时助手（仅在 `has_text_scan()` 为真时追加，其余产物字节不变）。
- **模块缓存身份（`auto-ui-runtime/src/ui/ace_a2r_guest.rs`）**：`AceA2rGuestEngine::package_stem()` 将包图 SHA-256 前 16 位十六进制摘要并入模块 stem（`load_package` 与 `build_package_module` 共用），避免同名 `app::app` 入口互相覆盖或误拒。
- **验证门**：`cargo t ace-a2x` PASS（`run-9_m8h_bc`）；`ace-a2x-core` + `ace-a2x-rust` 55/56 PASS（唯一红 `p11_depth_budget_named_rejection` 经主干基线对照同为默认 `nextest` 栈深基线红）；`auto-ui-runtime` 4/4 PASS（3.12s）。

### 2026-12-07 PLAN-1275 Windows 默认 Vue/Iced/Tool ACE 切换与旧 UI 入口退役（`SD-UI`）

- **落地提交**：`auto-ui master @ c5f66863ce20dba767ba88ae5870fda1975889ea`、`auto-man master @ 5ad481d6b5e4e6ebabaf183202e6b40bfa3f4168`、`auto-os main @ 4abef0ad12a426fbf9a2aeba03a7a3287b13c3dc`（承接 [PLAN-1275](../../plans/archive/1275-windows-ace-ui-vue-retirement.md) r4）。
- **Windows 默认 ACE 车道（无需用户环境变量开关）**：
  - `auto-man` `propagate_candidate_ui_lane` / `rebuild_front_file`：在 `cfg!(windows)` 下默认向 `auto-ui-tool` 传播 `AUTO_UI_ACE_VUE=1`（Vue）与 `AUTO_UI_ENGINE=a2r`（Iced），并默认走 ACE watch fastpath。
  - `auto-ui-tools/src/vue.rs` (`ace_front` / `ace_vue_sfcs`)：在 `AUTO_UI_ACE_VUE` 缺省时按 `cfg!(windows)` 默认启用 ACE A2TS；修复 `lane_list_spelling` 对 `var x []str = List<Str>.new()` 还原为 `[]`（不再误写出 `= []Str = []`）。
- **Windows 退役入口具名拒绝（零静默回退）**：
  - `AUTO_UI_ACE_VUE=0|false|no|legacy|vm` → `ace.vue/legacy-retired`；
  - `AUTO_ACE_CANDIDATE=0|false|no|legacy|vm` → `ace.engine/legacy-retired`；未知值 → `ace.engine/unknown-engine`；
  - `-r vm` / `render: "vm"` / `auto_ui_runtime::run_file_dynamic_ui`（裸 UI 脚本） → `ace.ui/vm-retired`；
  - `auto-ui-tool --internal-vm-exec` 未设 `AUTO_UI_ENGINE=ace|a2r|ac` → `ace.ui/vm-retired`；`--internal-vm-http-server` → `ace.ui/vm-http-retired`；
  - `AUTO_BACKEND_IMPL=vm` / split-mode VM HTTP / `desktop_backends` `managed_process()` 与 `profile == "vm"` → `ace.backend/vm-retired`。
- **实测范围与诚实边界**：
  - `auto-ui`：`plan1072_vue_web` 8/8、`plan1073_tauri_wiring -- --test-threads=1` 3/3、`plan124_ace_vue_routes` 3/3、`plan1275_windows_ui_retirement` 2/2、`plan980_010_form_short` 1/1、`web_consumers` 1/1 PASS；`plan980_ace_vue_tool_wiring` 在步骤 `⑨c` 因外部仓 `auto-notes/src/front/components/fp_editor.at`（`notes-008` `08bec1b`/`d8a8c29` 新增 `.TogglePreview`）未在 ACE Vue lane 支持而失败（步骤 `①`–`⑨b` PASS）。
  - `auto-man`：`plan005_av_ui_cli -- --test-threads=1` 11/11、`plan982_default_switch_cli` 5/5、`plan982_iced_ui_cli` 4/4、`plan982_vue_ui_cli` 4/4、`plan982_ace_watch_fastpath p982_watch_never_spawns_cargo_or_rustc` 1/1 PASS。
  - `auto-os`：`test_vue_desktop_track.py` 4/4 PASS（`64.638s`；`038-minesweeper` 经 `desktop.ps1 -Track vue` 无环境变量开关产出含 `a2x_rt` 的 `App.vue` 与 `a2x_rt.mjs`，`AUTO_UI_ACE_VUE=0` 具名拒绝）。尚未迁至 ACE Vue lane 的应用（如 `011-calculator`、`012-clock`）在 Windows 默认下诚实拒绝 `ace.vue-lane-unsupported`，不静默回退旧 Vue。
  - **交接 `PLAN-1277`**：`auto-ui-runtime`（含 `back_proxy` split AV）与 `auto-lang-core/src/{vm,trans,interpreter}` 整库退役替换按 r4 用户裁定留待在途计划合入后由 [PLAN-1277](../../plans/1277-ace-age-experimental-promotion.md) 执行。

### 2026-12-10 PLAN-1321 · 受检桌面包的 A2R HTTP JSON 点击

受检的 Windows ACE/A2R 桌面包通过 `a2r.http.bind.v1` 调用共享 provider。merged 使用包内受检后端，split 使用该包身份的回环代理。GET JSON 降为动态值，POST JSON 的返回文本由 `a2x` 生成代码消费。未装配后端的 scoped 请求具名失败。

启用受检 HTTP 的包，其当前帧中有效、非宿主保留的根控件激活事件，在对应 Rust handler 存在时由 A2R guest 执行。受检视图从 handler 实际改变的标量重新投影。过期帧、禁用/未知目标、宿主保留消息与在途检查保留原拒绝语义。Windows 实窗在 merged/split 均验证 GET、POST、Unicode 状态和实际 Rust 派发。AutoEdit 完整宿主能力和发行 App 业务分别由 1323/1324 验收。

### 2026-12-10 PLAN-1322 · 受检动态列表的 A2R 读取与保存

受检桌面包中的 `DynCast` 把动态列表物化到声明的 `List<T>`，按原顺序检查元素，支持嵌套列表及对象元素。装箱以借用方式读取列表，保留原列表和可继续使用的别名。遇到错误的源类型或元素类型时传播 `DynType`，回收已转换前缀，保持源值与已发布视图。实际 Windows merged 窗口覆盖 Unicode、嵌套列表、别名以及两种错误回滚。

独立标量包入口略过无调用、闭包、回调或全局初始化引用的绑定器生成视图。独立入口或其他函数仍可引用这些视图，受检桌面整模块仍按原合约生成。Web Rust 生成器可为下游 Cargo 工程生成 `a2r_std` 运行时路径，编译器自身的依赖和源码标识符边界仍独立检查。

AutoEdit 的文件树越过动态列表恢复及再次装箱后进入宿主原语阶段。编辑器和控制台的宿主接线及发行 App 实际入口验收分别由 1323 和 1324 负责。

### 2026-12-10 PLAN-1326 · 受检 A2R 桌面事件里的动态显示

受检 A2R 桌面事件中的 `TextDisplay` 按值表示选择显示助手。动态值借用 `A2xDyn` 调用 `a2x_str_display_dyn`，列表元素已有的借用可以直接传递。静态 `i32` 继续走整数助手，显示沿用现有动态格式规则和模块 ABI。

Windows 应用定向复验见 [PLAN-1326 交付记录](../../plans/reports/1326-delivery.md)。

### 2026-12-10 PLAN-1323 · 受检 A2R 桌面编辑器宿主

受检的 A2R 桌面事件模块通过 `a2r.widget.bind.v1` 绑定共享 widget 宿主。编译器按 `WidgetHostOp` 核对声明的 `widget.editor/1` 或 `widget.host/1` 能力，宿主按同一目录验证参数和结果。编辑器文本以同步 UTF-8 传入，返回字节由调用方复制并持有。控制台及编辑器操作通过 AV 共享分发器交给 AutoUI provider。桌面包的有符号 64 位模型状态以 `i64` 播种和读回。

### 2026-12-11 PLAN-1327 · A2R 具名记录与宽事件

受检事件将具名记录按已核对的字段布局装箱为动态对象。嵌套记录和列表按同一规则转换，源记录仍可使用。动态值恢复到具名记录时校验字段类型，嵌套处理沿用动态值深度上限和现有集合错误。事件模块的具名记录 seed 使用 UTF-8 JSON 指针与长度。记录负载通过校验后才写入模型，错误负载返回失败。既有标量和文本 seed 保持原调用载体。

普通 handler 的签名最多六个调用字时使用 `a2r.call.<ordinal>.v1`，较宽签名使用 `a2r.call.<ordinal>.frame.v1`，传入调用字数组与长度。宿主按元数据区分文本的指针和长度、标量及浮点位表示，拒绝参数数量不匹配的调用。[Wave 2 场景消息](age-w2-ac-a2r-parity.md) 使用其专用的 `a2r.w2.call.<ordinal>.v1`。

### 2026-12-11 PLAN-1327 · merged AV 后端兼容操作

受检后端的 `json.type_of`、`json.get`、`json.get_at`、`json.len` 走现有 JSON 能力与受检文本签名。`get` 与 `get_at` 返回 JSON 片段文本，缺失值返回 `null`。后端可经桌面宿主写文件和访问环境。已接入的 HTTP GET、POST、PUT、DELETE 回传状态和正文；网络及系统操作可挂起，结果通过当前后端请求的 worker 恢复。

### 2026-12-12 PLAN-1328 · A2R 桌面事件模块冷启动

在使用标准库运行时的桌面事件模块上，传播到调用者的错误交由 Rust 释放当前作用域仍拥有的值。移入记录的字段随记录释放。显式块退出、替换、已捕获错误和冻结集合文件集仍按各自的受检释放路径执行，未知清理 helper 维持具名拒绝。

受检 AGE 包支持逗号分隔的记录字段声明。

### PLAN-1324 · Windows 产品与独立包恢复

受检应用导入的 store 命令由所属会话执行。013 Rust 交付包的输入与提交必须作用于同一份任务状态。新增后勾选的任务应在 Completed 可见。恢复判据见 [RC-UI-01](../../plans/reports/split-refactor-recovery-objects.md#rc-ui-01ui独立交付包)。内存示例不承担跨进程数据库持久化。

AV 宿主处理同时含普通 API 和流声明的模块时，对已判定为流的返回类型识别脱糖后的 Future 包装，隔离流声明后执行普通路由。流入口仍受原能力门约束。设置应用须核对实际注册的模块集、分组计数和写后重开，分别验证 DLL 和回环后端。AutoEdit 的 AV 与 A2R 分别验证 merged 和 split 的编辑、保存与重开。

[Windows 验收](../../plans/archive/1324-m2-windows-app-acceptance.md) 以 v12 和逐项标识的修复增量交接。其他组合仅在输入和判据一致时复用该证据。

### 2026-12-13 PLAN-1350 · 受检 Vue 组件的本地 Web 函数调用

Vue/JS 组件页经 `use.web <fn>[, <fn>] from "<path>"` 导入本地 Web 端口的函数。该形只在 AGE 包面（`age-package`）解析，记为包侧事实（名字与所写路径），不是普通模块导入；既有的组件形 `use.web component <Name> from "<path>"` 不变。AutoUI 负责解析应用范围内的导入、选择 `.web.at`、生成 ES import 与资源清单；AutoLang 只检查绑定、参数、结果与等待关系。

**宿主绑定。** 消费方经 `compile_age_package_widget_runtime_web` 或 `compile_age_package_widget_runtime_lazy_web` 传入 `AgeWebImports`，对每个（导入模块全键， 所写路径， 名字）给一条裁定：

| 裁定 | 含义 | 检查 |
|---|---|---|
| `Local { module }` | 同一包闭包内另一模块的同步 Auto 函数 | 按普通模块导入检查（目标须有该 `pub fn`） |
| `Host { export_module, export_name, params, result, asynchronous }` | Web 导出；形参与结果取 `str`/`bool`/`int` | 每个调用点按声明签名核对 |
| `Unresolved { reason }` | 宿主找到了导出但无法声明签名 | 具名拒 |

`params` 为调用序的（名字， 类型）；`asynchronous` 表示导出返回 Promise。既有入口（无宿主作用域）对 `use.web` 具名拒 `source.use-web.target`，普通 Auto 模块与其他目标语义不变。

**调用检查。** 实参个数或类型不符、具名实参均为 `source.use-web.argument`，位置是整个调用表达式；被拒的调用仍带声明结果类型，一次错误只报一条。异步导出的类型是 `~T`：必须在调用处 `.wait`（丢弃未等、在同步导出或本地 Auto 函数上加 `.wait` 都是既有的 `source.age.await`）。同步导出与本地 Auto 函数直接返回值。

| 诊断 | 触发 |
|---|---|
| `source.use-web.target` | 编译没有宿主作用域（非 Web 目标） |
| `source.use-web.unbound` | 宿主没有为该（模块， 路径， 名字）给裁定 |
| `source.use-web.module` / `source.use-web.export` | `Local` 指向的模块不在闭包 / 该模块没有此 `pub fn` |
| `source.use-web.duplicate` / `source.use-web.conflict` | 名字与本模块声明或导入重名 / 同名绑定了两个不同路径 |
| `source.use-web.signature` | `Unresolved` |
| `source.use-web.syntax` | 路径为空或含引号、控制字符 |
| `source.use-web.argument` | 实参个数、类型或具名实参 |

包模块仍不得携带 `use.rs`/`use.c`（`source.use-rs.surface` 不变）。

**目标隔离。** Web 调用在 HIR 中是内在符号：同步 `auto.web.call.v1/<身份>`，异步 `auto.web.await.v1/<身份>`；身份取自（导出模块， 导出名， 签名）的摘要。只有受检 JS 组件片段通道（`emit_widget_function_body_fragment`）发射它，其它 A2X 目标不发射该调用：TS 的非组件宿主、非 JS 通道具名拒；A2R 侧同一受检包在降级器拒绝（`call target def #N is not an admitted function`），这一条只有代码路径保证，没有测试。

**挂起。** 异步 Web 调用与 HTTP 操作共用挂起事实 `age_http_suspends`：经受检 helper 传递，挂起函数不得用作回调或闭包。宿主把挂起函数发射为生成器。

**JS 协议。** 运行期提供 `a2x_web_call(symbol, args)`：宿主在 `globalThis.__a2xWebImports[symbol]` 登记导出。实参按源序各求值一次，文本以 `a2x_str_utf8` 传为 JS 字符串，布尔、整数原样。同步调用返回值直接转回（文本为 owned、`Boolean`、`| 0`）。异步调用发射为 `a2x_web_take((yield a2x_web_settle(a2x_web_call(…))))`：驱动对生成器交出的 Promise 只需 `await` 后送回 `{ ok, value }` 或 `{ ok, error }`；导出拒绝由运行期转成 `A2xTrap('Internal', 'web call rejected: …')`，不被语言层 `try` 吞掉；未绑定的导入是 `A2xTrap('Internal', 'web import … is not bound by the widget host')`。实例销毁后驱动不得再恢复其生成器，迟到回包因此不会改变任何实例。

**身份与事实。** 绑定内容进入 `input_hash`（签名、导出身份、同步/异步、裁定的任何变化都是新输入），`web_imports_digest` 给出其摘要。编译结果的 `web_calls: Vec<AgeWebCallFact>`（`symbol`、`module`、`local`、`path`、`host`）列出每个宿主绑定的 Web 导入（不论源里是否调用，各一条），宿主据此生成 ES import。

**边界。** 取值集闭合为 `str`/`bool`/`int`；不开放对象、列表、通用脚本、动态执行、任意网络模块或原生 FFI。同一 handler 经多个派生函数检查，同一源位置的同一拒绝只报一次。验证见 `crates/core/tests/cases/plan1350_web_bindings.rs`（真实包入口的正反例与身份）与 `crates/a2x-ts/tests/ts_web_calls.rs`（Node 真实执行，含调用序、拒绝、双实例交错与迟到回包）。
