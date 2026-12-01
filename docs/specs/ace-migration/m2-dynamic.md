# ACE 动态值对象反射与通用闭包（M2-A 切片）

> PLAN-964；实现位于 `experimental/ace/grammars/auto-source.at`（object-lit/nil-lit/索引步/if-cond 子规则）、
> `core/src/source/fstr.rs`（编译前文本变换）、`core/src/source/{cst/project.rs,ast,resolve,typecheck,adapter}.rs`
> （对象/nil/可调用/闭包×对象）、`core/src/{descriptor,verify}.rs` 与 `core/schema/{closures,numeric}.atom`、
> `lowering/src/hir_adapter.rs`（ObjectNew/Get/Set、TextDisplay、MirConst::Nil）、`av-core`（Value::Object/
> Nil/External、DynType 扩展、opcode 0x3D/0x3E/0x3F）、`native`（mn TextDisplay/FStr 车道 + CRT stub）、
> `a2x-{rust,c}`（a2x_str_display_i32/record-text 装配）、`av/src/bin/av-worker.rs`（aggregates-source recipe）。
> 本文件只记录**已验证**的支持、接口、拒绝与边界；未列入的能力不视为已支持。语义基线为 959 分母
> L-16/L-20/L-21/L-22/L-23 与本包 T-01 冻结表（计划 §9 收据），四端按原支持域矩阵
> （AV 全能力；native/a2r/a2c 仅 FStr/闭包族，对象/动态面具名拒）。

## 支持入口与身份

动态面经 `ace_core::source::compile_aggregates_source`（对象/nil/FStr）与 `compile_closures_source`
（闭包×对象）显式进入；FStr 为**编译前门文本变换**（`f"…"` → `__fstr(…)` 链，无独立 f-string token），
插值段由主解析器解析，表达式段源序求值恰一次（TextConcat 链左结合）。worker 消费入口新增
`ac-av/aggregates-source-run-v1` recipe（aggregates 前端 → closures 族 lowering/runtime，`av.closures/1`
身份）；closures-source 冻结表扩展 D01/D02。显示转换 I32→十进制归本包；其余类型/格式算法归 972。

## 能力

| 能力 | 支持 | 语义 |
|---|---|---|
| 对象（L-16/L-20） | ✓ | `Value::Object(Rc<RefCell<ObjectData>>)`（有序 key→Value，插入序）；`MirType::Object{elem}`；MIR ObjectNew/ObjectGet/ObjectSet；`VT::Object(elem)`，字面量字段同型冻结，异型 `source.object-elem` 具名拒；`let o2 = o1` 为 Rc 别名（共享），写经任一名可见 |
| 对象索引读写 | ✓ | `obj["y"]=200`/`obj[k]=300` 动态字符串键；缺键读运行期 trap `av.dyn.object-missing`（拒绝合同，非静默 nil）；upsert 旧值 drop 恰一次 |
| 循环策略 | ✓ | 自插/可达同 cell 插入在 ObjectSet 以 `Rc::ptr_eq` 确定性拒（`av.dyn.object-cycle`），不建 GC；共享 cell 最后 owner 释放（Rc），无环即无泄漏 |
| nil/null（L-21） | ✓ | `nil` 与 `null` 均为 Nil 字面量（PLAN-053 统一）；`Value::Nil`（零宽，与 Unit 区分）；`MirType::Nil`/`VT::Nil`/`DynType::Nil`；let 可绑定；对象 elem=Nil 可存读；`==`/`!=` 仅 Nil 对（恒真/恒假常数化）；其余算子 `source.nil-op` 具名拒 |
| 可调用值（L-22/L-23） | ✓ | `DynType::Callable`：pack 收 `Value::Closure`（仅声明 Callable 时放宽白名单）；对象 elem=Closure 可持闭包，`obj["twice"](3)` = ObjectGet→闭包→CallClosure（callable/member/index 派发）；命名顶层函数非一值对象（`source.fn-as-value` 具名拒，延后续；**PLAN-1081 起 Auto 面例外**——自由函数名值位=零捕获闭包，见文末 PLAN-1081 增量） |
| 类型标签 vs 推导失败（V-01） | ✓ | DynType 标签 = 值实际类别（describe()）；错 tag take/is 为运行期 trap/Err 携 expected/actual 标签；源级推导失败 = 具名源诊断（`source.object-elem`/`source.nil-op`），两者不同态 |
| 通用闭包捕获（source02） | ✓ | factor=3 捕获 + HOF，新例核 `[3,6,9]`（非只 len）；捕获对象 = Move（Rc 共享），两闭包共享更新可见；List `map` 不在 962 集合面——显式循环+闭包调用替代（具名裁定） |
| FStr（L-22） | ✓ | 插值表达式源序求值恰一次；I32 显示归本包；文本部分认任意 Str/StrOwned；`f"…"` 内 `&&` 链 lowering 边见 D-964-C1 |

## INT-1026/IF-VAL 交接（通用外部值）

`DynType::External{ provider, kind }` + `Value::External(Rc<RefCell<ExternalCell>>)`：外部值/可调用值
中立载体。**不持 PyO3、不自建第二资源账本、不依赖 1026/967 runtime**；retain=clone（Rc 增 owner）、
drop=最后 owner 释放钩子恰一次（独立 provider 测试见证）；别名/参数返回/分支/循环传引用保身份；
错 kind 拒（DynTakeError 标签）；活外部值**不可** portable freeze（`av.dyn.unsupported` 具名拒）。
外部 kind 与引用 cleanup 钩子消费现有中立 foreign-contract 事实；反射派发只依赖实际值类别与受管操作。
provider 为测试内独立 owned-resource/callable 提供者，无 Python/torch。

## 四端支持域矩阵

| 能力 | AV | native(mn) | a2x-rust | a2x-c |
|---|---|---|---|---|
| 对象/动态键/nil | ✓ | `mn.object-unsupported` 具名拒 | 不在域 | 不在域 |
| 闭包（Move 捕获） | ✓ | ✓（MnDriver closures 车道） | 不在域（无闭包 emit） | 不在域 |
| FStr（TextDisplay/显示） | ✓ | ✓（`ac_rt_own_display_i32`） | ✓（`a2x_str_display_i32`） | ✓（`a2x_str_display_i32`） |
| INT-1026 外部值 | ✓ | 不在域 | 不在域 | 不在域 |

## 拒绝与边界（具名诊断）

`source.object-elem`（对象字段异型）、`source.nil-op`（nil 参与算术）、`source.fn-as-value`（函数项为值）、
`av.dyn.object-missing`（缺键读）、`av.dyn.object-cycle`（自插/可达同 cell）、`portable.unsupported`
（活外部值 freeze，portable 命名空间具名拒——§5 冻结措辞 `av.dyn.unsupported` 为命名空间笔误，D-964-C2）、
`mn.object-unsupported`（mn 面对象/动态）。已知拼写债：D-964-C1
（`&&` 链 f-string 条件 lowering 的 `mir.uninitialized-read` 边；单独 `if` 形为规范语料）。

## 四端证据

AV：`dynamic_objects_964` 10 腿（对象读写 600/nil 别名 20/可调用 9/HOF 369/fstr 42 + 缺键 trap 70 +
两个 resolve 诊断）+ `int1026_external_964` 4 腿（drop 恰一次/错 kind/活对象 freeze 拒）。native：
`dynamic_964` 4 腿真 PE（fstr 42、闭包 Move、对象面具名拒）。a2x：`dynamic_964`（Rust+C 双腿 fstr 42）。
语言侧 case 组 `case-ace-m2-dynamic-964` 8/8（aggregates-source + closures-source 车道）。并集
`cargo t auto-val ace-source ace-semantics ace-av ace-native ace-a2x ace-runtime case-ace-m2-dynamic-964`
最终轮无计划归因红（环境红具名：char-multi 词法 ×6、`__CxxFrameHandler3`/`_fltused` lld 链接 ×19——
mn 车道 CRT stub 为净改善；ace-a2x meter infra flake）。

## PLAN-1079 文本面事实（AVP-01，2026-11-19）

- `print(str)` 每次调用恰追加一个 `0a`（[source-console-output](../auto-ac/source-console-output.md)），
  因此 FStr 的"源序求值恰一次"可由父侧 exact stdout 观察：`f"${left()}${right()}"`
  配 `left`/`right` 各打印一字节 → 期望 `A\nB\n`（反序得 `B\nA\n`，重复求值多字节）。
- 嵌入 NUL 是普通文本标量：`"A中😀\u{0}"` 的 `len()`=4（标量数）、
  `len_bytes()`=9（UTF-8 字节）；`char_at` 按标量索引、`to_codepoint` 观测标量值；
  C 字符串实现会得 3/8，故两组长度共同钉住"带 NUL 的视图"。
- `Str` 与 `str` 字面量的相等比较在普通 Auto 面可用（`f != "v=42"` 实测）；
  i32 显示为十进制 ASCII（含负号的 `-`）。
- **具名边界**（同 `../auto-av/language-parity.md` §5.3）：`char.to(Str)` 装箱、
  计算借用视图局部量（`slice` 结果）与 `str` 形参收 owned 实参不在 aggregates
  面，owner PLAN-975/1086。

## PLAN-1081 增量（2026-11-20，Auto 面函数值）

普通 Auto 面命名自由函数项可作为受检值（零捕获 `CreateClosure`：let/实参/返回/容器槽、同 fn 多点引用、递归/互递归无捕获；入口 `main` 与嵌套项仍拒）；lambda 进入 Auto 面（块体/捕获/多次调用/borrow 直调-vs-逃逸拒/退出 live=0）；嵌套 fn 项 mangled 提升 + Rust no-capture 语义（`bind/source.nested-fn-no-capture`）。下游：空 env 例外两条 lambda MIR 不变量；`MirType::Closure` 入 collections 元素域；`check_push_value` 认闭包/克隆 rvalue；Unit 普通调用 dst=Unit（D-04 后 void-fn-被调缺口）。冻结窄面行为逐字节不变。规范事实详见 `docs/specs/auto-av/language-parity.md` §6.5。

## PLAN-1084 增量（普通 Auto 面）

普通 Auto 对象字段和异构列表元素经 Checked HIR 及 MIR 的 DynPack、DynIs、DynTake 保存和恢复实际类型。该形状经 AV 的 `av.language-values/1` 准入。对象的文本、int、bool 键在查找、顺序和便携表示中保持身份；已存在的键以原位置替换值。可达引用环在写入前具名拒绝，共享无环引用仍可观察同一单元。深复制为每次出现建立独立单元，并按原遍历预算和取消路径停止。

便携 v1 保原始文本键布局。含 int 或 bool 键的纯值对象树使用 v2，恢复时检查键域、顺序与重复键。便携域保纯值树约束，共享图、活 provider、嵌套 Dyn 包装给具名拒绝。普通源的运行时标签恢复走 DynTake。配额预检与错误退出的生命周期经实际 AV 验证，详见 [PLAN-1084](../../plans/archive/1084-av-parity-dynamic-objects-and-null.md)。

## 受检 AGE 的动态等值（AutoUI PLAN-116）

两个操作数均为 `Dyn` 时，`==` 和 `!=` 从左到右各求值一次。右操作数包含条件表达式时，在左操作数求值完成后才执行右侧选中的分支。两个运行时标签均为文本时，按文本内容比较。其余组合沿用整数比较，不能取出整数的操作数触发 `DynTypeMismatch`。受检 HIR 等值表达经 MIR 标签测试实现此分派，受检 AGE 的 JavaScript widget 生成采用同一规则。

## 动态行：装法、读侧容忍与无损加宽（PLAN-1153，2026-11-29）

AGE 包面的无类型列表（`List`）里，行有三种装法，来源决定：模型字面量与对象字面量是**裸对象**；从记录元素列表复制出来的行是**装箱的记录**；记录元素列表自己的元素是**记录**。原语言把它们当同一种行，受检面此前按来源分别拒绝。现行规则（用例 `experimental/ace/crates/av/tests/cases/plan1153_dynamic_rows.rs`）：

- **读侧按目标类型呈现，装箱值的表示不因读而变。** 装箱的记录被取成对象时，按描述符的字段名逐字段（装箱）呈现为对象；同一值取回记录类型仍是原来的记录。曾试行"装箱时把记录转成对象"，使记录经动态列表中转后取不回记录类型，已撤。
- **取对象时接受裸对象**（与 `ObjectGet` 既有的容忍一致）；**裸对象元素在物化成 `List` 参数的元素时装箱成 `Dyn(Object)`**（行里嵌套的 `children` 列表交给 `List` 形参）。
- **推入记录元素列表时按来源值分流**：记录原样推入；对象按声明字段投影成记录；`Dyn` 按是否装对象分支。
- **动态数只做无损加宽**：`I32 → F32/F64`、`F32/I64 → F64`；收窄（浮点交给 int 形参）保持 `DynTypeMismatch` 陷阱。
- **共享 store 的值模型携带对象行**：按条目序以（标量键，值）成对传输，恢复成对象并按布局装箱；此前 `List` 字段一有行就以「值与受检布局不符」挡住同步。


## 受检元素视图的显式 owned 取得（PLAN-1177，2026-12-01）

AGE 面（包面与组件事件面）的整元素记录视图是只读借用。取得独立 owned 值的拼写是
`list[i].clone()` 或 `row.clone()`：受检为 `RecordClone` 深拷贝（owned 字段逐个 clone、
标量复制），可落在 owned 局部或 owned 元素槽；源元素保持原位，列表顺序与值不变，取得后
即使 `remove(i)` 掉源元素，副本仍持有自己的文本。`remove(i)` 仍是元素转移的既有通道。

隐式把整元素视图当值绑定、存进 owned 槽或 `return` 仍按 PLAN-1146/PLAN-962 具名拒
（`source.view-escape` / `source.move-required`），文字列表槽保持元素型拒绝（`List<Str>`
不收记录或记录副本）。TextRecord 面既有的记录 `.clone()` 与 collections／窄面行为不变。

证据：`ace-core::plan1177_owned_view_elements`（7 例：显式副本正例、隐式绑定／文字槽／
return／异型槽负控）；`ace-native::acmod_state_lane` 的
`a_whole_element_record_view_clone_is_an_independent_copy`（真 PE：`.clone()` 后 `remove`
源元素，副本仍读自己的文本；下一元素仍为 `beta`）与两条前门负控。为让元素视图副本在状态根
车道成立，元素读桥按目标记录类型逐字段解包记录节点（标量直拷、owned 文本
`mn_coll_str_copy`＋`ac_rt_own_from_lit`、嵌套记录递归、嵌套列表 `mn_coll_clone`）。
