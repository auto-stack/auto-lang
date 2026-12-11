# ACE 组合数据结构与递归拥有资源

> PLAN-962；实现位于 `experimental/ace/grammars/auto-source.at`（aggregates profile 与聚合语法）、
> `core/src/source/cst/{project,kinds}.rs`（投影/原子）、`core/src/source/{ast,resolve,typecheck,adapter}.rs`
> （结构形状/脱糖/物化）、`core/src/verify.rs`（环检查）与 `collections_facts.rs`、
> `lowering/src/hir_adapter.rs`（不透明门控两阶段内联）、`av-core`（PLACE 视图读准入）、
> `native/src/{driver,collections_lower}.rs`（升梯/collections 发射）、`a2x-core/src/semantic_view.rs`
> （capability 区分+collections 族准入）、`a2x-c/src/seed*.rs`（位置字段名）、`a2x-store`（profile/族）。
> 本文件只记录**已验证**的支持、接口、拒绝与边界；未列入的能力不视为已支持。
> 既有 collections/closures/numeric 冻结面字节不变（822 一层元素域对旧面恒生效）。语义基线为 959
> 分母 L-06..L-19/L-48 与本包 T-01 冻结表（计划 §9 收据），四端同一矩阵（AV/native/a2x-rust/a2x-c）。

## 支持入口与身份

聚合面经 `SourceProfile::Aggregates` 显式进入：grammar `aggregates` 裁剪（numeric 全表面超集；
冻结面 scanner/裁剪字节恒等）。**准入键 = 文档级 capability `av.aggregates/1`**（emitter 盖章 →
MIR capabilities → mir_verify 白名单 → native/a2x 同键放宽）——旧面严格性逐字节保持。消费入口
`ace_core::source::compile_aggregates_source`（verify/lower 走 closures 族）；native driver 升梯
Aggregates 末位；a2x-store Aggregates profile → collections 族。

## 分母行支持（L-06..L-19/L-48）

| 行 | 支持 | 表示 |
|---|---|---|
| L-06 `.view/.mut/.move` | ✓ | `.view`=只读借用标记（record 参数默认即借用，771 语义；record 基检查）；`.mut`/`.move` 既有 |
| L-07 Hold | ✓ | `let hold x as v { }` 整局部形（v=块内名别名，块末失效；≥旧 MVP 等义——旧引擎自注无借用纪律）。裸 `hold` 拼写=具名待办（D-962-C1 同根因） |
| L-08 Box | ✓ | `Box<T>`=单元素 List 胞；`let b = Box(v)` let 位构造；**递归合法化**：`Node{next Box<Node>}` 经不透明边（List 字段）成合法递归，直 `next Node` 拒（环检查不含 List 边） |
| L-09 take | ✓ | `take(x)` ≡ Move 弃用别名（r-take 专用原子形；用户同名 fn 优先） |
| L-10 R01/03/04/07 | ✓ | 值拷贝/命名 ctor 乱序/深克隆/mut 写回（既有 record 域机器，聚合面全四行验证） |
| L-11 enum 三形 | 部分 | 载荷臂+unit 臂（既有）；scalar 显式判别值/homo 糖未加 |
| L-12 union | ✓ | tagged 安全联合（一字段一臂；非活动臂=is 守卫不匹配；旧 parser-only 故语义新定） |
| L-13 tag | 已退役 | `tag` 是普通标识符。旧式 `tag Name { … }` 在 `tag` 处报告 `source.legacy-tag-declaration`，提示改用 `enum`。 |
| L-14 grid | ✓ | `grid (c1,c2){[r..];..}` let 位脱糖列元组（每列 List+静态维检查：行等长/列名唯一/列内同型）；grid-kw 聚合面上下文关键字 |
| L-15 tuple | ✓ | `(T1,T2)`/`(e1,e2)`/`let (a,b)=e`——**零 schema 新面**：VT 结构内联（CollTables::tuples）+ adapter 物化匿名位置 record（`t_rec___tuple_<i>`，字段 "0".."n-1"） |
| L-16 array/List 字面量 | ✓ | `[e,...]` let 位脱糖 ListNew+Push；嵌套 List 准入（capability 键控）；空表=语法层拒；整元素读=**视图**（LIST_PLACE+PLACE_GET，物化全拒 `source.view-escape`） |
| L-17 Option/Result | ✓ | 既有+载荷域随元素域解锁（`List<Option<T>>` 等） |
| L-18 模式 | 部分 | is 臂单名+载荷（既有）；StructCover 嵌套/is 表达式→965 |
| L-19 range | ✓ | `for i in a .. b`/`..=b` 计数循环脱糖（**界需空格**：affix-num 最长匹配，具名边界）；值位 range 拒 |
| L-48 索引 place | ✓ | `xs[i]=v`（list-set 全合同：类型/视图拒/新右值转移/迭代中守卫）；位置式**读**=`.get(i)`（具名裁定 D-962-C1）；`xs[i].f=v` 嵌套写经 remove/view/read/reinsert 序列（既有） |

Map/Set：旧语言无此形（L-46 防凭空）；object 动态字典→964、typed 容器→946/972（经 963）。

`copy` 同样是普通标识符。资源的 Copy 分类和显式 `.clone()` 沿用各自的所有权语义。

## 资源与所有权

整元素视图（ElemView 空路径）为污染值：仅读穿透合法；let/assign/实参/push/return 物化全拒
（`source.view-escape`）。alias 临时槽不入事实释放表（属主 list 的释放级联）。递归经不透明边（List/Box
字段=固定大小句柄）合法；`record_reaches_self_through_opaque` 谓词门控 lowering 两阶段内联（非环模块
plain 路径字节恒等）。环检查（`verify.record-cycle`）对 collections 族全生效（V-04 缺口闭合）。

## 拒绝与边界（具名诊断）

`source.view-escape`（视图物化）、`source.grid-dims`（行≠列）、`source.grid-cols`（列重复/空）、
`source.grid-position`/`source.array-lit-position`/`source.range-position`（位置纪律）、
`source.hold-base`（非 record 基）、`verify.record-cycle`（直递归）。已知拼写债：D-962-C1..C5。

## 四端证据

AV：`aggregates_v_rows` 8 fixture + `aggregates_t01_probe` 21 腿（真全链+资源账）。native：arena-free
组合形真 PE 执行（mn driver）+ arena 形 admit/COFF 发射（collections 车道；递归 Box=D-962-C2）。
a2x-rust：4 案例真实 rustc（tuple/解构/参数/命名 ctor/range）。a2x-c：3 案例真实 MSVC cl（tuple 调用
实参=D-962-C3）。六职责组零代码红（`t04-six-groups.log`/`t04-rerun-native-a2x.log`，具名环境红归因）。

### PLAN-1035 增量：资源闭包、move 纪律与 clone 边界（2026-11-16）

资源 record = 字段闭包可达资源叶（owned Str / List / Variant / 运行时 closure /
object；tuple 递归），source/HIR/MIR/layout 四层一致（旧 Str-only 走查已撤）。由此：

- **隐式转移仍拒**：`Box(tail)`/`xs.push(rec)` 对资源 record 仍须显式 `.move`
  （V-04 合法例已按此标注，形状/预期值/资源账不变）；纯标量 record 的 `Box(p)` 与
  隐式 Copy 保持。
- **clone 边界不扩**：source `List.clone` 与聚合 record builtin clone 仍拒；MIR
  `CLONE` 对资源 record（含 List-only）可准入=**typed 内部通道**，深克隆重建内层
  buffer（实测 2 allocs/2 frees、改克隆不影响原件），不能据此声称源码新能力。
- **目标边界不变**：native arena 形仍只 admit/COFF 发射
  （`mn_aggregates_list_only_record_admits_and_emits`；机器运行仍为 D-962-C2 债），
  A2X 两目标只消费既有 facts/mode。
- 证据锚：`ace-av` `audit1035_res_01_*`/`audit1035_res_03_*`、`ace-core`
  `aggregates_resource_1035`、`ace-native` 聚合 tier。

## PLAN-1082 增量（2026-11-20，AVP-04 集合/place 面语言事实）

962 聚合基线保持；本包仅增 auto 面语言事实（L-16/19/48）：

- **place 链语句**（auto 面独占）：`place-assign-stmt` `ident (.f | [e])* (op)= e`，混合 field×index / index×index 链与复合 `+= -= *= /=`；写回走既有 FieldPath/ListSet 通道（零新 HIR/MIR 节点、零 codec/a2x 触面）；base/index/RHS 源序恰一次（temp 提升）；`arr[0].x = v` 具名拒 `source.place-elem-field`（LIST_FIELD_SET 源码缝归 records 批）。
- **rvalue 数组字面量**（auto 面独占）：任意 rvalue 位语句级提升；aggregates 冻结面 init-only 合同字节不变（`aggregates_t01_probe::array_literal_negative_controls` 仍绿）；空 `[]` 具名拒 `source.array-lit-empty`。
- **诊断**：`source.compound-elem-type`（复合限 i32 元素）、`source.place-elem-field`、`source.list-new-empty`、`source.hof-elem-domain`、既有 `iterate-mutate`/`move-required` 边界保持；PLAN-1035 F34 Copy/owned record 替换边界经 place 链复验。
- 证据：`cargo t case-av-language-parity`（25 例本包 canonical，67 AV 绿/34 隔离）+ `plan1082_collections_places`（17 例）；§6 冻结并集见计划 1082 §9（ace-source 927/ace-lowering 9/ace-stdlib 2 绿；继承红 3 项具名分账：host_console×2、sema-boundary-audit×1，base 复测同红）。

## PLAN-1083 增量（2026-11-20，AVP-05 类型/模式面语言事实）

962 聚合基线与 1082 面保持；本包仅增 auto 面语言事实（L-10..18 所属行）：

- **枚举载荷扩展**（auto 面独占；冻结面 864 单载荷合同不变）：enum-arm 增命名多字段 `{ f T, .. }`（合成 record 载荷 `__enum_<E>_<A>` 复用 771 构造/字段读机制）、多元组 `(T1, T2, ..)`（TypeRef::Tuple 折叠，962 元组机制）、标量 `= N` 判别（i32 常量折叠，非 variant）；臂逗号/分号/换行分隔与字段逗号吸收（auto 门控，冻结面字节不变——981 grammar-id 重冻结 Collections/Aggregates/Scheduler，13 邻居逐字节不变）。
- **enum 实例方法**（auto 面独占）：enum 体 fn 成员投影 FnItem（receiver=View），扁平表 `fn_vowner` 变体 owner 平行列（nested 收集器同步）；接收者参数 VT::Variant（`is self` 走既有 agg-is 分派）；变异接收者按值传参（adapter MethodCall 无 BorrowView——复合值 864 view 规则）；def 原子 `t_variant_<E>`。
- **裸臂构造**：`E.A` 无调用路径经 `try_resolve_variant_arm` 构造（payload 臂报 argument 错）。
- **诊断**：`source.pattern-bindings`、`source.enum-mixed-arms`、既有 `pattern-duplicate/nonexhaustive/argument` 边界保持；oracle 手写 parser 构造器随 EnumArm/EnumItem 扩展字段补齐（差分 oracle 面不变）。
- 证据：`cargo t case-av-language-parity`（本包 35 例，111 AV 绿/41 隔离）+ `plan1083_records_variants_patterns`（O/B 矩阵）；§6 冻结并集见计划 1083 §9（ace-source 931/ace-syntax/ace-lowering 绿；继承红 3 项具名分账：host_console×2、sema-boundary×1，与 1082 base 证据相同）。

## PLAN-1086 增量（拥有文本和 AV 文本扫描）

`av.collections/1` 承载 owned `Str` 的元素、状态位及最小文本值操作，借用 `StrView` 仍不能作为拥有元素。普通 Auto 可用校验的 list place 读取后复制文本，或针对获准的旧式只读记录绑定复制独立记录。验证入口按 profile 保持窄面拒绝。记录列表的末项移出沿已有 `LIST_REMOVE`，空列表保具名越界。记录与文本写回和视图作用域沿已有 MIR 资源规则验证。

普通 AV 的 `av.text.scan/1` 能力控制 `STR_FIND`（0x4E）和 `STR_TRIM`（0x4F）准入。前者在两个 UTF-8 视图上按标量起点搜索，返回标量索引或 -1。后者修剪两端由空格、制表符、CR、LF 组成的边界，可返回独立拥有文本或标量长度。短路 ASCII 扫描按访问字节计费，通用 UTF-8 扫描按输入字节预扣，拥有结果按复制字节计费。执行器继续使用现有指令、墙钟、取消与分配预算。常量 split 只预求分隔边界，执行时仍建立独立拥有列表及文本。来源与验收见 [PLAN-1086](../../plans/archive/1086-av-parity-borrows-moves-and-storage.md)。
