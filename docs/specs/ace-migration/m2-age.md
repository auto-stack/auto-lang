# ace-migration: m2-age — AGE Node 作者语言的 ACE 接入（view-if / on-if 组件面已验切片）

> Status: **view-if 刀已验**（PLAN-981 r19→r20，2026-11-19；文法/投影由 PLAN-980
> view-if 刀 `d69f29f91` 先落主、981 第二片 `386d6c748`+复审修复 `ac1ae182c` 收口
> 观察面；work→独立复审（fresh 子代理两轮，F-1 修复闭环）→phase fold 收据见计划
> §9）。**on-if 组件面刀已验**（PLAN-981 r21，2026-11-19；§4）。本文件是
> PLAN-981 frontmatter 声明的规范落点（`new_spec_components`），
> 随各批 phase 递增；**只写已验行为与接口**。
> 已交付：AGE `view` 条件节点（裸 `if`/`if-else`/`else if` 链）两面文法与
> 投影、描述面 `cond_spans` 事实、AV 平铺文本观察入口的 fail-closed 具名拒；
> 组件事件体（`on`）hook-local `let`/`if-else` 两面同开+执行真值（§4）。
> 未交付（保持显名）：view 条件**渲染语义**（分支选择真值——消费车道 owner）；
> 其余十批（SOURCE/SESSION/LANGUAGE/PROOF/CONTENT/RUST2D/RUST3D/FUSION/AUDIT）
> 见 [PLAN-981](../../plans/981-ace-m2-age.md) §5–§8。
> 来源：PLAN-981 §9 r19/r20/r21/复审收据；PLAN-980 §9 view-if/on-if/lambda-if
> 刀收据（文法/投影/九消费者/grammar-id 重基线/lane 结构化）。

## 1. view 条件节点：文法、投影与正式 grammar id

文法（`experimental/ace/grammars/auto-source.at`，两面 **age-component +
age-package**；`d69f29f91` 落定）：`age-view-item` 增条件臂——`age-view-if`
（`if <cond> { items } [else …]`，then 体走子规则 field 定位）+ `age-view-else`
（双 alt：块形 / else-if 链形——内层完整 `age-view-if` 自带 else，链任意长）。
分支体仍是 `age-view-item` 面（元素/文本/属性行/嵌套条件）。**age-h0 面无此规则**
（profiles 仅两面）——H0 view 内 `if` 在解析即拒，H0 观察面物理上收不到含条件
view 的描述（观察门不可达的文法根据）。

**正式 grammar id**（`plan981_grammar_scope.rs` 逐行冻结，13 邻居逐字节不变由
该测试自证）：age-component `620a0f73…`、age-package `30834de6…`（前值
`8292feae…`/`c0e635d2…`；981 r19 的 `b0ae9d90…/ecc64b8e…` 线被主线取代，不作数）。

投影（`ComponentViewItem::Cond(ComponentViewCond)`）：

| 字段 | 事实 |
|---|---|
| `cond: Expr` | 作者源形条件表达式（原源 span） |
| `then_items` / `else_items` | 分支子树（源序）；**else-if 链 = else_items 内单个嵌套 Cond**（内层自带 span） |
| `span: Span` | 整个条件节点，锚定作者 `if` 关键字语句（复审用例逐偏移断言） |

**两支文本叶平铺进 `view.texts`**（主线设计，保持）：分支叶与顶层叶同入绑定验证
通道——编译/绑定检查对含条件 view 的源**保持通过**（分支叶引用未声明名在编译处
红，见 `plan981_view_if.rs` bad/ok 对照）；平铺序不承载条件可见性（见 §3 观察门）。

## 2. 描述面条件事实：`cond_spans`

`ComponentViewOut.cond_spans`（组件面描述）与 `AgePackageComponent.cond_spans`
（包面描述）：view 内**全部**条件项的原源 span，**树序全量**——else-if 链每层、
元素内嵌套、命名 view 内的条件各一项；`cond_spans[0]` = 作者最前 `if`（观察门
诊断锚点）。收集助手 `collect_view_cond_spans` / `ComponentView::all_cond_spans`
（core `age_component.rs`）；结构体字段由编译强制全初始化（无静默缺席构造点）。
未知构造不静默丢：IF-981-FIELDS 同纪律的字段级普查行
`ComponentFieldVocab::view_conditional`（每嵌套层一行，span 锚各自 `if`）。

## 3. AV 平铺文本观察入口的 fail-closed 具名拒

**规则**：实际消费平铺文本的观察入口见 `cond_spans` 非空 → 具名拒
`source.age.view-conditional`，消息携带作者最前 `if` 字节偏移（`@<start>..`）
——否则两支会被当作**同时可见**。封闭面（复审独立枚举，恰 4 个，av crate 内
共用 `view_cond_observation_gate` 助手 + `view_conditional_observation_diag`）：

| 入口 | 消费面 |
|---|---|
| `observe_component_texts` | 静态 `view.texts` |
| `observe_compiled`（`observe_component`/`observing`/`with_initials` 暖路径） | 场景 `instance_texts` |
| `observe_age_package` | 包面平铺文本行 |
| `observe_component_states_and_texts` | NATIVE 免驱动双观察的 **texts 半边**（states 半边不消费平铺文本，不受影响；复审 F-1 补口） |

**不设门的面**（合同不变）：`compile_component_scenario_states`（states-only/SFC
车道——不遍历 view 项，980 fp_editor 翻转走的车道）；`observe_component_states`
（纯状态面）；`observe_age_h0`（文法不可达，§1）。auto-ui 消费者：桌面/native
装载点经 `view_contains_cond` 先拒（`ace_native.rs`/`ace_node_desktop.rs`）；SFC
模板从树发 v-if（不经观察面）；包桥 `.ok()?` 一致降级。

**撤门条件**：某车道定义了条件可见性观察语义（分支选择真值）后，撤该入口的
门并以真值用例顶替（owner：980 消费车道批 / 981 后续批）；撤门前该入口的
fail-closed 是正确行为，不是缺陷。

**永久用例**：core `plan981_view_if.rs`（5：states-only 可用、`cond_spans`
树序+逐偏移锚定、绑定 bad/ok 对照、包描述事实、普通 view 负控）；
av `plan981_view_if_av.rs`（5：四入口拒收+锚偏移、initials 道 texts 半边负控）
+ 980 侧 `plan980_view_if.rs`（4：形状/平铺/负控/深嵌可判）。判别力经复审变异
自证（拆门/吞门→用例红；diag span 归零→锚定断言红）。

## 4. 组件事件体 hook-local `let`/`if-else`：两面同开与执行真值（on-if 组件面刀）

文法（r21 起，两面 age-component + age-package）：`age-on-let`/`age-on-if`/
`age-on-else` 与 `age-on-stmt` 双臂**去 age-package 门**（G2 时组件面裁剪不含
两臂的旧合同被本刀取代——组件面 let/if 消费已由共享链交付）。三处语句面：

| 语句面 | 规则 | 内容 |
|---|---|---|
| 直接形 `on <Msg> { … }` 体 | `age-on-stmt` | 裸名赋值 + `let` + `if`（两面同开） |
| widget 形 handler 体 | `age-on-widget-stmt` | 点前缀赋值 + 调用（组件面）+ `let` + `if`（`age-on-if`）+ `age-view-if-stmt` 兜底臂（PEG 序后置——`age-on-if` 整体失败才命中，承载 980 的分支内调用形 foreign/链式作者面） |
| `if` 分支体 | `age-on-branch-stmt` | 裸名/点前缀赋值**两拼写并集** + `let` + 嵌套 `if` |

`age-on-else` 双 alt：块形 / **else-if 链形**（镜像 980 `age-view-if-else`——
链式作者面不因并集回归；投影 els = 单个嵌套 If，递归）。watch/lifecycle 等
`age-view-stmt` 其它消费体不动（view 面方言臂属 980 谱系）。

投影（`project.rs`）：`project_on_stmt_inner` 三处共用 helper（+点前缀臂走
`collect_view_stmt` 同一脱糖）；widget 形 `stmts` **源序**（let 先于 if 钉住）、
`assigns` = stmts **全深度收平**（`flat_handler_assigns` 两面共用，与 G2 直接形
同合同——分支赋值不消失、执行语义以 `stmts` 为准）。**assign-only 消费者见
Let/If 必须具名拒**（stmts 契约）：auto-ui 两处消费门已落——lane/components
通道**真复放**（`stmt_fragments_in` 根块 `hir::Stmt::If` 整语句发射，auto-ui
`56725cd5`）；`ace_package_sfc` 脚本重放**具名拒** `source.age.sfc-handler-stmt`
（auto-ui `7b8456e5`，永久负例在案）。执行/校验零第二求值器：G2 共享链
`hook_stmts_lower` 消费 stmts+形参。

**AV 执行真值**（`plan981_on_if_av.rs`，组件面首跑）：双派发分支选择（第二派发
else 赢、单派发 then 赢——两支同放/条件失效必红）；裸 if 假跳真跑；hook-local
let 驱动条件+体（三 Tick→4，第三次假条件保持）。**具名类型边界**：`str` 载荷与
字面量 `==`（借用 vs owned）是共享检查既有边界（980 已另落 AGE 旗控放行
`age_eq`——text 族入口严格保持拒，774 负控不破）。

**正式 grammar id**（第三次重基线，r21 并集后）：age-component `61799f12…`、
age-package `93cd6814…`（前值线：`620a0f73→e3859aed`（980 on-if，master 线）与
`620a0f73→ab4c2000`（981 分支线）在并集树双失真后实测重冻结；13 邻居逐字节
不变）。980 lambda-if 零文法改动（id 不随其漂移）。

**永久用例**：core `plan981_on_if_component.rs`（4：widget if/else 投影+参数+
两支平铺判别、裸 if 无 else、let 源序+不进平铺、无控制流负控）+ g2 翻正
（`p981_hook_let_and_if_open_on_both_faces`）；av `plan981_on_if_av.rs`（3 真值）。
980 侧配套：`plan980_on_if.rs`（4，含 else-if 链/分支调用 foreign/Str==str 放行）
+ `plan980_lambda_if.rs`（core 5+av 4，值函数道结构化——`Lambda.stmts` 接共享
`project_view_stmt_children`，本仓投影侧无第二分支语义）。

## 5. Gallery 公共 AV 会话与适用边界（PLAN-1075）

**多模块闭包会话**：Gallery 作者来源是 `use <id>: …` 模块集（如 g01 的
resources/shapes/main），经 `AgeSession::open_modules(modules, entry, …)` 以同一
受检前门开为 AV 会话（`experimental/age-ace-session/src/age_session_core.rs`，
bridge 与 driver 共同编译的唯一实现；出口 `app::<entry>`）。`update_module(id, src)`
同 PID 单模块热更新：未名模块具名拒；编译失败保留上一好代/账面/代数（坏编辑保旧）；
成功递增 body 代数、新值即时可见（进程内 AV 重编译，无 cargo/rustc）。变体入口
文件名带连字符（`v-color`/`main-alt`）不是合法模块 id——由接线适配层净化为下划线；
受检前门对连字符 id 具名拒 `module-identity`（净化是接线职责，不是语言放宽）。

**适用边界**：受检前门作者面为平面场景行（`shape2d`/3D 冻结叶/组件实例行；嵌套
`group2d` 与 `character2d`/`solid2d`/`player3d` 等元素种类不在其中）。56 个
Gallery generated 闭包（22 入口×47 变体）中 **6 个**过门开为 AV 会话：g01 全部
5 变体 + g02/main（静态 GLB）；其余 50 个具名 pending（45 嵌套语法 `expected fn,
found node`、5 元素种类 `scene-element`），其前门扩展归图形能力线（AutoUI
099–102 MAP/ASSET/PBR/CLIP 及后续场景扩展计划），非本面义务。混合场景/两游戏归
1099/1100/1101。

**永久 oracle**：auto-ui driver `tests/plan1075_gallery_av_session.rs`（8 用例：
g01 四行声明序/几何/材质/hidden、v-color/v-order/v-position/v-visible 变体事实、
g02 model3d 行+Model3D 资源+GLB 路径符号实参、坏编辑保旧/热更新恢复/Run-Stop
净零/PID 稳定、连字符 id 与未知入口负控）+ `tests/fixtures_plan1075/`（17 个 .at
逐字冻结自 age-examples `ea0fc59`，manifest 逐文件 SHA256）。会话面基线入口：
`authoring_session`/`mixed_regions_lifecycle_flow`/`s2_age_routing`/`authoring_storage`
（driver）与 bridge `s1/s3/s4`（live ACE）。

**SDK 身份**：driver `.sdk-source` = 冻结基座 681 文件 + overlay 1435 文件
@ auto-lang `0a167f611`（`prepare_sdk --from-snapshot` + `apply_overlay`，复用
受检前门不刷新 overlay）。原 M1 引擎/收据身份保持 age-examples `ea0fc59` 冻结
（`gallery.py validate --all` 12 IDs/22 subentries/6 locks；21/22 收据全绑
296/296 oracle）。

## AGE 视图标签与属性

`age-component` 和 `age-package` 的视图中，`divider` 和 `spacer` 支持裸标签、
体块和括号属性形。已有的 `sep` 也支持带体块或属性形。`outlet` 保留其裸标签及
既有属性形。未知裸标签继续在视图准入处报错。

视图属性中的 `for` 与 `to` 按键名投影，因而标签关联和导航目标保留原拼写及值。
`link` 支持原有路由形以及 `href` 属性形。上述词在其它语法位置的用途保持原合同。
两条前门共用语法，标准 AAC 文法数据以同一共享源生成。

带连字符的视图标签按完整的连续源码拼写投影，例如 `navigation-menu-link`。
连字符两侧紧贴名称，任何一段均可使用与语言关键字相同的拼写，例如
`nav-return-item` 或 `return-menu-item`。表达式中的 `a-b` 仍按减法解析。

## 6. 026 原样源双端写面（PLAN-113，2026-11-22）

用户 2026-11-22 授权计划内实现（106 B2 先例；写面 owner=本仓 AGE 组件/包面，
106/114 已归档无在途）。两面（age-component + age-package） enduring 行为：

- **组件面 CST**：「标量字段 + 行尾注释」后接裸 `List` 嵌套 children 记录
  列表的组合接纳（026 `dbNodesFull` 真语料首错；去注释/单 Lista 负正例在案）。
- **model `List` 裸写惰性化**：model 时点按元素记录型定型；显式 `List<T>`
  保持状态语义；view 迭代契约（p114 `ids`/`expanded`）保持；`[]T`/`[N]T`
  原合同不变。
- **记录元素 CtorNamed 改写**：异构记录字段过共享 resolver（object-elem
  消除）。
- **事件面**：handler 参数注解、`$event` 归一化（宿主占位具名）、注入
  helper 的 owned `Str` 形参。
- **包面补充**：widget lambda 与视图事件绑定引用未声明消息变体的合成
  （投影时按组件面同律）；legacy widget 回调 handler 体非纯透传时按参数
  拼写合成载荷槽（注解优先、缺省 `str`）；裸 `List` 参数默认与文字列表
  属性收**同质整数**元素（`pageSizes: List = [10, 25, 50]`），混合
  str/int 仍拒（p114 同质字面量契约不变）。
- **组件车道**：引用惰性列表的 handler fail-closed 跳过（检查函数 None +
  事件程序 retain；包面 p105 list-iteration pending surface 契约不变）；
  整模块投影 AGE 面 age_face 开（内联 helper fn 调用语句可过）。

**正式 grammar id**（PLAN-113 重基线后；`plan981_grammar_scope.rs` 逐行冻结，
13 邻居逐字节不变由该测试自证）：age-component `817d81cf…`、age-package
`2308100f…`（= 本计划 9bd00590… 叠加主线 106/107/114/123/1093/1095 后续刀后
的实测值；取值以该测试冻结行为准）。

**永久用例**：core `plan981_event_a`（p107_ legacy 回调/参数注解负正例）+
`plan981_grammar_scope`（id 冻结）；av `plan981_age_package_av`
（p107_/p114_/p981_ 包面消费面）；auto-ui 双端验收
`plan113_026_sqlite_bridge`（AV 真实库宿主桥，契约见
`auto-ui:docs/specs/runtime/ace-sqlite-host-bridge.md`）与
`plan113_026_vue_browser`（A2Vue lane 全链）。

**配套 additive 辅助**：`a2r_std::sqlite::clear_error()`（op 前清粘性
`LAST_ERROR`、op 后读——既有 op 成功不清错的 by-design 行为不变；宿主桥
per-op 诊断消费）。

## 7. 受检媒体组件的语法与投影（PLAN-117）

受检 AGE 组件表达式支持命名字段记录构造，条件和循环的块边界保持独立。顶层与结构化 handler 块共用列表赋值投影，记录字段表达式按目标列表的模型绑定。旧组件的惰性列表仍由视图数据投影消费。Rust 与 AAC 的 `LineText` 使用相同的 matcher tag，并优先匹配较长的字面运算符。行文本在关闭界符或换行时结束。语法标识以 `plan981_grammar_scope` 冻结值为准。

## 8. 混合 Showcase 的 AV 接管（PLAN-1099）

输入为 AGE 标准方言的**迁移**闭包（`fixtures_plan1099/{main,pair,dial}.at`，逐行映射 age-examples `ea0fc59` `showcases/ui-2d-3d/src/*`；原 054 源不在受检前门可达面）。已验：同一 node 三直属出口（`view`+`view-2d`+`view-3d`）的声明事实与静态场景值；原 Showcase 业务轨迹（Inc×2/Pick2/Pick3/Tick×3 ⇒ 2/2/20/5/3，Reset 归零）；同定义两实例 2:1 隔离；状态驱动的文本真值（`text label(count) {}`：`zero`→`many`）；指令形 `on <Msg> {…}` 与 `on Life.Start/Life.Tick {…}`；AV 会话的热更新同 PID、坏编辑保旧、未名模块具名拒；切断 `on Inc` 后定向派发被具名拒（`component-event`）且状态不推进。永久 oracle：`ace-av` `plan1099_mixed_showcase_av.rs`（7 例）与 driver `plan1099_mixed_showcase_av_session.rs`（3 例，SDK 身份 681@932ad487 + 1435@0a167f611）。

**具名未支持**：区域（内嵌 `view-2d/3d`、区域身份/挂载代次/输入路由/resize）——受检前门与 AV 描述面无 region 概念，需新能力计划（`D-1099-MIXED-AV-01`）；054 块形 `on { Life.* -> … }`、`var` 模型/冒号参数/具名文本叶/`translation`·`color`·`x/y/w/h` 词表（`D-1099-MIXED-AV-02`）；动态场景属性绑定（`D-1099-MIXED-AV-03`）；driver 冻结身份不发射包面 state 函数（`send/tick/observe/stop` 不可用），恢复需重冻 SDK 基座（`D-1099-MIXED-AV-04`，978/AG 线）。原入口 `verify.py` 按 PLAN-021 收据复用，未重造二进制身份；本交付不得读作混合 Showcase 的完整 AV 接管。

## 9. Launcher 使用的 AGE 包面语义（AutoUI PLAN-122）

- handler 支持无载荷早退。模块辅助函数可使用 `while`、`for … in`、`break` 和条件链。条件表达式只执行选中的值分支。行尾 `&&`、`||` 续写其右操作数，沿用短路与 `computed` 依赖检查。
- 受检包中的元素字段读取保留原列表。向匹配的记录形参传值和序列化记录元素按所需值复制。文本列表元素可物化为独立拥有的 `Str`，应用于返回与字符串调用。部件状态列表用于按值调用或条件值时复制快照。普通聚合代码使用既有的显式移动、投影与复制规则。
- JSON 序列化支持受检记录、列表和嵌套字段。`json.has_key` 区分缺席键与值 `null`。按名义字段构造时只读取实际分支选中的值，动态值按目标字段类型检查。受检组件属性按目标记录声明校验旧裸列表的对象项。该兼容入口给省略的文本、布尔和列表字段提供空文本、`false` 和空列表，已提供的字段仍按目标类型检查。组件属性也能按同名同类型字段接入调用方的推导记录列表。
- `for … key:` 在当前迭代作用域中检查键表达式。视图记录携带稳定键和事件的作用域。默认插槽中的控件由传入视图的组件提供值与事件。已声明的子组件事件可用 `onqueryChanged: .ParentMessage` 形式转发同型标量。裸消息引用也可将无载荷事件转发给无参父消息。显式 `$event` 绑定要求两端携带同型标量。原生输入事件可以在已检查的普通实参后传入末位文本 `$event`。
- `dialog` 的 `open` 和 `closeOnOutside` 作为布尔属性检查。`str.uuid()` 在受检 widget 执行中生成独立拥有的 UUID v4 字符串，AV 使用系统熵源，JavaScript 使用 Web Crypto。
- 旧 widget 的 handler 可将未被遮蔽的 `Env.track()` 读入字段或局部量。受检包读到 `ace`，不可达的 `vm` 和 `vue` 旧轨分支在检查前移除。可达分支继续接受同一宿主能力检查。

## 10. 023 RealWorld 的 Store 记录字段与多 Store（AutoUI PLAN-111）

原样 `examples/ui/023-realworld` 的两个 Store 带记录型字段，且 App 同时绑定两个 Store。受检模型与两端运行时按以下语义承接（PLAN-111，源零改动；023 冻结入口与逐文件哈希见该计划 §4/T-01）：

- **多 Store 绑定**：一个 AGE 单元可 `use` 多个 Store。`.store.<字段>` 按字段归属路由到唯一属主；`Store名.<字段>` 与 `Store名.<消息>()` 跨 Store 读写，未知字段或未限定的同名消息按具名诊断拒绝。Store 内读另一个 Store 时，被读 Store 按其依赖闭包一并绑定到宿主（未声明的依赖 Store 仍拒）。
- **必填记录字段**：`me User`、`viewed_profile User`、`current_article Article` 以作者写的记录字面量为初值，持有记录值、可整体替换。把可选记录结果（如 `get_article(slug)` 的 `?Article`）赋给它时，有值即替换、空值保留原值；与 `nil` 的比较沿用原 Vue 轨行为（字段恒非空，比较恒假），不要求取值前做存在性检查。
- **记录列表字段**：`articles []Article`、`comments []Comment` 沿用既有 `[]T` 语义（记录元素构造、整体替换、序列化与按值复制）。
- **未导入记录名**：Store 单元引用未 `use` 导入的类型名时，按同包唯一公开声明绑定；存在多个同名声明仍拒绝。
- **视图 `for` 的循环变量**：软关键字 `tag` 可作视图循环变量名与文本标签（`for tag in .tags { button tag { onclick: .SetTag(tag) } }`）。
- **值语义与借用**：记录是值——构造/赋值按值深拷贝（`Str` 字段独立，列表仍是共享集合）；view/handler 只读模型字段时是借用，不得落成 owned 临时量或在其收尾释放。两端共用同一描述面与此所有权约定（023 的 `me == nil` / `me.username` 是活语料）。
- **两端同源**：AV live runtime 与 A2Vue TS 宿主的 Store 值编解码据同一描述面生成，不各写一份布局。
- **永久用例**：`ace-core` `plan111_multi_store.rs`、`plan111_store_records.rs`、`plan111_view_loop_soft_keyword.rs`，AutoUI `plan111_package_text_input.rs`；原样 023 的 AV 装载/点击/详情/登录/关闭→重开证据在该计划 §9。

### AGE 包面数值与异步语法（PLAN-1134）

> 来源：PLAN-1134（2026-11-27 交付；工作树 auto-lang `plan-1134-dev` / auto-ui `plan-1134-dev`，复审见计划 §9）。只写已验行为与具名边界。

### AGE 包面数值与异步语法（PLAN-1134 已验）`。

### AGE 包面数值与异步语法（PLAN-1134 已验）

- **`.as(T)` 兼容别名**：AGE 包面的点后方法位接受关键字 `as`，解析结果与 `.to(T)` 相同
  （`BuiltinMethod::NumTo`），只对 AGE 包面/组件面子集生效；显式数值转换与既有 legacy 提升走
  同一条发射面（`legacy_numeric_casts` → auto-language 描述符），否则生成的 `expr.cast`
  无法重绑。隐式 float→int 收窄仍具名拒（`implicit-float-to-int-field`）。
- **store 体的数值提升**：legacy `widget` 跨度的 int↔float 隐式提升（`age_widget_numeric_cast`）
  扩到**同一包内 legacy 源**的 store 声明体（`numeric_promote_spans` 与 `legacy_age_widgets`
  分开承载；仅当包内含 legacy `widget` 时按**包级**扩到全部单元）。文本/所有权语义仍只看
  widget 跨度。非 legacy 包与组件面保持严格同型（负控：
  `p107_legacy_chart_coordinates_widen_integer_offsets_to_float`）。
- **`List<float>`/`List<f32>`**：`type-arg` 的 float/f32 臂增 `age-package`——产品预处理
  （`normalize_store_model`）把 `[]float` 改写成 `List<float>`，这是产品路径的真实形状。
- **`~T`/`.wait`**：AGE 两面（component/package）接受 `~T`/`Future<T>` 结果注解与 `.wait`
  后缀；包面 `ret-ty` 同开 `?T`（`~?T` 客户端）。`~T` 是文档类型（见 SD-01）。
- **grammar-id（重冻结）**：`age-package` `5554fc45…` → `22ac5ada…`（`.as` 别名 + `type-arg`
  float）→ `d49aca94bcb5d68a1470d12e0db02147cf2cecc7eb508412310ba31eaf3d975b`
  （`age-future-ty` 新规则 + `tilde` 词法）；`age-component` `43696578…` → `a87bf224…`（包面共用
  规则体重排）→ `bb7d07fb38eca3fe1bf20cbdbc23e3f88867cfccff830ab0773d73da5e4283a3`；
  `age-h0` 与 12 个非 AGE 邻居**逐字节不变**（`plan981_grammar_scope` 已按 975/981 先例重冻结）。


## 11. MIR 校验工作队列的防御界与冻结预算（PLAN-1154，2026-11-29）

- **防御性 visit 上界随槽位数缩放**：所有权分析与 init 分析的工作队列共用
  `defensive_visit_bound(blocks, slots) = blocks×(16×slots+16)+1024`（单调格下每槽位
  翻转常数次、每次变更沿 ≤2 个后继重播的推导；系数留 2× 余量）。旧 `blocks×16+1024`
  不随槽位缩放，对大槽位生成函数必误拒——031-paint 的 ColorPicker 隐藏 handler
  （261 blocks × 907 slots）实测单调收敛于 5984 visit（两次运行逐字节一致），旧界
  5200 必拒。该界只防实现 bug 死循环，**不是产品资源合同**。
- **冻结资源族不变**：`MAX_VERIFY_WORK_STEPS`（2M，每 visit 照查，真正的总量闸门）与
  `VerifyMemory`（每函数 16MiB 工作区）保持冻结——012 的 `d___age_ev_on_Tick`（~28MB）
  仍被具名拒（正常资源拒绝，fail-closed）。防御界放宽不改变任何冻结口径。


## 12. 029 原页的包控件条件属性值与验证预算分档（PLAN-1156，2026-11-29）

- **包控件属性的条件值**：`name: if cond { a } else { b }`（含 `else if` 链与嵌套的条件臂）
  在受检包面受理。静态与运行态两处共用 `conditional_entry_expr`，各臂展开成求值函数里
  逐臂 `return`，owned 类型逐臂克隆；求值函数不被当作绑定。缺 `else` 报
  `source.age.widget-prop-value`；`for` 循环内的条件值具名拒绝（同码，消息写明
  `inside a `for` loop`）。实证：029 的 `itemCount`/`itemOffset`（它的 `records` 是普通值）。
- **验证分析预算分档**：`verify_analysis_budget()` 以语义标记分档——AGE 组件面
  （`ac.age.elem-view.v1`）与 AGE 包面动态线（`av.shared-collection-args/1`，仅
  `lower_checked_age_package` 挂载）走 AGE 档 256 MiB；其余保持冻结的 16 MiB 基线档
  （负控 `baseline_tier_is_the_frozen_16_mib`）。两档数值未动。**范围须知**：AGE 包面动态线
  上的所有包 handler 都按 256 MiB 档估算，不只 029。
- **D-1135-11 的定因**：不是分析容量不够，是预算路由——同一批 029 handler 因动态包面不挂
  组件标记而落到基线档（实测 `runtime_handler_0_4`：2434 槽、462 块、约 33.7 MB）。
  路由修正后在 AGE 档内通过，`ownership.rs` 零改动。
- **D-1135-12 的定因**：包面记录字面量里的非 ASCII 文本本就通过；真因在 AutoUI 宿主 prep
  （见 m2-autoui 同日条目），语言面无改动。
- **已知限制**：widget 块内处理块语句里的语法错误（如记录字面量里残缺的列表）仍以包面的通用错误
  上报（`source.syntax: expected `fn`, found `widget``，跨度 1..7），不指出出错位置
  （`plan1156_age_029_checked_page` 如实断言此现状；登记为债务候选）。


## 13. Platformer 2D 的 AV 有界接管（PLAN-1100）

输入为 AGE 标准方言的**迁移**闭包（`av/tests/fixtures_plan1100/{main,hero,shard,crawler,gate,brink,resources,textkit}.at`，逐行映射 age-examples `ea0fc59` `games/platformer-2d/src/*`；`resources` 正文逐字等于原源，`textkit` 仅两个 `fn` 提升为 `pub fn`）。原源是 PLAN-032 `components2d` 方言（`model { var … }`、`components2d` 块、`character2d`/`solid2d`/`camera2d`、带载荷 `Life.Tick(dt)`、`input.snapshot`/`refs.*.move_and_slide`、`sfx.play`），受检前门整体具名拒；按用户裁定（DEC-1100-01，2026-11-29）以有界交付登记。

已验（AV 车道）：根回合状态机经块形 handler（`on { .Got(ph) -> {…} }`，载荷由 `SendArgs` 定向派发）——三枚 + `Reached(1)` ⇒ Won、未齐抵门不胜、`Perished` 仅在 Playing 态置 Failed、终局冻结、同定义实例隔离；HUD 文本随回合变化（`text hud_coins_glyphs(coins) {}`：`0`→`2`→`3`，相位 `Playing`/`Won`/`Failed`）；Hero 指令形 `on Life.Tick` 的跳闸（接地才起跳、空中无二跳）、朝向与姿态（输入快照字经模型字段 `snap` 的初值替代）；场景行冻结值（`shape2d quad` 七固体、实例坐标属性、Shard 圆 `diameter: 0.5`）。

**资源构造器**：`mesh2d.circle(d)` 的 `Mesh2D` 端口 record 取 `(d, d)`——圆的包围盒在 `w`/`h` 两字段上都是直径；形状身份仍由描述面的 `op`（`age.mesh2d.circle.v1`）承担。此前该构造器在 AV 车道被 `age-port.arity` 恒拒（1 个实参对 2 个端口字段）。

**具名未支持**（计划 §9 T-03 P-01..08）：位移/输入快照/物理跳/碰撞、巡逻与触敌、相机、音频 cue 与音画预算、`hud`/`atlas` 槽、触发与 `components2d` 块、终局 fresh Enter 新 Run——均需前门场景元素/服务扩展或宿主 typed op。含 `emit` 的 handler（Shard `Grab`、Gate `Touch`、Brink `Plummet`、Crawler `Wound`）在场景重放车道无宿主，定向派发具名拒 `source.age.component-unsupported`（不跑部分体、不丢通知），故一次性收集的状态轨迹与 relay 运行真值未交。driver 冻结 SDK 身份（overlay @ `0a167f611`）早于块形载荷 handler，该闭包不能开为 driver AV 会话（`D-1099-MIXED-AV-04` 同源）。原 `verify_game2d.py --controls` 验的是旧 VM 链，按 AG014/AG026 收据复用。

永久 oracle：`ace-av` `plan1100_platformer2d_av.rs`（11 例：声明事实与 17 资源、场景冻结值、胜路线、败线与终局冻结、HUD 文本、Hero 跳闸/姿态、Hero 朝向、三具名变异必红、原方言具名拒、Shard 实例隔离与派发拒、relay handler 派发拒）。**本交付不得读作完整 G2-01..09 的 AV 接管**。

## 14. Platformer 3D 的 AV 有界接管（PLAN-1101）

输入为 AGE 标准方言的**迁移**闭包（`av/tests/fixtures_plan1101/{main,player,coin,boundary,hudmap}.at`，逐行映射 age-examples `ea0fc59` `games/platformer-3d/src/*`；`hudmap` 仅两个 `fn` 提升为 `pub fn`，函数体逐字等于原源）。原源是 PLAN-035 `components-3d-audio-hud` 方言（`model { var … }`、`character3d`/`camera3d`/`objects3d`/`triggers`/`presentation3d` 块、带载荷 `Life.Tick(dt)`、`input.*`/`camera3d.*`/`refs.body.move3d|grounded|pose`、`events.*`、`spawn`/`bind`、`objects.despawn_batch`、`sfx.play`、`round.request`、`animated3d.glb`/`textured3d.glb`），受检前门整体具名拒；按有界交付登记——形态先由实施 agent 默认、后经用户裁定确认（计划 §10 DEC-1101-01 = A，2026-11-30；沿用 DEC-1100-01 先例）。

已验（AV 车道）：根回合状态机经块形 handler（`on { .Trigger(pr) -> {…} }`，`pr` 为原 `triggers {…}` 声明序，载荷由 `SendArgs` 定向派发）——三枚 + 抵终点 ⇒ Won、未齐/早到终点不胜、危险与两个坑 ⇒ Failed、终局后任何触发不改局（原 `if .status != 0 { return 0 }` 先于计数；门只认 Playing，不是「非 Won」）、命中标志随每次触发重置、同定义实例隔离；Coin `on Hit` 的 `alive` 标志；HUD 文本随回合变化（`text count_text(taken) {}` / `text status_text(status) {}`：`0/3`→`2/3`→`3/3`，`Playing`/`Won`/`Failed`）；Player 指令形 `on Life.Tick` 的纯逻辑面（跳闸、固定 `dt` 重力步、单轴 4 与对角 2.828、八向相机相对朝向、idle/walk/jump 的 clip 选择；输入/相机/接地服务结果以模型字段 `jump/mx/mz/cam_yaw/support` 的初值替代）；场景行冻结值（三平台 `cx/cz`、三币 `px/py/pz`、隐形 `cylinder3d` 的 deck/pit/mark）。

**具名未支持**：相机相对位移与真实物理、跟随相机环绕缩放、危险/坑的真实触发、触发快照消费与整批销毁、GLB 模型/外部纹理/动画、音效 cue、Enter 新局、根与 Player 的 Tick 连锁——需前门 3D 组件块/场景元素语义/带载荷 Tick 或宿主 3D typed op。**如实边界**：（1）一次性收集未交——同一币重复触发根计数照加；胜闸取值时点亦不同（原源看整批事件前的 `taken`，末币与终点同 tick 不胜；迁移闭包逐事件即时累加则胜）；（2）父→子实例调用在块形 handler 里过前门、定向派发被 `source.age.component-unsupported` 拒，指令形里语法拒——根终局冻结与 Player 侧不连通；（3）`model3d.glb` 闭包编译通过但 AV 观察车道拒 `lower.intrinsic`，`animated3d`/`textured3d` 构造器未知；（4）原验收要求的「断开纹理或误投相机控制必须被捕获」在本交付无可达判别面。另：绑定字面文本叶 `text "x" (text: .field)` 在 AV 观察面只出字面量、不随状态变，仅作准入叶；场景实例行逗号分隔多属性被报成 `view` 出口重复（误导性诊断，换行分隔合法）。原 `verify_game3d.py --controls` 验的是旧 VM 链，按 AG016/AG026 收据复用；driver 会话面对本闭包未实测。

永久 oracle：`ace-av` `plan1101_platformer3d_av.rs`（24 例）。**本交付不得读作完整 G3-01..08 的 AV 接管。**

## 15. Platformer 2D 的 AC 有界接管（PLAN-1104）

输入为 **AC 组件方言**的迁移闭包（`experimental/ace/crates/native/tests/fixtures/plan1104_ac/{root,hero,shard_guard,shard_emit}.at`），逐行映射 [§13](#13-platformer-2d-的-av-有界接管plan-1100) 的 PLAN-1100 迁移闭包。AC 通道（`acmod::build` / `acmod_load`，PLAN-1097/1160/1161）只收**单文件、单 `node`、`int` 状态**的组件：PLAN-1100 闭包 8 文件在 AC 通道全部具名拒（`use`、`view-2d`、`Life.Tick`、资源/非组件模块、被赋值的 float cell）。原 G2-01..09 在 AC 上 **0 行完整可达、5 行部分可达**；按用户裁定（DEC-1104-01 = A，2026-11-30）以有界交付登记，与 §13/§14 同一口径。

**迁移面**：`textkit` 两个 HUD 字形函数体逐字并入根模块（仅去 `pub`）；根 `node Game` 去 `view-2d` 块后与 PLAN-1100 根逐字节相等；Hero 的 `on Life.Tick` 改为无载荷消息臂 `.Tick`；`vy float` / `8.0` / `vy > 0.0` 作 **int 离散投影**（可达值域 {0, 8} 上逐值一致，重力步在前门外）；node 参数头不迁（handler 内不可引用）；Shard 的 `emit .Got(1)` 在闸形夹具中不迁。

**已验（AC 机器码）**：根回合状态机（三枚 + `Reached(1)` ⇒ Won、两枚/零枚抵门不获胜、`Perished` 仅在 Playing 态置 Failed、终局冻结、每实例一份模块副本的隔离）；HUD 字形经宿主 thunk（`0`→`2`→`3`、`Playing`/`Won`/`Failed`）；Hero 跳闸（接地才起跳、空中无二跳）、朝向、姿态；Shard 一次性 `present` 闸；仓外冷包装载与释放后可删、篡改 1 字节 ⇒ `acmod.module.mismatch` 先于任何调用；六组具名变异必红。永久 oracle：`cargo t ace-native` 的 `acmod_plan1104_game2d`（12 例）。

**如实边界**：
- 含 `emit` 的 handler 属 `body_foreign`（PLAN-980 #6o：不铸检查函数）。`acmod` 对它**构建成功（exit 0）但回执里没有该 handler 入口**，构建期不告警；宿主按「无入口」处理，不执行部分体。
- `float` 在组件面可作 model 类型解析，**未赋值**的 float cell 甚至能出 rc=0 的回执（载体仍是 i32）；float 只在被赋值或参与比较时于 verify 被拒（`source.type-mismatch: expected i32, found f32`）。
- `Life.Tick`、指令形带载荷 handler、置于 `node` 之前的 `fn` 只给 `source.age.structure … at the declared <slot> slot` 结构诊断，未具名到「该构造不在组件面」。

**具名未支持**（计划 §9 T-03 P-01..P-11）：位移/输入快照/物理跳/碰撞、巡逻与触敌、相机、音频 cue 与音画预算、`hud`/`atlas` 槽、`emit` relay 与真销毁、终局 fresh Enter、场景行/实例行/资源（`acmod` 无 AGE 包车道）、G2 根组件真窗口（验收 example 对单文件 `--source` 只走 AV 臂）、AC 游戏发行包、原 `verify_game2d.py --controls`。**本交付不得读作完整 G2-01..09 的原生 AC 接管。**


## AGE 图块地图 AV 接口（PLAN-099）

`age2d.tilemap.v1` 在 AGE 包面的共同前门准入 `view-2d` 的 `tilemap` 行。必填 `asset`、`layer`、`camera_x`，`order` 缺省 0。layer 为 0 或 1。camera_x 接受有符号 i32 常量或当前实例的 int 模型字段。受检描述的 `AgeSceneElement::TileMap` 保存这些值与原跨度；资源引用保留模块和声明身份。缺字段、错误层号、错误出口和错绑资源具名拒绝。

`map2d.load(str) -> TileMapAsset` 的资源声明进入普通 `let` 绑定。版本符号 `age.map2d.load.v1` 按宿主身份端口派发，返回原地图 SHA-256 与字节长度，资源文件由图形宿主根目录权限和地图格式准入。缺宿主时按通用图形端口规则拒绝。旧 AGE 包继续注册原端口集合；需要地图与集合的包保留新端口并进入既有集合 AV 车道。

`observe_tilemap_rows` 调用对应实例的受检 AV 状态函数读相机，结合资源绑定结果交付类型化图层行。AutoUI 的渲染和 UI058 查询使用同一世界 Tick 快照。生产方规范与地图预算见 AutoUI 的 `docs/specs/auto-graphics/tilemap-chunks-and-layers.md`。AC 与 A2R 的执行证据由各自后续波次交付。

## 16. 原生 AC Gallery、混合 Showcase 与图形扩展（PLAN-1102）

Windows x64 的 AC 交付消费 [UI-W2-AC](../../plans/archive/1097-ace-ac-autoui-w2-and-age-host.md) 和各能力的正式 AV 来源。原 Gallery 与 Showcase 内容取 age-examples `ea0fc594b2`。机器模块、作者闭包和运行器绑定由 PLAN-1102 的逐行收据记录。

| 交接接口 | 正式入口 | 已观察的执行范围 |
|---|---|---|
| `IF-AGE-GFX-AC/Gallery` | age-examples `tools/gallery.py package/launch --ac-release`，AutoUI `autographics-authoring` | G01–G12 的 12 包、22 入口、47 变体。14 个静态变体经根状态、同源场景和资产回执装载。33 个动态变体经 `ac.generated-world/1` 帧进原 Host Play。专项验证覆盖规则、查询信用、摄像机、属主与代次、资源、GPU、原生 PCM 和故障恢复。 |
| `IF-AGE-GFX-AC/Showcase` | age-examples 原 `showcases/ui-2d-3d/tools/{run,package}.py --ac-release`，AutoUI `mixed_regions_window --ac-load` | 054 原生成世界和 `autographics.node-ui-mixed-regions/2`。同窗四区域，两个同定义实例的定向动作、挂卸/重挂、显式 Tick、组合 ROI、旧代拒绝及 A→B。 |
| `IF-AGE-GFX-AC/MAP` | AutoUI 099 `age-map-player --ac-load` 及 `--gfx-tick` | `age.map2d.load.v1` 向原图块宿主准入原始地图/图集。机器读取相机行，作者图形回调保 Tick、调用序号、query epoch、资源与信用，非法候选可回退。 |
| `IF-AGE-GFX-AC/ASSET` | AutoUI 100 `age-scene-player --ac-load` | `age.scene3d.load.v1` 向原三维图形宿主准入原 GLB/glTF 闭包。绑定模型内容身份、共享几何、双实例像素、错误依赖、再次读取和末次 pin 释放。 |
| `IF-AGE-GFX-AC/PBR` | AutoUI 101 `age-scene-player --pbr --ac-load` | 机器事件改变灯与材质的受检状态，原投影保持两实例与静态资源身份。拒绝时保上一接受状态和 GPU 帧，合法后续事件恢复。 |
| `IF-AGE-GFX-AC/CLIP` | AutoUI 102 `age-scene-player --clips --ac-load` | 状态/停播/step/seek 经机器回调，原动画宿主按受检行投影。坏候选回滚、重开及冷包保原轨迹和渲染。 |

生成世界的调用帧绑定到原入口的标量载体与签名。读帧经递归效果核验。效果型标量输出先完成根状态和集合事务再复制。HUD 的整数行留在机器状态内，通过受检查询读回。静态根包通过 `ac.mod/1` 和逐资产回执验证同一闭包，发布器校验 DLL、机器回执、入口和素材清单。发布锁同时校验运行器和被选中的原变体，冷启动用仓外包内模块和经锁绑定的 Windows 运行器。

原上游具名 HOLD 保留 `AG018 D-02` 编辑器真实 OS、`AG021 D-02` 混合场景真实 SendInput/焦点/DPI 和 `AutoUI/034 HOLD①` 三个共享贴图离屏像素。真实系统输入与可出像素设备复验分别由原 owner 接续。原公开行为、GPU、音频取证、格式和负控见 [PLAN-1102 §9](../../plans/archive/1102-age-ac-gallery-fusion-and-capabilities.md)。

**Topdown PNG 资源准入（PLAN-1189，Windows x64）**：原生 AC 宿主服务表新增 `age.image2d.png.v1`（`sig: "(str)->Image2D"`，`capability: "age2d.sprite"`，`suspend: false`，目录序 45；`ac.host.table/5`，`IMAGE_TABLE_ABI = 5`，服务数 46；既有 `ac.host.table/1..4` 保持 27/29/44/45 零漂移）。跨边界帧为 `Image2DFrame`（保 `HostFrame` 前缀并追加正整数 PNG IHDR `width`/`height`，结果标签 `IMAGE2D_IDENTITY_RESULT = 7`），guest 侧校验标签、非空 64 字节 hex 摘要、`byte_length > 0` 与 `width`/`height > 0`（均不越 `i32::MAX`），按 `AGE_PORT_FIELDS` 序（`sha256`, `byte_length`, `width`, `height`）装填 `Image2D` 记录并接入状态根所有权释放。入口为 `acmod::build_root_package_with_node(..., entry_node = Some("Player"), hook)` + `acmod_load::LoadedModule::load` + `HostTable::with_image_assets`。已用原样 UI058 源（AutoUI `bead68c4`，`main.at` SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`）与原样 `atlas.png`（SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1`，258 字节，`96x32`）验证：包级 `let atlas = image2d.png(...)` 在 `init` 派发并初始化 `atlas`/`frame0`，首个真实机器 `Life.Tick` 走 32-credit 完整图形派发链（`last_node = 4`、`vx = 8/60`）；作者函数 `load_atlas`（经 `acmod.graphics-hook.v1`）返回 `258` 并区分替换资产与交换字段；4 字段探针核对 `Image2D` 全字段与 `Frame2D` 嵌套读回；缺失（`load_missing` / 移除目标 PNG）、损坏（坏签名 / 零宽高 IHDR）、路径越界与超预算均具名拒绝且零有效身份发布，恢复原 PNG 后同入口重跑成功。支持边界：本条交付语言侧原生 AC 的 PNG 资源准入与单包真机验证，不改变 AV 已交语义；AutoUI PLAN-103 负责重钉 SDK overlay、复跑完整 40-Tick/GPU/触碰路由与冷包验收。永久用例：`cargo t ace-native` 的 `acmod_plan1189_topdown_png`（3 例）与 `acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5`。

## 17. Gallery 静态 A2R 与公共 AGE 宿主桥（PLAN-1103）

Windows x64。A2R 侧执行入口为 AutoUI `autographics-authoring` 的 `--a2r-modules <dir>`（构建）与
`--a2r-load <dir>`（预编译）；入口/变体由 `--ac-entry` 指定。此面复用 §16 的静态工程 binder、
资源准入与图形宿主 GPU 路径，只替换业务执行者（机器码 → 生成 Rust）。

**生成面。** 受检包经 `compile_age_package_event_program`（`PACKAGES_CAPABILITY` + profile 能力 +
`ac.source.generated-world/1`）后由 `ace-a2x-rust` 装配为 `a2r.mod/1` cdylib。模块面在本计划扩展：

- `a2r.init.v1` 先按 checked `globals.init_fns` 顺序执行包资源初始化，再执行事件 init（与 AC 状态根的
  init 顺序同源；此前 UI 组件面只有事件 init）。
- `a2r.scene.<ord>.v1` 导出受检 `EventSceneValue`：f32 返回 IEEE bits（`i64`），bool 0/1，文本走
  `(out, cap)` 复制；宿主按 receipt 的 row/attr/axis 读取。材质 RGBA、层级平移/可见性与编辑器
  position/scale/rgba 都经此读回。
- `acmod.host.bind.v1`（别名 `a2r.host.bind.v1`）注入 A2R host table；生成代码按符号 resolve 服务 id，
  经与 AC 相同的 `HostTable.call` 派发。`age.model3d.glb.v1` 返回原 GLB 内容身份（SHA-256+字节长），
  宿主仍由原 `AssetHost` 准入并渲染。
- AGE 资源构造器在生成代码内为 nominal record 值（`material2d.color`、`mesh2d.quad/circle`、
  `frame2d.at`）；`mesh2d.circle` 的直径填 `(w,h)` 两字段。`model3d.glb` 是 host-identity 调用。

**已验范围。** G01–G04 的 14 个静态变体：G01 5 个（main/v-color/v-order/v-position/v-visible）、
G02 main、G03 2d 与 3d 各 3 个（main/v-hidden/v-parent）、G04 2d/3d editor-projects。每变体由真
`rustc` 生成 cdylib，真实 Windows 窗口 5 帧；A2R 与 AV 的 `two`/`three` 离屏捕获 SHA-256 全部相等；
窗口 PNG 13/14 相等，G04/3d 仅 59 个 UI 文本像素不同（离屏捕获相等，归 UI 字形/时序，不作场景差异）。
逐变体模块 SHA、命令与证据见 [PLAN-1103 §9](../../plans/1103-age-a2r-gallery-fusion-and-capabilities.md)。

**负控。** 改 closure 任一单元 → `a2r.module.mismatch: unit ... was built from another source`，exit 1；
篡改模块 DLL 1 字节 → `module bytes differ`，exit 1；缺模块目录 → exit 1；恢复原字节 → exit 0。
报告必须带 `ac_material_project`/`ac_hierarchy_project`/`ac_editor_project`/`ac_model_project` 的
`module_sha256` 才计 A2R；纯 AV 运行无该身份，不充 A2R。emit-only 未被运行、解释回退或仅 AV 渲染均
不满足上述身份门。

**本交付范围（2026-12-02）**：静态 Gallery 14 变体、G05–G12 **33/33** 动态变体、混合
Showcase 518 帧均已在 A2R 运行；`D-1103-01/02/05/06/07/08` 关闭（D-1103-05 含具名残余）。
MAP/ASSET/PBR/CLIP 四 cap 的 A2R graphics host/guest 与玩家臂 **DEFERRED → PLAN-1187**；
host-lane 基础已落地。本条目不是四 cap 交付。

## 18. Gallery 动态 A2R：generated-world 车道（PLAN-1103，G05–G12 已验）

A2R 动态 Gallery 的输入是 behavior assembly 产出的**组合源**（scene transport + API provider +
作者 world + entry），不是裸 `world.at`——裸文件在 `bind_generated_world_with_locals` 处以
`source.generated-tables: missing managed table _ag_dimensions` 具名拒。组合源经同一 binder/
`resolve_auto_package`/`typecheck_with`/`verify_auto_language` 后，由 `ace-a2x-rust` 的
`lower_language_program` 生成 Rust cdylib；模块表/全局成为每实例 static，包 init 链成为
`a2r.world.main.v1`。`a2r.world/1` 收据绑定组合源 SHA-256 与模块 SHA-256；冷加载逐字节复核。

**帧面**：AC `ac.generated-world/1` 的每个 `Frame`（call / call.int / call.float / read.N /
scalar / transaction）对应一个 `a2r.world.<name>.v1` 导出；参数按 `HostArg` 的 i32 字传递
（float 走 IEEE bits），有结果帧返回 i64（int/f32 bits/bool），无结果帧返回 i32 状态。
`app_start`/`app_update`/`_ag_*`/公开 `ag_local`/`ag_visible`/`ag_world` 均由同一生成器按
lowered 函数签名发射。

**宿主**：`Execution::GenWorld::{Ac,A2r}`；`autographics-authoring --a2r-play-build <dir>` /
`--a2r-play-load <dir>` 选择 A2R（等价 `AUTO_UI_PLAY_A2R=1` + AC Play 参数），Play 队列、Tick、
输入、GPU 发布、pause/step/stop 与 AC 共用；报告 `behavior_backend=a2r`。

**已验范围（全部 33 个动态发布变体）**：G05 2d/3d 各三变体、G06 layout-a/layout-b、G07
layout-a/layout-b、G08 2d/3d、G09 atlas/character、G10 textures/animation、G11 2d/3d、G12
audio/hud 全部以 `--a2r-play-build` 生成模块并经 `--a2r-play-load` 在 Play 宿主运行：报告
`behavior_backend=a2r`、`state=Running`、`accepted=1`、`error=null`（`dynamic-matrix.json`
SHA256 `bc062f23…`）。G12 的 HUD 整数行写入（`List<List<int>>` 的元素 `push`/下标写、模块全局
基址）经 A2R 排他 place 链接通：`ListSet`/`ListPush`/`ListInsert`/`ListRemove`/`ListClear` 走
`a2x_coll_list_borrow_elem_mut`，模块全局占位发 `&mut AGE_GLOBAL_*`，错误路径不携带无关临时量。
`segment` 以 A2R 世界完成 120 tick（13 credits/tick）、起点 `hit=1 node=2 t=1 px=-20 nx=-1`、
marker `(-90,60)`、point `(-170,95)`、door/marker 可见、全程 120 tick 独立 f32 oracle、
垂直输入 miss、GPU marker center `(310,130)`、门 green 6/point cyan 0；`sweep` 停于 `-25.02`、
23 credits/tick、无穿透、away `-140`、overlap 阻塞、GPU runner/target 可见；`segment-changed`
`reach=10` marker `-105`、door 隐藏、GPU marker `294` 与 segment `310` 的 15px 差异。生命周期
（render-only settle、单 Step、pause、20 fresh、冷模块副本、坏源拒绝/恢复）同源通过。
逐项 oracle 见 PLAN-1103 §9；三个变体的原 receipt 39 条 `g05/2d` oracle 已按上述观测覆盖。

**G05/3d `segment`（38 条 receipt oracle，2026-12-02）**：A2R 车道按原序列重放，
identity/scene/routing、start/credits/host-cap、display start、12-tick moved-target trace、
120-tick walk、vertical、changed（source/scene/green/behavior difference）、sweep
(zero/step/stop/no-penetration/away/overlap blocked)、stale/33rd、render-settle/single-step/
pause/fresh/cold/damaged、GPU marker `(310,134)`/changed `294`/sweep stop/classes 均有实际断言。
余 2 条具名精度缺口：wrong-kind getter（behavior/3 不导出 sweep getter，需组合 provider）、
11 个 trace checkpoint 的逐点清单（当前以 12-tick moved-target oracle 等价覆盖）；overlap token
的 t0/normal 原值已通过自定义 sweep 世界读回本地量闭口。

**G06/2d layout-a（11 条 receipt oracle，2026-12-02）**：真实 Play 宿主 + CPU A2R 两侧重放。
30 tick 右持行走位移 `2.0000`；tick31 跳边 `vy=7.6667`；实际 90 个交互 tick 每 tick 与独立
f32 oracle `max err <1e-3`；apex rise 1.6 界内；释放冻结、无二段跳、Stop 还原；21 次
Run/Stop 均回 spawn `(0,1)`；快速孪生 30 tick 位移 `2.5000`、与 speed-4 差 `0.5000`；
layout-a/b 文档与 ground 几何不同；walk tick 状态 0（30/32），第 32 次 charged call 接受、
第 33 次 fault 10；篡改世界源在加载处拒绝。B06-02 为宿主侧阶段序映射（无 OS 事件），
A2R 按同一口径核序。原 receipt B06-01 detail 的 “70 ticks” 与实际离散飞行/观测的 90 tick
不一致，证据按 90 tick 全量对齐并如实记录（非样本裁剪）。

**G06 layout-a-fast / layout-b（B06-09/10 与 3 条 layout-b oracle，2026-12-02）**：
layout-b 在 tick97 走出 6.4 地面边缘（x=6.467）、tick109 落到 y<0、tick40 起跳；
pre-edge 独立 f32 oracle `max err <1e-3`、pit 可见、Stop 还原、阶段序
started→input-right-held→jumped→moved-right→input-cleared→stopped→completed，Stop 后 fresh
Run 回 `(0,1)`。layout-a-fast 30 tick 位移 `2.5000`，跳边后 20 tick 右持飞行逐 tick 对齐、
无错误，与 speed-4 差 `0.5000=30*dt`。原 receipt 无独立 fast subentry，B06-09/10 即其
快速孪生 oracle。

**G07/3d layout-a/layout-b（15 条 receipt oracle，2026-12-02）**：layout-a 的 11 条在 A2R
真实 Play 宿主重放：3 个 Cylinder import、60 tick forward（|z|>3.5）、ground 支撑 y=0.5、
windowless 3D PNG 800x400、frozen 静止、speed4→5 敏感、diagonal 与轴步等长、右推墙
`x=5.498±0.02`、jump edge 单次（apex>1.5/落地 0.5/持键不重触发）、simultaneous 键归一化负控、
20 次 fresh lifecycle。layout-b 的 4 条：4-object pit import、60 tick forward 落 pit（y<-3）、
fast 孪生同落且 |z| 更远、20 次 fresh lifecycle。A2R 世界按场景声明序识别 actor（a: id3，b: id4）。

**G08/2d 与 3d（22 条 receipt oracle，2026-12-02）**：2d main 的 tick0 follow clamp、
letterbox 47.5/570x380/115、60 tick 跟随 clamp、camera 与 frame 同 tick、windowless PNG、
paused/Stop、alt 投影与 bars 差异全部在 A2R 真实 Play 重放。3d main 的 orbit 配置、tick0
与行走期间 VP 身份（独立 glam oracle）、yaw90 VP、orbit 后前进转 +x、orbit 像素差异、
paused zoom 丢弃、zoom clamp、Stop/fresh、alt 正交投影，以及 world-axis 源负控（重新生成
组合源与独立 A2R 模块，90° orbit 后仍沿 +z）和 20 次 fresh lifecycle 均通过。A2R camera
帧与宿主 camera 输入（drag/zoom）沿用 AC 同一队列与发布路径。

**G09/atlas 与 character（18 条 receipt oracle，2026-12-02）**：atlas main/alt 的帧翻转、
左右像素、透明 underlay、半透明线性光合成、alt cadence、flip=0 负控、slot 生成/重生成与
默认视觉、旧 generation 写入 fault 33 保留 last-good、pause/Step/Stop/reopen、opaque-alpha
负控均在 A2R 真实 Play 重放；slot 夹具由 `node2d-lower --profile sprites-2d` 从 committed
fixture 源重新生成后下发为 A2R 模块。character main/alt 的 idle/run/left/right、jump/fall/
land、7 姿态 GPU 像素与独立 sheet 合成、复用捕获负控、camera/碰撞、pause/Stop/fresh、
main/alt 同运动不同 cadence、wrong-air（pose3→1）负控与 32 pass/33 fault 10 预算控制均通过。

**G10 textures/animation（17 条 receipt oracle，2026-12-02）**：原 `checks/g10_node3d` battery
在 `load_dir` 注入 A2R 构建/模块选择后重放。textures 9/9 + 3 named negative 全通过（UV 采样
6 primitives/24 probes、双面深度、original closure GPU 敏感、same-root 双 closure、
lifecycle/last-good/save-reopen、main/alt/frozen/missvis）。animation 6/6：camera-relative
facing、phase main/alt/frozen、240-tick pose/physics、lifecycle/save-reopen、resource union +
stale identity、`original_four_clips`（hero template、2*mesh_count 实例行）全部通过；
callback high-water 指标 A2R 不发布（AC-only），资源 union/stale 断言通过。G10 specialist 产品由
`verify_g10_node3d.specialize_with` 生成。

**G11 2d/3d（2026-12-02 已验）**：事件阻塞根因是 A2R collections 工作预算按 Run 共享而非每
callback 重置；`_ag_tick` 入口调用 `a2x_coll_reset_budget()` 后（auto-lang `6640d0b9a5`、
driver `3d64e249`），G11 2d 59 条与 3d 28 条 receipt oracle 全量通过（100.73s / 129.15s），
D-1103-07 关闭。

**G12 audio/hud（2026-12-02 全量通过）**：`admitted_api` 加入 Audio2V1/Audio3V1 后，原始
audio2d scene（注入 behavior 块）在 A2R 启动；g12a **8/8** oracle 通过（57.37s：cue bank、
one-shot PCM、held/stay、native stream、lifecycle、alt gain、named rejections、32/33）。
g12b `hud_cpu,engine_lifecycle,hud_gpu` 三 suite **H01–H12 全通过**（124.04s）。D-1103-08 关闭。

**A2R graphics host lane（2026-12-02 交付，见 §21）**：HostAlgorithm 全 15 op（含 `str` 参数与端口 record）及 `map2d.load`/`scene3d.load` 宿主身份桥、hook/camera 导出、`A2rAssetGuest` 与玩家 `--a2r-load` 臂均已由 PLAN-1187 交付并完成四能力实跑（见 §21）。

**本交付范围（PLAN-1103 历史边界；四能力已由 PLAN-1187 见 §21 接续关闭）**：Gallery 静态 14 + 动态 33/33 + 混合 Showcase 518 帧均已在 A2R 运行；
D-1103-02/05/06/07/08 关闭。D-1103-05 是 **closed with named gaps**：G05/3d wrong-kind
getter 与 11 点 trace 用 12-tick moved-target 等价覆盖，G10 callback high-water 为 AC VM
专有；不是 626/626 字面全量。Showcase 见 §19；MAP/ASSET/PBR/CLIP 四能力 A2R 交付见 §21。


## 19. 混合 Showcase 的 A2R 混合区域宿主（PLAN-1103，2026-12-02）

`node_mixed_regions::ac::build_a2r/open_a2r` 以 `a2r_world::build_generated_world` 生成
world 模块，NodeUiApp 的 `Behavior::A2r` 用 `A2rWorld::invoke/read` 适配 UI 文本/回调；
`mixed_regions_window` 增加 `--a2r-build/--a2r-load`。原 054 生成世界
（`showcases/ui-2d-3d/generated/mixed-regions`）以 A2R 模块进入同窗，518 帧实跑输出
`behavior_backend=a2r`、4 个活区域、7 次回调、texts `["0","0","推进","复位"]`、
`passed=true`。D-1103-02 关闭。

## 20. Platformer 3D 的 AC 接管：AGE 包车道（PLAN-1105）

Windows x64。3D 的 AC 交付有两条通道，准入面不同，必须分清：

- **单文件组件面**（`acmod::build`）：只收单文件、单 `node`、组件方言。PLAN-1101 迁移闭包 5 文件中
  4 个被具名拒（`use`、裸 `msg` 标签、只有 `view-3d`、纯函数模块）。可达集见本计划 §9 T-02/T-03 的
  18 例（AC 方言迁移闭包），**它不得读作 3D 游戏的 AC 接管**。
- **AGE 包车道**（`acmod::build_root_package*` → `compile_age_package_event_program*` →
  `ac_lowering` → **state-root** 可加载模块）：绑定整张 `use` 图，产出根状态模块。

**输入**：PLAN-1101 的 **5 文件 A 有界迁移闭包逐字节原样**
（`experimental/ace/crates/av/tests/fixtures_plan1101/{main,player,coin,boundary,hudmap}.at`）。
**它不是原游戏工程**：`age-examples` 的 8 单元原闭包（含 `resources.at`/`hazard.at`/`goal.at`）
在本交付下**仍然失败**——实测 `source.syntax: expected fn, found node`（包面模块里的 `node`
声明不被接受），`resources.at` 另报 `source.module-let-inference`（模块级 `let` 无类型注解）。
**本交付不得读作「原 3D 游戏工程已可建为 AC」。**

**本闭包被准入的构造（实测，仅此）**：多模块 `use`（5 单元同包）、`view-3d` 场景行与实例行、
`cylinder3d`、`Life.Tick` 形 handler、跨模块 `pub fn` 文本叶。**不在本闭包内、也未验证**：
`objects3d`、`triggers`、`presentation3d`、`camera3d`、`model3d`、`use resources`。`Game` 根节点
虽声明了仅含子组件实例行（`Player`/`Platform`/`Coin`/`Boundary`）的 `view-3d`，但其中无 PBR/Clip
静态属性且 `append_static_scene_reads` 跳过带字段/handler 的根组件，故根回执 `scene_reads` 为 0
（PLAN-1068 2026-12-03 独立补审更正原因果表述）。

**根组件选择（本交付的代码改动）**。入口模块可声明多个组件（`main.at` 的 `Platform` 与 `Marker`
在 `Game` 之前）。`derive_component_event_items_for_package` 原先按模块键取**第一个**组件，于是根
状态机被静默丢弃：构建 exit 0、`state_mode: "root"`、`entry: "app::main"` 全对，而 `cells: []`、
`entries: [init, seed]`。现由调用方具名指定根组件（`entry_node: Option<&str>`，经
`compile_age_package_event_program_with_node` 与 `acmod::build_root_package_with_node` 透传）：

- 未指名且入口模块恰好一个组件 → 照旧；
- 未指名且多组件 → 具名拒 `source.age.component-shape: the entry module \`<key>\` declares N
  components (…); name the root node`（列出全部组件名）；
- 指名不存在的组件 → 列出已声明者；
- 同名多组件 → 具名拒 `declares N components named X; the root must be declared once`。

候选集先按 `module == entry` 过滤，再比名字，故**导入的同名组件不可能被选中**，跨模块遮蔽不构成
歧义。旧签名以 `None` 委托，单组件调用者行为不变。**已知限制（不是缺陷掩饰）**：选择器只做字面
选择、不校验意图（指名非根组件仍 exit 0 得空模块），1105 本轮回执未记录被选中的 node（该 F5
缺口与 `absent_handlers` 随后均已由 PLAN-1191 补齐，见 §22）。

**已验（AC 机器码，`entry_node = "Game"`）**：回执登记 `entry` 与全部绑定模块的 `source_sha256`、
`hir_profile: AgePackage`、`state_mode: "root"`、`state.size = 416`；根状态为 `main.at` 的六个字段
`taken/status/b1/b2/b3/bn`（声明序，4 字节载体）；根回合状态机（`Trigger(int)`）——三枚 + 抵终点
⇒ Won、两枚/零枚抵终点不获胜、hazard 与两个坑 ⇒ Failed、Won 后 hazard 不改局、门为 `status == 0`
（「Playing」而非「非 Won」，Failed 后币不计且 flag 块全零）、同定义实例隔离；HUD 文本经宿主 thunk
随回合变化（`0/3`→`2/3`→`3/3`，`Playing`/`Won`/`Failed`）；`release` 归还根区。永久 oracle：
`cargo t ace-native` 的 `acmod_plan1105_package`（6 例）与 `ace-core` 的
`a_multi_component_entry_module_must_name_its_root` / `a_duplicated_root_name_is_refused`。

**float 精度（如实边界）**：AC 的 float cell 是真 IEEE f32；原 VM 的 float **状态**算术在 f64。
故 f32 复现的是原源**语句序与常量**，**不是**原 VM 的数值宽度——`8 − 20·dt` 自首 tick 即偏离
（复测口径：每 tick 一次 `f32(20)*f32(dt)` 乘积后相减，tick 1 偏离 1.4e-7、tick 10 偏离 1.4e-6、
tick 60 偏离 2.0e-6 且反号）。八向朝向「两次加法 ≠ 一次合并」是 **f32 投影造出的性质**（f64 下
两者相同），用例钉的是本迁移的源操作序，不是 f64 位级一致。f32 仍严格优于 int 投影。

**具名未交**：宿主 typed op 仍缺 `input.*`、`camera3d.*`、`refs.body.move3d|grounded|pose`、
`clips.*`、`sfx.play`、`round.request`、`events.snapshot|phase|pair|source`、`objects.despawn_batch`、
`spawn`/`bind`。因此本交付只证明**迁移闭包编译、映射并跑通根状态机与 HUD 文本面**：
玩家物理与相机相对位移（G3-01/02/03）、真实触发与整批销毁/一次性收集（G3-03/04 运行真值，
故 G3-04 **不是整行**）、Enter 新局（G3-05）、跟随相机（G3-06）、GLB/纹理/动画播放（G3-07）、
音效 cue 与音画预算（G3-08 的音频半面）仍需上列服务。原工程的包面 `node`/`objects3d`/
`presentation3d`/资源 `let` 亦未准入。原 `verify_game3d.py --controls` 验旧 VM 链，按 AG016/AG026
收据复用。

## 21. A2R 图形宿主车道与四能力交付（PLAN-1187）

Windows x64。拆自 PLAN-1103 D-1103-03，补齐 `ace-a2x-rust` 图形宿主车道与 AutoUI 四能力 A2R guest/玩家臂（设计见 `docs/design/71-a2r-graphics-host-lane.md`）。

**语言与模块生成面（`ace-a2x-rust`）**：
- **全部 15 个 HostAlgorithm op**（`query2d.segment`/`sweep`、`input.space`/`x`/`y`/`pressed`、`tick.dt`、`row.place`/`shift`/`show`/`world`/`local`、`render2d.spawn`/`despawn`/`frame`）均经 `RExpr::AgeHost` 发射 `a2x_age_host_call`，实参由 `a2x_age_arg_{i32,bool,f32,str}` 编码为与 `acmod_host` 对齐的 `A2rHostArg`（`1=str (ptr,len)`、`2=i32/bool (u32 zero-extended)`、`6=f32 bits`），端口结果按 `AGE_PORT_FIELDS` 组装 `Cast2D`/`Sweep2D`。标量车道（`lower.rs`）与集合车道（`lower_coll.rs`，覆盖如 Plan 099 含 `List<int>` 的 `actor_tile()`）同合同支持。
- **HostIdentity 资源桥**：`age.model3d.glb.v1`、`age.map2d.load.v1`、`age.scene3d.load.v1` 经 `a2r_host_asset_identity` 走宿主表准入并构造对应名义端口 record；PLAN-1187 时未支持的 `age.image2d.png.v1` 曾保持具名拒（`A2xReject::unsupported_op`），已由 PLAN-1193 准入（见 [§23](#23-topdown-双端触碰路由if-topdown-touch-route与-a2r-png字符串资源准入plan-1193)）。
- **组件事件模块导出（`assemble_event_program_module_with_exports`）**：在 `a2r.mod/1` 上新增 `a2r.hook.v1`（无参图形回调，同时记入 `graphics_hook`）、`a2r.camera.<name>.v1`（整模型字段相机读导出，非 int/缺字段具名拒 `a2r.camera`）、`TypeWord::Int | TypeWord::I32` 场景读（`seek_serial`/`shadow_caster`）、`float` 种子参数（`a2r.seed.v1` 走 `f32::from_bits`），以及 owned `Str` 场景读显式 `a2x_str_free` 防泄漏。

**宿主、Guest 与状态语义（AutoUI `autographics-auto-driver`）**：
- `A2rHostFrame` 与 `rt.rs` 逐字段对齐（`args[8]`/`results[32]`/`result_count`），`a2r_call` 对 `Shape::Graphics` 转接 `acmod_host::GraphicsFrame` 调用同一 `AssetHost` + `NeutralGfxHost` + `AgeGfxSession`（保留 tick/seq/query epoch/32-credit 预算）。
- `A2rAssetModule::build_with_exports` / `load` 校验 `a2r.mod/1`、DLL SHA-256、全部单元源码 SHA-256 及冻结资产清单 `{stem}.a2r-assets.json`。`A2rAssetGuest` 每个实例拷贝为唯一 `{stem}.{pid}.{seq}.a2rmod.dll` 隔离 per-DLL 静态状态，并在 `Drop` 时先 unload 再删副本。
- **与 AC candidate/root 的差异裁定**：A2R 无 state-root 缓冲。`send` 每次在独立 `reopen` 副本上重放已接受消息并试跑新事件，投影/准入失败则丢弃副本，live DLL 实例零污染；`tick` 失败则 `reopen` 并重放已接受 tick 恢复；`update_module` 采用临时 revision 目录重建模块并重放已接受历史（失败保留旧模块与帧），预构建 `--a2r-load` 模块对热编辑具名拒 `prebuilt A2R module cannot compile source edits`。

| 交接接口 | 正式入口 | 已验范围与实测证据 |
|---|---|---|
| `IF-AGE-GFX-A2R/MAP` | `age-map-player --a2r-load <dir>`（及 `--gfx-tick`、`--a2r-modules`） | Plan 099 原 oracle：相机 `a2r.camera.x.v1`、`map2d.load` 真实准入、GPU 像素红/绿翻转、resident budget 拒、空视口与外部 pin 释放；`graphics_tick`（含 `List<int>` + `sweep`/`shift`/`world`/`spawn`/`frame`/`segment`）`world[0]=15.8`、`sweep.t=0.3`、`segment.node=2144`、`credits_used=28`、GPU 蓝/绿像素；真 wgpu 窗口 20 轮 60 presentations（`backend=a2r module_sha256=...`）；33-credit 超预算/错 hook/坏资源/错模块负控全红拒。 |
| `IF-AGE-GFX-A2R/ASSET` | `age-scene-player --a2r-load <dir>` | Plan 100 原 oracle：`scene3d.load` 准入、4 实例/2 网格/1 贴图、5 点 GPU 像素、缺 `green.png` 负控、stale generation candidate 拒、外部 pin 释放与 0 活槽；CLI 480x320 PNG 与 AV 基准逐字节 SHA-256 相等（`backend=a2r module_sha256=...`）。 |
| `IF-AGE-GFX-A2R/PBR` | `age-scene-player --pbr --a2r-load <dir>` | Plan 101 原 sRGB 闭式物理 oracle：初始/`Boost`/`Glow` 四 ROI ±3 sRGB、零额外 pipeline 创建；`Reject`（`roughness=0.039`）拒并原子回滚使后续 `Glow` 仍见 `roughness=1.0`；stale candidate 与跨 device epoch 拒；CLI PNG 与 AV 逐字节 SHA-256 相等（`backend=a2r`）。 |
| `IF-AGE-GFX-A2R/CLIP` | `age-scene-player --clips --a2r-load <dir>` | Plan 102 原动画时钟与红三角栅格 oracle：`Move`/`Pause`/`step`/`Seek`/`Resume` 全轨迹 `(0,0)→(7.5,1.25)→(7.5,2.5)→(11.25,3.125)→(12.1875,3.125)→(16.25,3.75)→(10,5.625)→(12,10)`；`Reject`/NaN tick/缺 `actor.bin`/篡改 `actor.bin` 被冻结清单拒/stale candidate/closed 拒；CLI PNG 与 AV 逐字节 SHA-256 相等（`backend=a2r`）。 |

**永久用例**：`auto-lang` `ace-a2x-rust` `plan1187_a2r_gfx_host.rs`（4 日常 + 1 显式 15-op CPU 对拍）、`ace-a2x-worker` `plan981_gfx_a2c.rs`；`auto-ui` `autographics-auto-driver` `tests/plan1187_a2r_capabilities.rs`（6 日常消费预构建模块 + 1 显式 `update_module` 热更新集成 + 1 显式 pre-test 构建准备）。

## 22. Platformer G2/G3 完整原生 AC 与 F5 回执（PLAN-1191）

Windows x64。交付版本：`auto-lang` `1f5f5c754d`（分支提交 `2260fc12d0`）、`auto-ui` `9757f98a25`（分支提交 `1f46f885`，`.sdk-source` 675 基座 + 1925 overlay 零漂移对齐 `2260fc12d0`）、`age-examples` `ff06d1b1ff`（分支提交 `af7cf71`）。按双车道分别记账并实证：

**一、`ac.mod/1` 受检包前门、F5 回执与 `absent_handlers`（`auto-lang` `ace-core` / `ace-native`）**：
- **F5 `root_component` 回执**：`derive_component_event_items_for_package` 修正 `pkg::id` 入口源查找并产出 `RootComponentLocation { name, span, line, col }`；`acmod::build_root_package_with_node` 将 `"root_component": {"name": ..., "span": {"start": ..., "end": ..., "line": ..., "col": ...}}` 写入 state-root 回执。`acmod_load::parse_receipt` 可选解析该字段（完全兼容不含该字段的旧回执），`Receipt::verify_root_component` / `verify_package_root` 校验组件名、字节范围与字符边界、`node`/`widget <name>` 头部切片及 1-based `(line, col)`；旧回执在 `expected_node = None` 时通过、在 `Some(name)` 时具名拒 `acmod.module.mismatch`；选错根/非根组件、反序/偏移/越界 span、错行/错名均具名拒。
- **`absent_handlers` 回执**：`derive_event_items` 对因 `body_foreign`（`emit`/外部调用）、通道调用或纯投影省略的 handler 不再静默丢弃，统一写入 module 与 state-root 回执的 `"absent_handlers": [{"msg": ..., "reason": ...}]`，`acmod_load` 严格解析并对畸形行具名拒（关闭 `D-1104-G2-AC-02` / `D-1105-G3-AC-02`）。
- **包车道 8 单元与 `ac.host.table/4`**：G2 8 单元受检包（`fixtures_plan1100/*`）与扩展至 8 单元的 G3 受检包（`fixtures_plan1101/*` + `hazard`/`goal`/`resources` `model3d.glb`）均构建为 state-root AC DLL、F5 校验 `Game` 并机码运行；G3 8 单元包实测 `ac.host.table/4`（`age.model3d.glb.v1`）：未绑表调 init 拒 `ST_UNBOUND (-1101)`，绑 `HostTable::with_model_assets` 后真调 typed 3D host op 并跑通早到终点不胜/三币胜/陷阱败/HUD 与释放。保留 PLAN-1104（12 例）与 PLAN-1105（18+6 例）有界基线回归。

**二、`ac.generated-world/1` 未改原 G2/G3 完整玩法、真窗与 AG028 便携原生 AC 发行（`auto-lang` + `auto-ui` + `age-examples`）**：
- **生成世界绑定（`ace-core` `packages/binding.rs`，严格限定在 `GENERATED_WORLD_CAPABILITY` 内）**：`fold_generated_startup` 在 `script` 展开后提升 `app_update` 内嵌套 helper（Platformer 3D 的 `sfx_play`/`ah_pose`/`ah_closeout`），`normalize_generated_void_returns` 将隐式 void 函数中的 `return 0` 归一化为单位返回（显式返回类型、非零 `return 1` 与普通包均不受影响）。
- **驱动与独立玩家（`auto-ui` `autographics-auto-driver` / `age-game-player`）**：`Execution::admitted_api` 准入 `Hud3V1 | Components2V1 | Components3V1` 并暴露 `Play::backend_name()`（`"ac"`/`"a2r"`/`"sdk"`）；`player.json`（`age-game-player/1` 向后兼容）新增可选相对路径字段 `ac_modules`（严禁 `..`/绝对路径/逃逸 exe 根）；配置 `ac_modules` 时 `age-game-player` 强制走 `Storage::load_project_for_ac`（零 AutoVM）+ `host.select_ac_play_modules`，启动与每帧硬断言 `backend_name() == "ac"`（零静默回退），在 `player-log.txt` 与 `age-game-player-qa/1` 报告中如实输出 `backend=ac`、`world_abi=ac.generated-world/1` 与 `ac_module_sha256`。
- **原分母全玩法与 12 变异实证（`age-examples`）**：未改原 8 单元产品闭包经 `autographics-authoring --ac-play-build` 编译为 `world.acmod.dll`（G2: 833,024 B `1625aa92...`；G3: 858,624 B `bae88c03...`，均 102 入口、0 生产者路径泄漏、仅系统 DLL 导入）。
  - G2-01..09（`platformer_runtime` `GAME2D_AC_MODULES`）：全胜路线、3 碎片一次性销毁、精确 7 事件音效账本与 PCM16 `lsb=0` 逐样本对账、GPU 像素/4 精灵帧+翻转/红敌巡逻/2D 相机跟随与钳制/HUD、坠坑与触敌双败、32-credit 预算钉（`walk+1`/`walk+2`/`collect+1`）、Enter 新局保持 `backend=ac`、停局 owner/混音器归零、坏脚本恢复，以及 6/6 真重生源变异（`gravity30`/`speed6`/`winatfirst`/`misscoin`/`wrongframe`/`resound`）全过。
  - G3-01..08（`platformer3d_runtime` `GAME3D_AC_MODULES`）：13/13 原分母全过（3 币+终点胜与 PCM16 逐样本对账、陷阱/坠落败、早到终点不胜、单跳轨迹、20 局 Enter 轮换与释放、坏资产恢复、保存/重开/另存往返）、2 项 V-05 显式控制（删除/篡改 GLB 外置 `Textures/colormap.png` 具名拒绝与恢复；真 3D 轨道拖动 `cam_drag(90,0)` 偏离 `+x` 跑道证实误投相机可捕获），以及 6/6 三步真重生源变异（`gravity30`/`speed6`/`winatfirst`/`nodespawn`/`wronghud`/`extrawrite`）全过。
- **AG028 便携原生 AC 发行（`package_game_release.py --ac-modules` / `verify_game_release.py`）**：双冷便携 ZIP（`build_id: 20261203-ac-807e958d`，release `age-game-player.exe` 66,078,720 B `sha256: 807e958d...`；G2 ZIP `5e456afe...` 23,843,704 B；G3 ZIP `23195cbe...` 23,891,833 B）在生产者根不可见净化环境、异 cwd、中文空格路径、只读安装根、10/10 篡改拒收（含 AC DLL/回执/缺 `data/ac`）、资产与 AC DLL 双修复重启、真窗+真设备音频 `--qa-chain` 与真 60 Hz OS 按键 `--play-win`（HUD `3 -> 0`）全项通过。
- **未关边界（诚实保留）**：单文件组件前门边缘诊断与 `float` helper 形参（`D-1104-G2-AC-03`、`D-1105-G3-AC-03`）以及非 `ac.generated-world/1` 直连组件车道的 2D/3D 场景渲染/碰撞仍属后续边界，不与本节混淆；Linux 腿按 2026-11-14 裁定排除。

**永久用例**：`auto-lang` `ace-native` `acmod_plan1191_root_receipt.rs`（7 例，单测 0.36s–0.80s）与 `ace-core` `generated_world_hoists_app_update_helpers_and_void_zero_returns`；`auto-ui` `age-game-player` `config::tests`（3 例）与 `execution::native::tests`（1 例）；`age-examples` `games/platformer-2d/checks/platformer_runtime.rs` 与 `games/platformer-3d/checks/platformer3d_runtime.rs` 原生 AC 入口及 `tools/{package,verify}_game_release.py`。

## 23. Topdown 双端触碰路由（`IF-TOPDOWN-TOUCH-ROUTE`）与 A2R PNG/字符串资源准入（PLAN-1193）

Windows x64。正式交付版本：`auto-lang` 代码提交 `534855a917`（复审基线 `3b8a8f7022` 等价变基至 `9a144e2b81`）、`auto-ui` 提交 `d3f553c2ea`（SDK overlay 675 基座 + 1927 overlay 零漂移锚定 `auto-lang 534855a917`）。同计划交付两条生产前置（W-TOUCH 与 W-A2R），供 AutoUI PLAN-103 按其专项合同消费。

**一、`IF-TOPDOWN-TOUCH-ROUTE` 冻结端口、实例映射与双端语义（W-TOUCH）**：
- **作者端口与宿主表**：冻结 `instance.dispatch(row: i32, msg: str) -> i32`，稳定符号 `age.instance.dispatch.v1`，能力 `age2d.scene`（`CAP_AGE2D_SCENE`），车道 `AgeGfxLane::HostAlgorithm`，计费 `1` credit（`GFX_CALLBACK_CREDIT_BUDGET = 32` 保持冻结不变）；`ace_av_core::age_gfx::is_host_symbol` 纳入 `"instance"` 家族。原生宿主表 `acmod_host.rs` 保持既有 `ac.host.table/1..5`（服务数 27/29/44/45/46）零漂移，新增 `ac.host.table/6`（`INSTANCE_DISPATCH_TABLE_ABI = 6`，47 服务，索引 46 = `age.instance.dispatch.v1`，`HostTable::with_instance_dispatch`）。
- **受检行→实例身份**：`ace_core::source::age_package::checked_scene_instances(&description, owner_module, owner_node)` 直接由受检 `AgePackageDescription` 的 `AgeSceneElement::Node` 推导 `CheckedSceneInstance { row_ordinal, row_name, target_module, target_node, for_node_index, instance_index, accepted_unit_messages }`（排除 `Life.*` 与带参 handler，非实例行不入表；UI058 `Player`：行 4→`target_a` `for_node=0, inst=0, ["Touch"]`，行 5→`target_b` `for_node=0, inst=1, ["Touch"]`）。
- **合法派发时点、预算与生命周期**：（1）两阶段帧保留 UI058 满额 32-credit `on Life.Tick`，后接独立回调 `on RouteTouch`（1 credit；未命中 `last_node < 0` 走 0 credit / 0 派发）；（2）单回调总耗 ≤32 credit 时可在同回调直接派发（如 `on DirectTouch` = 11 credits）。向满额 32-credit `on Life.Tick` 直接追加 `instance.dispatch` 在 AV/AC/A2R 均静态具名拒 `lower.age-gfx-credits`（33 > 32）；运行期第 33 credit 具名拒 `age-gfx.credits` / `ST_BUDGET (-1109)` 并保持同回调粘性拒绝且零副作用，下一新回调清洁恢复。非实例行、越界行、未声明消息、已销毁或查询代次过期实例分别具名拒 `age-gfx.not-an-instance`、`age-gfx.bad-instance`、`age-gfx.bad-message`、`age-gfx.stale-instance`。
- **TS/WEB 后端边界**：`ace-a2x-ts` 对全部 `view.gfx_symbol` 调用（含 `age.instance.dispatch.v1` 与 `age.image2d.png.v1`）在 TS 与 JS 车道均显式具名拒 `a2ts.age-gfx-unsupported`，不静默降级或伪造。
- **双端同源实证（V-01..V-03）**：同一作者源在真实 AC 机器 guest（`ac.mod/1`, `ac.host.table/6`）与真实生成+`rustc` A2R cdylib（`a2r.mod/1`，每实例独立副本隔离）的 `Player` + 2×`Target` 上均跑通 A:B = 2:1、未命中 0 派发、单回调 11-credit `DirectTouch`、32-credit 超额粘性拒与恢复，以及错实例（1:2 / 3:0）、组件广播（3:3）、关闭真实派发（0:0）与 `ac.host.table/5` 降级全部负控。

**二、A2R Topdown PNG 与字符串端口准入与真实 GPU 宿主实证（W-A2R，V-04..V-06）**：
- **`ace-a2x-rust` 准入与导出**：接通 `age.image2d.png.v1`（`a2r_host_image2d_identity` 校验 `out.kind == 7`、非空 64 字节 ASCII hex、`1..=i32::MAX` 字节长及 `result_count >= 2` 正宽高，非法帧返 `AutoTrap::Foreign(-1108)`，按 `AGE_PORT_FIELDS` 构造 `RecImage2D`）；修正 `frame2d.at(atlas, ...)` 借用全局记录深拷贝及标量 `HostAlgorithm` 临时 `StrOwned` 释放；新增 `check_age_gfx_static_credits` 执行 A2R 静态 32-credit 门禁；在保留 `a2r.hook.v1` 不变前提下新增 `a2r.hook.result.v1(out, cap) -> i32` 回传标量结果与负错误码。
- **AutoUI 驱动与无 VM 真实 GPU 实跑**：`autographics-auto-driver`（`ac_asset`/`a2r_asset`）扩展 `AssetProfile::Topdown`、`build_topdown`/`load_topdown`/`open_topdown`、`tick_with_graphics`/`dispatch_message_with_graphics`/`run_graphics_hook_i32` 及 `Shape::Image2DIdentity` 桥接。在原样 UI058 `main.at`（SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`）与原样 `atlas.png`（SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1`，258 字节，`96x32`）上完成真实生成→`rustc` cdylib→AutoUI wgpu `SurfaceRuntime` 无 VM 实跑：包级 `let atlas = image2d.png(...)` 准入、`load_atlas() == 258`、40-Tick `render2d.spawn("player", ...)`/`render2d.frame(..., "assets/atlas.png", 0, 0)` 字符串保持（Tick 1 `last_node=4` `x=4.133`，Tick 35 墙停 `x=8.600`，Tick 36..40 `last_node=-2`）、GPU 精灵像素 `[255, 230, 152, 255]` 随帧位移；坏类型 `image2d.png(123)`、非法宿主帧、缺失/损坏 PNG、`load_missing()`、冻结 `.a2r-assets.json` 清单篡改均具名拒绝，恢复原 `atlas.png` 后同入口恢复。
- **消费边界**：本节记录语言侧与 AutoUI driver 侧的 W-TOUCH / W-A2R 正式交付；UI-103 自身的完整 V-S01..08 双端补格、AG023 离线冷包配方与最终签发仍按 UI-103 合同独立执行，不以本节替代。

**永久用例**：`auto-lang` `ace-native` `acmod_plan1193_topdown_touch.rs`（3 例）与 `acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5`、`ace-a2x-rust` `plan1193_a2r_topdown_png_and_touch.rs`（3 日常零 `rustc` + 2 显式 `#[ignore]` `rustc` cdylib）、`ace-a2x-ts` `tsrej_03_age_instance_dispatch_and_image2d_are_named_rejected`；`auto-ui` `autographics-auto-driver` `tests/plan1193_topdown_ac_a2r.rs`（1 显式 `#[ignore]` 预构建准备 + 3 日常零 `rustc` 含真实 wgpu GPU 实跑）。

## 24. Platformer 2D 原生 A2R 独立发行（PLAN-1076）

Windows x64。交付版本：`auto-ui` `13dd5fc4b5`（分支提交 `3c59714c82`）、`age-examples` `f90952fd79`（分支提交 `1bf2aa3db1`）、`auto-lang` `b42d03503c`（直接消费既有 `ace-a2x-rust` 与 `PLAN-1191`/`1192` 基线）。

- **独立玩家与 A2R 构建链路（`auto-ui` `autographics-auto-driver` / `age-game-player`）**：
  - `player.json`（`age-game-player/1`）新增可选相对路径字段 `a2r_modules`（严禁 `..`/绝对路径/逃逸 exe 根，与 `ac_modules` 互斥）；配置 `a2r_modules` 时经 `Storage::load_project_for_ac` + `host.select_a2r_play_modules`（`Play::new_user*_mode(..., a2r=true)`，`Play::is_a2r()` 跨 Enter 重开保持），启动与每帧硬断言 `backend_name() == "a2r"`（零 AutoVM 回退）。
  - `app.rs` 读取 `world.a2rmod.json` 的 `abi`（`a2r.world/1`）与 `module_sha256`（兼容 `receipt["module"]["sha256"]` 与 `receipt["module_sha256"]`），在 `State::Faulted` 时优先暴露 `play.error`；`a2r_world.rs` 为 `rustc` 传递 `-C opt-level=2 -C debuginfo=0 -C strip=debuginfo --remap-path-prefix` 与 Windows `-C link-arg=/DEBUG:NONE`，使 `world.a2rmod.dll` 零 `autostack` 生产者路径泄漏。
- **G2-01..09 原生 A2R Oracle 与 6 源变异（`age-examples` `platformer_runtime.rs`）**：`NativeModules::{Ac, A2r}` 支持 `GAME2D_A2R_MODULES` / `GAME2D_BASE_A2R_MODULES`（与 `GAME2D_AC_MODULES` 互斥），全套 13/13 PASS（83.37s）及剥离 DLL 复验 `ac_g2_*` 5/5 PASS（10.89s），`node2d-lower` 真重生 + `--a2r-play-build` + `ac_g2_mutation_probe` 6/6 源变异（`gravity30`/`speed6`/`winatfirst`/`misscoin`/`wrongframe`/`resound`）全过。
- **AG028 便携 A2R 发行与仓外实证（`package_game_release.py --a2r-modules` / `verify_game_release.py`）**：产出 `platformer-2d-windows-x64-20261203-a2r-3f5d7dfd.zip`（23,851,582 B，`sha256: 29576c49ed68fa5275c2a3acdb5d14020fa3583d6bb7eb01ea46caf649d8a2fa`；内含 `age-game-player.exe` `3f5d7dfd...` 与 `world.a2rmod.dll` 421,888 B `7185e7a2...`、`a2r.world/1`、102 入口）；`verify_game_release.py --controls --qa-chain --play-win` 在生产者根不可见环境、`中文 目录`、只读根、10/10 篡改拒收（含 `corrupt-a2r-dll`/`corrupt-a2r-receipt`/`missing-a2r-dir`）、双修复重启、真窗 44100 Hz 音频 `--qa-chain` 与 60 Hz `--play-win`（HUD `3 -> 0`）一次性全过。

## 25. Platformer 3D 原生 A2R 独立发行（PLAN-1077）

Windows x64。交付版本：`auto-ui` `5c55de8fba`（分支提交 `97c4d7b5fd`，SDK overlay 675 基座 + 1934 overlay 零漂移对齐 `auto-lang e314e67b82`）、`age-examples` `b97e60297c`（分支提交 `aa0e895c1f`）、`auto-lang` `e314e67b82`（零额外代码改动）。

- **独立玩家与 A2R 构建链路**：直接复用 §24 落主的 `age-game-player` `a2r_modules`（`a2r.world/1`，零 AutoVM 回退）、`a2r_world.rs` 剥离调试路径与 `package_game_release.py --a2r-modules`，将未改原 Platformer 3D 产品闭包编译为 `world.a2rmod.dll`（448,000 B，`sha256: ec884e3d874b51f8c8d19dd11b5e608db5ca14df56450a34e15c716d78fce12e`，102 入口，0 `autostack` 路径泄漏）。
- **G3-01..08 原生 A2R Oracle 与 6 源变异（`age-examples` `platformer3d_runtime.rs`）**：`NativeModules::{Ac, A2r}` 支持 `GAME3D_A2R_MODULES` / `GAME3D_BASE_A2R_MODULES`（与 `GAME3D_AC_MODULES` 互斥），全套 **13/13 PASS**（61.48s，覆盖 3 币+终点胜与 PCM16 逐样本对账、陷阱/坠落败、早到终点不胜、单跳轨迹、20 局 Enter 轮换与释放、坏资产恢复、保存/重开/另存往返、GLB 外置 `Textures/colormap.png` 断纹理拒收与恢复、真 3D 轨道拖动误投相机偏离）；6/6 源变异经三步重生（`node2d-lower -> resource_meta -> node2d-lower --resources`）+ `--a2r-play-build` + `mutation_probe`（`gravity30`/`speed6`/`winatfirst`/`nodespawn`/`wronghud`/`extrawrite`）全过。
- **AG028 便携 3D A2R 发行与仓外实证**：产出 `platformer-3d-windows-x64-20261203-a2r-2b796b69.zip`（23,942,398 B，`sha256: d5ce837bac286787ef22bba4310ee0285362707d1f6b6ae5e1250fc7d04fb517`，27+1 文件；内含 `age-game-player.exe` `2b796b69...`）；`verify_game_release.py --controls --qa-chain --play-win` 在生产者根不可见环境、`中文 目录`、只读根、10/10 篡改拒收（含 `corrupt-a2r-dll`/`corrupt-a2r-receipt`/`missing-a2r-dir`）、双修复重启、真窗 44100 Hz 音频+轨道拖动+滚轮缩放 `--qa-chain` 与 60 Hz `--play-win`（HUD `3 -> 0`）全过。

## 26. 定长 store model 字段（PLAN-1348）

store model 声明为 `[N]T` 的字段是定长数组，不是 List：组件初始化、事件中的整体赋值必须恰为 `N`
个元素（否则 `source.array-length`），`push`/`clear` 等改变长度的调用被拒绝（`source.array-size`），
按元素读写照常。恢复的模型同样保持长度。写成 `[]T` 的字段行为不变。语义总则见
[fixed-length-arrays](../auto-semantics/fixed-length-arrays.md)。

