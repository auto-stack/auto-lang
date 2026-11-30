# auto-ac 组件源的包导入接线（`use` → 机器模块）

> Status: active（2026-11-30 PLAN-1166 交付，承接 D-1097-03）。带 `use` 的 AutoUI 组件源
> （W1 页面）与其依赖模块一起编译成一个 `ac.state/1` 根车道模块并在宿主内装载。
> 状态根布局与状态机 ABI 见 [native-instance-state.md](native-instance-state.md)；
> 单源可加载模块的回执/导出面见 [component-loadable-module.md](component-loadable-module.md)。
> 本文只记录已实现并有回归绑定的事实；§8 列明未交项。

## 1. 目标与边界

不新造语言语义：包解析、可见性、成员绑定沿用 AV 包车道已有的解析/检查面
（`bind_packages_age_mode`），差别只在产品形状（根车道机器模块 + 状态根）。

- **受理**：`compile_component_event_program_package(units, entry, alias, caps, node_index, emit_texts)`
  与 `acmod::build_root_package(units, entry, alias, caps, out_dir, libs)`。
- **入口**：`entry = "package::module"`；入口组件取**入口模块**声明的组件（`node_index` 只接受 0，
  入口模块声明多节点时具名拒）。
- **不做**：native HTTP（`http.client/1`）；`pages{}` 多页选择的新语义；`List`/可选字段的
  根内载体（[native-instance-state.md](native-instance-state.md) 边界）；Linux 腿。

## 2. 编译管线（五步，顺序固定）

1. **绑定**：`bind_packages_age_mode(units, entry, …)` 一次完成解析/可见性/名字改写，
   得到 `PackagedAge`（合并程序、`origins`、`type_origins`、`globals`、`segments`、
   `widget_refs`、`age_components`）。
2. **派生**：在入口组件上派生事件项（`derive_component_event_items_for_package`），
   与单源车道同一 `derive_event_items`：cell `store`、`__age_ev_init`、`__age_ev_seed`、
   每 handler 一个入口、文本叶函数。派生在根车道域内执行（字段面含 record/集合拼写）。
3. **页面专用函数剔除**：`AGE_PACKAGE_HIDDEN_PREFIX` 前缀的 AGE 求值函数（view 文本、
   计算属性）属 AV 部件运行时；AC 事件车道自行派生入口与 cell，这些函数带 owned 降落面
   不接受的字形槽位，从合并程序中移除（只删根定义，无其它引用）。
4. **平铺与重写**：派生项的 span 从模块局部坐标平移到合并程序的 flat 坐标
   （`segment_start(entry)`），使诊断归属入口模块；名字按绑定器符号表重写——
   入口 `use` 的 fn/global/type、入口模块自身声明、以及**程序内唯一同名类型**（歧义不映射，
   留给具名失败）。重写覆盖语句/表达式全形（含 match 臂、try/with、place/index 赋值、
   对象/网格字面量）与类型注解（含可选/泛型实参）。
5. **合流与检查**：追加派生项到合并程序 → AV 包车道的绑定后转换（部件属性、record 字面量
   展开、文本谓词/整数解析 graft，顺序同 AV）→ `infer::complete` → `resolve_age_package`
   → `typecheck_with` → `emit_resolved_packages_parts_profile` → `verify_*`。
   **profile 跟随合并后的程序**（任一用户 helper 的参数/返回/记录字段出现 `List`/可选/
   `i64`/`u64`/`Option`/`Future` 即 `Auto`，否则 `AgePackage`；legacy 数值转换发生时同样取
   `Auto`），与 AV 包车道一致。

解析期拒绝沿用包车道诊断（`source.module-missing`、`source.module-path`、`source.undefined`、
`source.unsupported`、可见性/循环诊断）；派生阶段新增 `source.age.view-data-leaf`
（computed design/view 绑定在事件车道无物化面）与保留名 `source.age.hidden-name`。

## 3. 产物与回执

产物形状与单源相同（`.acmod.dll` + `.acmod.json`），`state_mode` 为 `root`。
包构建在回执根**追加两个键**（单源构建不写这两个键，回执形状不变）：

| 键 | 含义 |
|---|---|
| `entry` | `package::module`，构建所用的入口单元 |
| `modules[]` | `{key, source_sha256}` 有序列表：每个输入单元的 `package::id` 与其源字节 SHA-256 |

`modules[]` 的顺序即绑定输入序；它是**身份**而非清单：宿主装载期用它核对"这个模块是否由
当前源构建"。`cells[]` 的 `type` 是**源拼写**（`int`/`bool`/`str`/`float`/`f64`/`double`），
宽度由根车道槽位给出（4/8/16/记录尺寸）。

## 4. 宿主装载（AutoUI `AcGuestEngine`）

- `AcGuestEngine::load_package(units, entry, instances, module_dir, binding)`：构建走
  `build_root_package`；`SourceBinding::Require` 的绑定身份是**入口源 sha256 ＋ 有序成员指纹**，
  同一入口、不同依赖构建出的模块不能互相冒充。
- `verify_units(units)`：把宿主手上的 units 与回执 `entry`/`modules[]` 逐项比对；
  不符即具名拒（"built from another source"）。
- 桥层：`NodeDesktopBridge::load/load_app/load_package` 在 `AUTO_UI_ENGINE=ac` 时，含
  `use`/路由成员的源由包车道构建并把宿主已解析的 units 交给 AC 引擎；`load_package_leaf`
  在桥构造完成后采用 AC 引擎。不含 `use` 的源仍走单源 `adopt_ac_guest`。
- 装载期帧规则、状态读回、init 失败停用、调用期负 status 语义与单源相同
  （[native-instance-state.md](native-instance-state.md) §5–§6、[m2-ac-guest-host.md](../ace-migration/m2-ac-guest-host.md)）。

## 5. 失败面（不放宽）

- 私有成员、缺失成员、循环 `use`：包车道的具名诊断，AC 侧无新增宽松分支。
- 回执被篡改/换源：`verify_units` 具名拒；导入审计（`ExitProcess`/`mn_exit`/`mn_coll_abort`）
  与根模式单源一致。
- 派生项不得占用 `__age_ev_*` 保留名（用户程序出现即 `source.age.hidden-name`）。

## 6. 实证边界（交付时的页级事实）

产品装载入口（`NodeDesktopBridge::load`）40 个 W1 输入：12 构建并装载成功、16 在 AC 阶段
以具名首错停止、其余在 AV 投影阶段（AV 车道既有缺口/环境性部件编译 panic）。AC 阶段的 16 条
首错全部具名且分属 §8 的独立能力面，不再有"未知首错"，也不再出现
`use is not part of this source profile`。

## 7. 回归绑定

| 用例 | 判据 |
|---|---|
| `acmod_package_lane::a_use_component_builds_and_reads_its_package_value` | 两单元（`themes` + `app`）构建根模块；`acmod.field` 读回包函数写入的 `"Auto"` |
| `acmod_package_lane::a_second_instance_keeps_its_own_root` | 同一模块两实例状态独立 |
| `acmod_package_lane::a_missing_package_member_stays_a_named_rejection` | 缺成员在绑定期具名拒，无产物 |
| `age_component::package_event_derivation_tests`（2 例） | 在已绑定入口组件上派生 init/seed/handler/cell；缺成员具名拒 |
| `age_package::package_event_program_tests::a_package_component_compiles_through_the_event_tail` | 派生项并入合并程序后过 resolve/typecheck/verify |
| `ace_node_desktop_ac::ac_node_desktop_hosts_a_use_component_package` | 引擎级包宿主：两实例读回、`verify_units` 拒绝他源构建 |
| `ace_node_desktop_ac::ac_node_desktop_bridge_adopts_the_package_engine` | 桥层包入口采用 AC 引擎 |
| `ace_node_desktop_ac::ac_node_desktop_reads_double_model_fields` | 真实 003 经 `themes` 包车道装载；两实例读回 `F64(0.0)/F64(32.0)/Str("Auto")/Bool(false)` |
| `ace_node_desktop_ac::ac_node_desktop_str_payload_crosses_the_handler_frame` | `Str` 载荷跨根模式 handler 帧落 cell；`Int` 载荷被具名拒 |

## 8. 未交与后续

- `List` 模型字段的根内载体（D-1166-01）：`List`/裸 `[]`/`[N]T` 字段可派生为 cell 但 lowering
  以 `acmod.state.unsupported-carrier` 具名拒。
- computed design/view 绑定与视图数据列表的物化（D-1166-03）：`source.age.view-data-leaf`
  具名边界。
- 注入的模块私有隐藏记录类型在入口模块不可见（D-1166-05）；事件可达 helper 的 stdlib 文本
  方法链接（D-1166-06）；视图数据列表元素的 owned 物化（D-1166-07）。
- 8 字节整数状态 cell 的宿主读回值型（D-1166-04，`AceStateValue` 无 I64）。
- native HTTP（`http.client/1`）；`pages{}` 多页选择（PLAN-1097 T-03 的口径）。