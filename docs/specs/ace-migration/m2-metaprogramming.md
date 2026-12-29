# M2-A 编译期执行：宏、元数据与目标条件（PLAN-966）

> Status: active（2026-11-14，PLAN-966 A 片交付）。
> 实现：`experimental/ace`（`grammars/auto-source.at` 的 `packages-ct` 面、`core::source::{ast,cst,packages}`、`source-query` store、`av` 产品腿）。
> 前置来源：1043（`#in` 最小加载/装配）、936（标量 CT/元数据查询）、958（A2X worker CT 前门）。

## 范围

本文件沉淀 ACE 新前门（`packages-ct`）上的编译期执行面：项位 `#in/#if/#is/#for`、
语句位 `#if/#for/#is`、宏 `#name(args)`，以及它们共享的目标事实域、预算、诊断与身份规则。
它扩展 1043 的"最小 `#in`"描述，不取代 1043 的装配/来源合同。

## 支持面（A 片，已验收）

| 位置 | 形态 | 语义 |
|---|---|---|
| 项位 | `#in sys is current { Windows -> use winio.plat  Linux -> use lnxio.plat }`、`#in sys { is/if/for … }` | 1043 来源；`#in` 建立选择域，内部 `is/if/for` 继承编译期属性（不重复 `#`） |
| 项位 | `#if cond { decl* } else { decl* }` | cond 为 CT bool；选中分支的声明/导入落回本模块 |
| 项位 | `#is expr { CONST -> use/decl … }` | 平台判别值等值选臂；**项位无 `else` 臂** |
| 项位 | `#for i in a..b { decl* }` | i32 计数展开，预算 1024 |
| 语句位 | `#if cond { stmt* } else { stmt* }` | cond 为 CT bool；未选分支不落语句 |
| 语句位 | `#for i in a..b { stmt* }` | 重复展开；循环变量只在 CT 谓词域可见 |
| 语句位 | `#is expr { pat -> { stmt* } … else -> { stmt* } }` | 值相等选臂；`else` 必须末位且至多一个；`->`/`=>` 均接受 |
| 语句位 | `#name(args…)` | 宏调用糖：投影为同名前门函数调用（`let __ace_macro_<源位置> = name(args)`），返回值按语句丢弃 |

未选分支只做 Text 阶段语法检查（语法坏仍报），不做绑定/解析；未选分支的平台库缺失不阻本目标绑定。

## 求值时机

全部在**装配期**折叠（`assemble_unit` 末尾、resolve 之前）：按显式目标事实求值，
不进入 VM、不做运行期判定、不生成运行期分支。折叠后 AST 不再含 CT 语句变体；
bind/resolve 两处 `source.cte.unfolded` 与 semantics 受控 Err 是防御性残留拒（正常路径不可达）。

## CT 谓词域

- 字面量：`i32`（越域 `source.cte.in-domain`）、`bool`（`true`/`false`）。
- 成员：`sys.<member>` 或裸成员名；命名空间仅 `sys`。
- 运算：`== != < <= > >=`（i32）、`&& || !`（bool）；`#if` 条件必须是 bool。
- 字面量/成员以外的形态按 `source.cte.in-expr` 拒。

## 事实边界

| 事实 | 来源 | 是否进装配身份 |
|---|---|---|
| `sys.current`（目标判别值）、`Windows`/`Linux`/`Mac` | 显式装配目标（`PackageAssemblyContext`） | 是 |
| `sys.host`（宿主判别值） | 编译进程 OS（**宿主事实，非目标事实**） | 是（同 target 换宿主会换身份） |
| `sys.arch`/`sys.env`/`sys.abi` | **无显式输入**：未注册成员按 `source.cte.in-name` 具名拒（不静默默认、不读宿主环境） | — |

arch/env/ABI 的正式来源分账：978（target triple/SDK）、967（FFI/ABI）、979（构建配置面）；
显式输入交付后按其事实扩面并更新本表。

## 预算与身份

- `#for` 迭代上限 1024（项位与语句级共用同一常量）；越界 `source.cte.in-budget`，诊断落在语句/范围 span。
- 装配身份 = 公共源 + 所选 provider 实现层 + 目标事实（backend/provider/target/availability/host）；
  未选 provider 层不入身份（1043 ASM-04）；平台臂的**未选模块**是普通编译单元，其源改动属相关失效
  （读取集型身份是具名债务，见 KNOWN-DEBT D-966-T05）。

## 诊断码

| 码 | 触发 |
|---|---|
| `source.cte.in-expr` | 非字面量/成员/受支持运算的 CT 表达式 |
| `source.cte.in-domain` | i32 字面量越域 |
| `source.cte.in-type` | 非 bool 条件；`#is` 匹配域类型不符 |
| `source.cte.in-name` | 未知 namespace 成员（含 arch/env/ABI 未提供事实） |
| `source.cte.in-namespace` | 限定名/臂限定符与 `#in` 命名空间不符 |
| `source.cte.duplicate-arm` | 等值重复臂；重复 `else` |
| `source.cte.else-position` | `else` 不是最后一臂 |
| `source.cte.in-budget` | `#for` 超过 1024 次 |
| `source.cte.macro-args` | 宏命名实参（不支持） |
| `source.cte.unfolded` | 防御性残留拒（bind/resolve） |
| `source.module-symbol` | 未知宏名/未知被调函数 |
| `source.module-missing` | 选中臂的模块缺失 |

## 宏合同

- 语句位 `#name(args)` 展开为同名前门调用，落卫生局部 `__ace_macro_<源位置>`（保留前缀，位置唯一）。
- 名称按普通模块作用域解析：未知→`source.module-symbol`；被调用者必须是函数；命名实参→`source.cte.macro-args`。
- 宏**不**做文本替换、不做 legacy VM `Log.*` 隐式路由；目标专有发射归 967 及其目标 owner。
- `#name()` 不引入新语法面（无 `#name!`、无编译期块参数）。

## 元数据

`FieldCount`/`HasField` 查询（`cte.meta.fields/v1`）由 936 交付、958 worker 前门承载；
本前门通过 worker 消费同一合同（V-02 复用证据）。普通 AV 接受 `ct_field_count(Type)`、`ct_has_field(Type, field)`，使用对应记录在本次绑定中的字段事实。泛型参数作选择子时，先使用各个实例的具体记录，替换结果以函数实例和原源跨度定位。跨模块字段增加、改名或恢复会更新依赖查询。已证明只读取入参和字面量的独立闭合标量调用可维持自己的冻结槽。涉及外部声明的调用保完整源闭包身份。

普通 AV 属性按消费端路由，`#[test]` 进入 971，`#[api]` 进入实际 AV Web 服务，外库继续由 ABI provider 授权。详见 [PLAN-1092](../../plans/archive/1092-av-parity-attributes-and-metadata.md)。任意运行期反射、字段遍历和自动 serde 仍是各自的后继能力。

## 阶段分账

A 片（本文件）已验收；B 片（985 承接）未开工——不得据本文件宣称 B 已支持。

## 证据

- core：`source::packages::binding::plan966_tests`（15 例：bool 谓词、预算、V-09 反例、生成声明/常量、`#in`+宏、namespace 不泄漏）。
- store：`modules::packages_store::tests::plan966_ct`（4 例：目标切换新身份、同输入复用＋选中失效、失败保旧/恢复、namespace 不泄漏）。
- 产品腿：`av::conformance::plan966_ct_product`（2 例，AV/native/A2R/A2C/A2PY 独立 oracle 112/222 与 10/20）。
- 复用：936 `cte_schedule_meta_*`、958 `worker_ct_frontdoor_958`、1043 `stdlib_assembly_1043`/ASM-04。
- 终审并集：`cargo t ace-syntax ace-source ace-semantics ace-comptime ace-artifacts ace-av ace-native ace-a2x`（run-peuyj69x；ace-native 唯一红为 Linux/WSL 裁定排除项）。

## 来源

`docs/plans/archive/966-ace-m2-metaprogramming.md`（归档）；`docs/specs/ace-migration/m2-denominator.md` L-32..L-36；
`docs/specs/auto-lang/comptime/design/hash-syntax.md`。

## 普通 AV 接面（PLAN-1091）

普通 Auto 前门复用本版装配选择，涵盖单文件的声明和语句，以及包闭包里的受检导入。AV worker 以本地 AV 目标作为显式装配输入。包绑定也接受调用方给的 `PackageAssemblyContext`，目标选择读取 `sys.current`，编译宿主事实由 `sys.host` 单独提供。两项事实参与包输入身份。原 `packages-ct` 和其他窄面沿用原多后端合同。

普通 AV 的 `#{expr}` 在装配和实例化后由 source-cte 服务，再交共享类型验证。前门要求 `ac.source.cte.scalar/v1`，元数据仍受原授权控制。冻结的 AV 表面值使用 `int/i32` 与 `bool`。本地 AV 把四个日志宏投影为受检的控制台操作，其他 `#name(args)` 走普通函数绑定。装配有选择跨度，CT 失败带 demand 源跨度。具体行为和验收范围见 [PLAN-1091](../../plans/archive/1091-av-parity-comptime-and-macros.md)。

## 单文件 Auto 的有界记录生成（Autustry PLAN-012）

普通 `compile_language_source_with_metadata` 入口接受一个独立可见具体记录上的单个 `ct_fields`。例如

```auto
#[ct_fields("{type}View", "c{index}_{field}", "Packed{type}", "p_{field}")]
type Reading {
    value int
    valid bool
}
```

每两个位置字符串给出一轮的记录名和字段名。第一轮读取原记录，下一轮读取刚生成的记录。类型模板仅可插入 `{type}`，字段模板另可插入 `{field}`、从零开始的十进制 `{index}`。按当轮声明顺序枚举，保留解析后的字段类型、只读性和原字段跨度。例中产生 ReadingView.c1_valid 和 PackedReadingView.p_c1_valid。原记录与各轮记录都参与普通绑定和类型检查。输出只含字段，不继承方法和 spec。源输入的别名和泛型投影先完成。随后在标准库依赖分析、函数实例化和标量 CTE 前展开，标量查询能读取产物。运行期没有反射入口。

- 每次展开都要求 `cte.meta.fields/v1`，缺失报 `source.cte.meta-capability`。标量表达式另需原权限。普通无标注程序无新增权限。普通 Auto 包的扩展见下节。AGE、只返回 Program 的编译桥不接受此标注。泛型模板不能充当输入记录。
- 每个标注 1 至 8 轮，每文件新增至多 64 个记录、2048 个字段。每个解码后模板至多 256 字节、结果名至多 128 字节。超限报 `source.cte.budget`。生成名须为 ASCII 标识符，禁止单独的下划线与当前 Auto 扫描器的关键字。未识别的占位符、非法名报 `source.cte.name`。空记录也会验证模板。
- 新记录名不能占用已有声明（含投影消除的别名、泛型记录和 spec）或其他输出名。字段在单个记录内不能重名。冲突报 `source.cte.duplicate`。任一轮失败都不提交新增声明。生成错误指向原标注，使用错误由普通检查器报告。
- 这是声明级的受限字段遍历。未开放用户宏、任意 AST 写入或不限轮次的递归。方法合成另需显式规则。覆盖见 `ace-core` 的 `source::record_expansion::tests` 和 Autustry 的 `tests/cte/records.py`。

## 生成字段读取方法与跨文件记录（Autustry PLAN-013）

`ct_getters("get_{field}")` 必须与一个 `ct_fields` 或 `ct_from` 放在同一记录声明上。每个输出记录的每个字段各生成一个只读实例方法。方法名可插入输出记录的本地名称 `{type}`、生成后的字段名 `{field}` 和零起始 `{index}`。返回类型与字段一致，方法体为普通的 self 字段访问与返回。以字段 r_value 为例，效果相当于 `fn get_r_value() int { return .r_value }`。方法不接受显式实参，读取调用者实例。单独使用 ct_getters 时不复制原记录的方法。冲突报 source.cte.duplicate，拒绝隐式覆盖。写入和受限方法体重写另见下一节。

普通 Auto 包的模块源可使用以上标注和下列导入规则。A 文件可以由 `#[ct_fields("{type}Row", "r_{field}")]` 在公开 Reading 上产生 ReadingRow。B 文件写成

```auto
use a.ReadingRow as Input
#[ct_from("Input", "{type}Wire", "w_{field}")]
#[ct_getters("read_{field}")]
pub type WireRule {}
```

WireRule 为普通空规则记录，InputWire 是编译器声明的新记录。若 Reading 具有整数 value，则 C 文件可导入 b.InputWire，构造 w_r_value 并调用 read_w_r_value()。规则以本地显式导入名替换输入模板的 `{type}`。类型身份由正常包绑定确定，输出可见性跟随规则记录。不按路径搜索私有声明，不能把本地记录冒充导入或在 provider 实现层单独声明规则。

包先预留输出名与导出，再校验导入与别名。模块符号和字段类型绑定后按已就绪的依赖逐轮填充，在包级单态化与普通类型检查前完成。跨文件复制保留来源的名义类型身份、字段跨度与只读约束。完整产物以绑定后扁平程序为准，模块语法清单中的跨文件输出只登记名字。环报 source.cte.cycle。未绑定、私有或非法输入由模块绑定器或 source.cte.record 拒绝。任一错误拒绝整个包，不发布半成品。

复用字段能力与模板限制。包内所有生成规则合计上限 64 个新记录和 2048 个新字段，路径上每次本地变换和跨模块变换均占一轮，最多 8 轮。按字段生成的访问器数量受以上字段数限制。普通无标注程序无需新增能力。首批覆盖单文件和包 AV 的值字段与嵌套记录，其他宿主与后端未验证。

## 生成写入方法与重写已有实例方法（Autustry PLAN-014）

普通 Auto 记录在已有的一个 ct_fields 或 ct_from 规则上，可分别增加一次 ct_setters 与一次 ct_methods。ct_getters 仍然可选。每轮先产生字段，然后按 getter、setter、选中方法的顺序检查并生成成员。相同名称的字段与方法或多个输出方法会触发 source.cte.duplicate。规则失败不发布部分变换。未指定方法标注时保留原有行为。

### 字段写入

`#[ct_setters("set_{index}_{field}")]` 使用与 ct_getters 相同的命名上下文、模板限制、字段能力和所有者。每个可写字段生成一个 mut 实例方法，接受一个字段原类型的值参数 value，直接给当前实例的对应字段赋值，返回 void。只读字段不生成 setter，后面的字段仍按包含只读字段在内的原序号编号。没有可写字段时也会检查模板。对不可变接收者、错误实参的调用沿用常规检查。

### 选择与组合

```auto
#[ct_fields("CounterRow", "r_{field}")]
#[ct_setters("set_{field}")]
#[ct_methods("update", "increase", "scale")]
type Counter {
    amount int
    mut fn increase(delta int) void { self.amount = self.amount + delta }
    mut fn scale(factor int) void { self.amount = self.amount * factor }
}
```

对 CounterRow 实例调用 update(2) 的语义是先将实例的 r_amount 加 2，再把该字段乘 2。方法体直接包含两条赋值。先为实例的 r_amount 写入 5 时，调用后得到 14。ct_methods 需要同时授予 cte.meta.fields/v1 与 cte.meta.methods/v1。仅有前者时报 source.cte.method-capability。同时未使用 ct_methods 和 ct_merge 时不要求后者。

- 第一个位置字符串给出新方法的字面标识符，其后是一至八个互异的源方法名，不能用模板。所有源方法必须属于当前输入记录且有唯一实现。每轮每条记录规则至多生成一个这样的结果方法。独立的每轮 getter 和 setter 仍受字段数限制。
- 单个只读实例方法必须显式返回 int 或 i32，方法体仅一条 return。可变方法必须返回 void 或省略返回类型，方法体为非空的直接字段赋值序列。多个输入仅允许相同参数个数的可变方法，按列出的顺序依次写入，后续语句可读到前面写入的值。每个源方法接受零或一个 int 或 i32 普通值参数，不能带默认值。参数按位置统一命名为 value，结果的整数签名使用 int。
- 语句中的表达式支持整数常量、该参数、当前实例的直接整数字段和二元加减乘。字段按投影前后的声明位置映射。赋值限可写字段。重复选择报 source.cte.duplicate。缺失或歧义的方法、静态或泛型方法、原型、签名不符、非整数计算、局部变量、任意调用、控制流或多个返回值实现均不在支持范围，拒绝生成。方法体限制报 source.cte.method。生成节点使用规则的源位置。
- 单个结果最多 128 个语句及表达式节点，表达式根深度为 1，最深 32。直接读取字段作为一个叶子，赋值目标不单计。超限报 source.cte.budget。连续本地轮次先组合，再延续上轮同名输出方法并重写字段。ct_from 仅从显式导入的实际类型选取可用的方法，不能借用先前未投影的方法。

ct_methods 变换发生于语法树展开和包绑定，普通 AV 消费结果。不执行用户宏，不输出 Java 源码，不定义自动优先级或超出上述子集的源码复制语义。

## 跨组件实例方法选择与合并（Autustry PLAN-015）

普通 Auto 包可以在同一个空规则记录上使用一次 ct_from 和一次 ct_merge。ct_from 指定共享布局和字段投影方式。ct_merge 指定一个要生成的方法和一组实际导入的组件。需要同时授予 cte.meta.fields/v1 与 cte.meta.methods/v1。可以同时生成 getter 和 setter，不可和 ct_methods 混用。已有 ct_methods 的范围与限制不变。

```auto
use z_layout.Counter
use z_right.Beta as A
use z_left.Alpha as Z

#[ct_from("Counter", "Packet", "p_{index}_{field}")]
#[ct_merge("apply", "step", "A", "0", "normal", "", "Z", "0", "normal", "")]
pub type PacketRule {}
```

第一个名字是输出方法，第二个是各组件中同名的源方法。每组四个位置字符串依次是导入的类型名、有限 f32 优先级、模式和依赖清单。输出、源方法和组件名都是字面标识符。优先级字符串最多 64 字节。依赖清单以 ASCII 空白分隔，按本规则内的导入名解析，空串表示无直接依赖。最多 8 个组件，每项最多 8 条直接边和 1032 字节的依赖字符串。模式 normal 参加普通选择，replace 参加选择并要求唯一胜者，support 只参与依赖计算。至少有一个参与方法选择的组件。

### 名称与选择顺序

1. 布局和组件都必须显式导入并解析为具体记录。布局本身可作为一个组件。不同别名若绑定同一实际组件，不得重复选择。包绑定器等待布局和所有组件准备好再处理输出，按最长依赖路径累加轮次。沿用 8 轮、64 个记录和 2048 个字段限制。
2. 每个参与者必须有唯一对应实现，不能是泛型、脚本、原型或测试方法。所有参与者须匹配同一接收者与相同参数个数，先检查签名再裁决。允许零或一个普通整数值参数，不允许默认实参。只读方法显式返回 int 或 i32。可变方法返回 void 或省略返回类型。生成时把 int 与 i32 统一为 int。
3. 全部是普通可变方法时，依次按优先级和组件的原始简单名升序排列。示例中 Alpha 先于 Beta。若排序键完全相同，报 source.cte.ambiguous。存在 replace 或需要返回值时，只取优先级、替换标志、不同的传递依赖总数按字典序最大的实现。若最高项并列，同样报歧义。优先级比较保留负零与正零的区别。图中重复边和公共祖先只计一次，拒绝缺失节点和依赖环，不自动补基础组件。
4. 仅重建选中的方法体。按组件字段名定位共享布局，再按布局位置找到投影字段。只允许直接读写整数实例字段。写入要求组件和布局均可写。目标方法不能和其他生成成员重名。组件不是运行时实参。导入失败、重名、歧义或不支持的体均不会产生可执行的部分结果。

### 作用域与提前退出

支持带初值的 let 和 var、局部赋值、直接字段写入、嵌套 if/else、整数与布尔字面量、整数加减乘和六种整数比较。局部变量按词法作用域重新命名，参数按位置绑定。可变方法的无值 return 仅结束所属组件。该组件已经写入的状态对下一组件可见。只读方法的带值 return 直接返回最终结果，所有路径都须返回。未包含输入循环、任意调用、自由变量和通用方法搬运。

每个合成方法最多 256 个语句与表达式节点，含新建的单次循环和必要的退出。简单字段读取计一个叶子，赋值目标不另计。表达式和块深度各限 32 层，根为 1。超限报 source.cte.budget。组件与图错误分别使用 source.cte.component、source.cte.cycle，方法不兼容使用 source.cte.method。生成错误定位到本模块的规则，用户自行声明的语句仍由普通入口检查。普通 Auto 的 void 函数与脚本仅在仍有落空路径时补末尾返回，手写不可达语句继续由验证器拒绝。

前端与 HIR 验证根据每个 break 的目标保留相应循环的继续路径。continue 不产生循环出口。无异常展开且位于块末的循环，在中间代码中由第一个跳出该循环的 break 创建出口块。此行为同样用于普通手写循环。ct_merge 只在内部生成单次循环，不接受源组件自带的循环。

## 按组件类型自动生成实体（Autustry PLAN-016）

普通 Auto 包中的 ct_entity 规则生成一个普通具体记录。ct_merge 原有的显式布局与分组方式保持可用。自动规则不要求手写最终布局、可达组件的完整清单或生成方法的名单。它在包绑定阶段执行，需要 cte.meta.fields/v1 和 cte.meta.methods/v1。

在 parts.at 中声明组件。

```auto
#[ct_component("base", "")]
pub type Log { visits int }

#[ct_component("normal", "")]
pub type Reading { amount int }

#[ct_component("normal", "amount visits", "add", "1", "normal")]
pub type Adjust {
    source Reading
    amount int
    visits int
    mut fn add(delta int) void {
        self.amount = self.amount + delta
        self.visits = self.visits + 1
    }
}
```

在 model.at 中只选择根。

```auto
use parts.Adjust as Root
#[ct_entity("{type}Row", "Root")]
#[ct_getters("read_{field}")]
#[ct_setters("write_{field}")]
pub type Rule {}
```

在 main.at 中导入并使用生成的记录。

```auto
use model.RootRow
fn main() int {
    var row = RootRow { amount: 2, visits: 0 }
    row.add(5)
    return row.read_amount() * 10 + row.visits
}
```

结果是 71。source 字段指向 Reading，表示对该组件的依赖。visits 来自自动加入的 Log。实体中只存 amount 和 visits，没有 source、Reading 或 Log 子对象。

### 声明与身份

- ct_component 只标在包内公开具体记录上。第一个字符串是 normal 或 base。第二个字符串是以 ASCII 空白分隔的借用字段名，空串表示没有借用。其后可有 0 至 32 组三个位置字符串，分别是原方法名、有限 f32 优先级和 normal 或 replace。默认优先级为 0、模式为 normal。策略不改变方法名。每个字段和方法至多指定一次。方法策略和借用名必须指向可达组件自身相应的声明。
- ct_entity 只能用于空的具体规则记录。第一个位置字符串是输出名模板，后续 1 至 8 个字符串是显式导入的组件名。{type} 取第一个根在本模块的拼写。输出可见性随规则记录。可同时指定 ct_getters 和 ct_setters。不可在同一规则上再指定 ct_fields、ct_from、ct_merge 或 ct_methods。
- 根按真实导入身份绑定，重复选择相同符号（包括不同别名）报 source.cte.duplicate。组件中的记录类型字段经普通字段类型绑定后指向同一包的已标注组件。别名按普通类型注解规则解析，应避免 Iter 等保留的内建类型名。未标注或包外目标报 source.cte.component。每个 normal 组件还依赖本包所有 base 组件。递归展开依赖时多条路径只保留一个顶点和一份存储。显式或隐式环报 source.cte.cycle。

### 布局、方法与预算

1. 按绑定后的组件符号升序排列，组件内保持字段声明顺序。记录类型字段只连边。int、i32 和 bool 字段默认拥有存储。列为借用的标量字段不新增存储，按原名引用唯一拥有者。比较类型时 int 与 i32 等价，保留所有者的类型和只读标志。多个所有者报 source.cte.duplicate，借用缺少同类型所有者报 source.cte.ownership。
2. 先生成指定的访问器，只为可写字段生成 setter。然后按原名收集所有方法组。用 ct_merge 的兼容签名、排序与唯一胜者规则，包括没有当前方法的依赖顶点。只重建入选方法体，沿用局部作用域、提前退出、整数字段和语句限制。任何一次写入均须组件和实际字段同时允许。成员碰撞时报错。实体合成失败不发布部分类型。
3. 每个实体最多 8 个可达组件（含基础组件）和 32 个行为方法组，访问器单独按字段生成。方法优先级字符串至多 64 字节，借用列表至多 2048 个名字和 264192 字节。沿用 015 的方法体预算。标注中指定的标识符和经模板生成的名称（含实体字段和访问器）至多 128 字节，名称模板至多 256 字节。自动收集且未在策略中点名的方法保留普通 Auto 方法名，不另施加模板的 128 字节限制。包内生成总量沿用 64 个记录、2048 个字段和最长 8 轮。实体生成占一轮，其输出可以继续用于 ct_from。达到上限可用，超限报 source.cte.budget。

实体记录的实例化遵循普通记录构造和实例方法调用规则。本规则没有额外分配运行时类型编号、注册工厂或定义网络与存储格式。

## 包内实体注册与生命周期（Autustry PLAN-017）

### 声明和绑定

1. 在普通 Auto 包的空规则记录上使用 ct_registry。参数依次为输出记录名、历史编号字符串，以及 1 至 8 对显式导入实体名与活动名称串。参数均为位置字符串字面量。输出名和导入名采用组件规则中的标识符约束。不得混用其他记录生成规则或方法生成标注。要求 cte.meta.fields/v1 和 cte.meta.methods/v1 两项授权。沿用包的声明预留、轮次、类型和字段总预算。
2. 先按真实符号解析依赖，再等待所有 ct_entity 输出就绪。每个符号只可登记一次。手写同形记录、组件或后续投影不具备所需身份。与文件名、声明次序、导入别名无关。注册生成占一轮。每个登记项产生一个有类型的载荷字段，按 ID 升序排列，另有两个状态字段。访问以及值复制遵循普通记录规则。
3. 历史串用 ASCII 空白分隔 id=key 项。id 为 0 至 255 的规范无符号十进制，无前导零。每项的活动名称串同样按 ASCII 空白分割，首名为历史中已有的主键，后接至多七个别名。名称区分大小写，首字符为 ASCII 字母，后续允许 ASCII 字母、数字和下划线，别名还可含短横线。每名至多 123 字节。历史串至多 33024 字节，单项活动名称串至多 1032 字节。历史键和 ID 各自唯一。全体活动名不得重复，别名不得占用任何历史键，未启用的历史项不进入查找表。
4. 只校验当前声明。跨版本的编号保留、新增、退役和别名演进由应用维护。编译器不开文件、不分配新编号。缺少显式实体输入、主键缺失或清单格式非法报 source.cte.registry，重复与保留名冲突报 source.cte.duplicate，超预算报 source.cte.budget。沿用标注位置、参数、权限、记录及包依赖诊断。

### 生成的普通 Auto 方法

| 方法 | 语义 |
| --- | --- |
| 静态 id_for(name str) int | 精确匹配活动主键和显式别名，未命中返回 -1 |
| 静态 registered(id int) bool | 只接受活动编号 |
| 静态 create(id int) | 返回输出记录，未入组、所有载荷均为零值。只读 kind 存活动编号，未知、退役和越界统一为 -1 |
| 只读 class_id() int 和 is_added() bool | 分别读 kind 和 active |
| 可变 add()、update()、remove() | 无参数，返回 void。有效且未入组时 add 置 active 并调用加入钩子。有效且已入组时 update 调用更新钩子，remove 清除 active 并调用移除钩子。其余情形无作用 |

载荷字段名为 data_ 加主键。支持实体拥有的 int、i32 与 bool 标量，含只读字段。各活动类型同时占用空间。处理对应类型时，在局部可变副本上调用该实体已合并的同名方法一次，写回其载荷。没有同名方法时仅保留状态语义。同名方法若非无类型参数、无显式形参的可变 void 方法，报 source.cte.method。该规则不自动生成全局实例表、句柄、分组回收或序列化协议。active 和载荷是普通可写字段，调用方应通过生成入口维护状态。
