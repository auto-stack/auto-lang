---
plan_id: PLAN-1167
status: archived              # drafting → executing → execution_done → reviewed → archived
feature_name: ac-list-state-carrier
author: [Codex]
created_at: 2026-11-30
updated_at: 2026-11-30

# /auto-plan:review 结束时填写：
supersedes_spec_components: ["auto-ac/native-instance-state.md"]
new_spec_components: []
touched_goals: []             # 无 GOAL 状态变更：本计划交付 AC 车道能力，W2 进度记在 1097

affects: [auto-ac, autoui]
current_step: 5
total_steps: 5
---

# [PLAN-1167] AC 状态根的 `List` 状态载体

## 变更摘要

2026-11-30 立项，承接 **D-1166-01** 与 **PLAN-1097 T-03** 实测：W1 里 012/013/014/024 四页在
AC 包车道停在同一处——`acmod.state.unsupported-carrier`（`List` 模型字段无根内载体）。
设计与口径见 [Design 66](../design/66-ac-list-state-carrier.md)：根 cell 存集合运行时的 `i64`
handle，cell 拥有一个引用，释放走 epoch 延迟队列；宿主按回执 `cells[].elements` 逐元素读回。
`ac.state/1` 保持**加法兼容**（不升版）。

不做：嵌套 `List`/可选/variant 元素（具名拒）；Linux 腿；视图渲染改道（视图仍由 AV 投影，
本计划只承诺 AC 状态读回与 AV 视图取到的值一致）。

## 目标

1. 根车道布局承载 `List` cell（8 字节 handle），`GlobalGet/Set/Take` 的 List 分支与释放语义
   与 `str`/record 同纪律。
2. 回执对列表 cell 发布 `elements{kind,width,offsets}`；宿主用长度帧 + 逐元素帧读回
   （标量/`str`/record 含 `str` 叶）。
3. 012/024（只读）、013（部件注入）、014（handler `= [...]` 重写）四页在 WAVE2 oracle 进入
   通项；覆盖释放恰一次、回滚复原、越界/缺 `elements` 具名拒。

## 架构方案

见 Design 66 §3–§5（布局/所有权/读回协议/失败语义）。核心改动点：

- `experimental/ace/crates/native/src/acmod_state.rs`：`layout()` 收 `MirType::List` 为 8 字节
  handle slot；`emit_state_support_coff` 的 field 帧对列表给出长度，新增
  `acmod.list.<n>.elem` 元素帧（按元素形状拷贝，record 元素带 `str` 叶偏移）。
- `experimental/ace/crates/native/src/lower.rs`：`slot_rep` 在状态化/数值车道收 `List`→`Wide(I64)`；
  `GlobalSet/Take` 的释放接 epoch 队列；元素形状准入具名拒。
- `experimental/ace/crates/native/src/acmod.rs`：回执 `cells[]` 增 `elements`；导出表加元素帧。
- 宿主 `auto-ui`：`AceStateValue` 增列表值型（或等价读回面）＋AC 引擎按 `elements` 读回；
  `ace_ac_guest` 的 cells 描述扩为枚举（标量/str/列表）。

## 需求分析与背景调查

- 现状（1097 r29–r31 实测）：107 输入 70 通 / 37 具名失败；`unsupported-carrier` 4 页
  （012/013/014/024）是最大共用面；014 的 `hourly`/`daily` 在 handler 内整体重写，
  012/024 仅视图遍历，013 由部件属性注入。
- 既有基础：容器按 `i64` handle 过私有 ABI（PLAN-946）；集合运行时（`mn.collections.cell/3`）
  已有 descriptor/释放/元素访问；`ac.state/1` 根布局（PLAN-1165）只有 scalars/str/record。
- 结论：不做根内向量复制（Design 66 方案 B），不靠"只读物化"绕过（014 写回 + 静默风险）。

## 详细设计

Design 66。实施顺序：L1 载体（构建/读回/释放门禁）→ L2 写回（014）→ L3 宿主状态面与
WAVE2 四页→ L4 规范沉淀与 1097 回填。

## 测试设计

| 验证 | 真实输入与判据 |
|---|---|
| V-1167-LAYOUT | 012/024 构建：根布局含 8 字节 list cell；回执 `cells[].elements` 与源元素形状一致 |
| V-1167-READ | 宿主逐元素读回：012 `cities`、024 `seed`（record 元素含 `str` 叶）值与源字面量一致；长度 0 合法 |
| V-1167-WRITE | 014 `= [ … ]`：覆盖后旧 handle 释放**恰一次**（运行时计数器/轨迹），回滚后旧值仍可读 |
| V-1167-NEG | 越界 index、缺 `elements`、不支持的 element 形状：`acmod.call.rejected`/构建期具名拒，无 panic、不越界读 |
| V-1167-WAVE2 | wave2_oracle 四页从失败转为通项；其余 103 输入通项集合不变（无回归） |

固定组：`cargo t ace-native`（`acmod_state_lane` 新例）、`cargo t ace-runtime`；auto-ui
`ace_node_desktop_ac`；WAVE2 oracle 子集与全量。新增单例 ≤10s。

## 验收标准

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-01 | work | 布局与 lowering：list cell 可构建、可 `GlobalGet/Set/Take`，元素形状具名拒（V-1167-LAYOUT） |
| AC-02 | work | 宿主读回：长度 + 逐元素（标量/str/record），值级与源一致（V-1167-READ） |
| AC-03 | work | 写回与释放：014 覆盖释放恰一次、回滚复原（V-1167-WRITE） |
| AC-04 | work | 负控：越界/缺 elements/不支持形状具名拒（V-1167-NEG） |
| AC-05 | work | 四页进 WAVE2 通项，其余输入无回归（V-1167-WAVE2） |
| AC-REVIEW | review | 独立复核：所有权/epoch 纪律、宿主协议 fail-closed、负控真实 |
| AC-LAND | merge | 两仓落主、规范沉淀（native-instance-state / component-package-wiring）、D-1166-01 关闭、1097 回填 |

## 执行步骤

- [x] T-01a L1 布局与 lowering（`9168b333b`）：`acmod_state::layout` 为 `MirType::List` 分配
      8 字节 handle slot（`carrier = I64`，`list_element_shape` 具名拒嵌套/未知元素）；
      `admit_stateful_module` 收 list handle；`lower::slot_rep` 在宽载体车道收 List→`Wide(I64)`，
      窄车道保持具名拒。门禁：`acmod_state` 新增 2 例（8 字节 handle slot；嵌套元素
      `acmod.state.unsupported-element`）**2/2 passed**；`acmod_state_lane` **6/6 passed**。
      **构级门禁转 T-01b**：最小 list-cell 组件在 init 里必然发 `List<T>.new()`，被
      `lower.rs` 的集合指令门拒（`av.collections/1 list/variant instructions are outside the mn surface`，
      ListNew/ListLen/ListPush/ListGet/ListSet/ListRemove/ListField*/Place*/Variant* 共 20 条）。
- [x] T-01b 预研（`28f22bd02`）：列表 cell 更正为集合运行时 `Cell{bits,owned}` 16 字节镜像；
      字段帧在 T-02 前以 `LIST_UNSUPPORTED_STATUS` 具名拒；`acmod_state` 2/2、`state_lane` 6/6。
      Cell/运行时 ABI 与分组已写入 Design 66 §6a。
- [x] T-01b1 集合桥（标量元素，`757ede258`）：`lower.rs` 收 ListNew/ListLen/ListPush/ListGet
      （16B Cell 缓冲、标量元素临时 Cell 装填、`mn_coll_*` 调用 + status 传播），List 槽位
      `GlobalGet/Set/Take` 与 `Move` 按 Cell 镜像处理（覆盖先 `mn_coll_drop`）；
      `collections-runtime` 增 `in-process` feature（fatal abort 改 `ud2` 陷阱，去掉 `ExitProcess`
      导入）；`acmod` 按程序是否含 list cell 只链接**一个**运行时（collections 静态库内嵌
      text runtime，避免 `ac_rt_*` 重复定义），回执身份跟随实际链接库。
      门禁：`[]int` 最小组件 `build_root` → **BUILD OK cells=["rows:[]int(16)", "n:int(4)"]**；
      `acmod_state` 2/2、`acmod_state_lane` 6/6、`acmod_loadable_module` 13/13。
- [x] T-01b2 集合桥（`str`/record 元素，`cb5569899`）：`element_cell` 对标量/`str`/record 分派；
      owned `str` 经 `mn_coll_literal` 建 TEXT 节点（运行时拷字节），record 经
      `mn_coll_record_new` + 逐字段 `mn_coll_record_put`（字段 Cell 标量/`str`/嵌套 record 递归装填）。
      新增固定组目标 `acmod_list_cell_lane`（3 例：`[]int`/`[]str`/`[]Row`）与
      `collections-runtime-inprocess` 工具（独立 target 目录 `experimental/ace/target-runtime-ip`，
      环境名 `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`），接入 ace-native 组。
      门禁：三变体探针 **BUILD OK**（`rows:[]int(16)`／`cities:[]str(16)`／`seed:[]Row(16)`）；
      `cargo t ace-native` **375 run / 352 passed / 23 failed（22 sched + 1 console 基线）/ 19 skipped**，
      三个新例在组内 ok（0.54s/0.56s/0.58s）。
- [x] T-02 回执与宿主读回（`10f64748d` + auto-ui `25a4c3a8`，依赖 T-01a/T-01b）：
      ①模块侧：布局发布 `ListElement{kind,type,width,record_size,offsets}`；字段帧对列表回元素个数
      （i32@out，cap<4 → -4）；新增 `acmod.list.<n>.elem.v1 (state,index,out,cap,status)` 逐元素帧
      （标量按宽度、`str` 经新增运行时 `mn_coll_str_copy` 拷字节，record 元素具名拒）；
      回执 `cells[]` 增 `elements{...}`+`element_entry`，装载器把 `element_entry` 计入导出全集。
      ②宿主侧：`AceStateValue::List(Vec<AceStateValue>)` 贯通全部消费者（payload/初值/条件/display/evidence
      对列表按无形式丢弃或确定性渲染，不伪造值）；根模式按 `elements` 采用列表 cell，record 元素具名拒；
      `read_root_list` 用长度帧+元素帧读回。
      门禁：`acmod_list_cell_lane` **5/5**（含 `[]int` 长度/元素、`[]str` -len 探测+字节回读）；
      `acmod_state_lane` 6/6、`acmod_loadable_module` 13/13、`acmod_package_lane` 3/3；
      auto-ui AC 套件 **20/20**（新例：`[]str` 读回 `List([Str("Bei"),Str("Jing")])`，
      record 元素列装载期拒 "host value model"）。
- [x] T-02b（记录元素宿主值型，native `87a1d998d4` + auto-ui `c70d2cad`）：Design 66 §4 冻结
      record 元素协议——字段 Cell 逐个 `mn_coll_field_get`，标量按 MIR 布局偏移进镜像，`str` 叶按
      声明序追加 `(u32 LE 长度, 字节)`，`cap=0` 探测得 `-needed`；回执 `elements.fields` 发布
      字段描述（name/kind/type/width/offset），宿主 `AceStateValue::Record` 按声明序构值；
      字段 Cell 每条返回路径都 drop。
      门禁：`acmod_list_cell_lane` **9/9**（新增 record 读回：offsets 12/16、str 块、`-31` 探测）、
      ace-native 固定组 **360/383**（23 个失败与基线逐项一致）、auto-ui AC 套件**单线程 20/20**
      （`reads_list_state_from_the_root` 的"record 被拒"断言翻转为读回断言；并行模式下 provider
      共享会话的 `-3` 属既有顺序敏感，基线提交同样复现）。
      另修：`build_root` 的 scratch 目录改为**每次调用独立**（`.root-<pid>-<seq>`）——共享名让并行
      构建互相删除已暂存对象（宿主并行用例踩到）。
      **014-weather 全项通过**（`hourly=list:8`、`daily=list:5`，状态读回齐全）；**024-charts 首错前移**
      到链接期 `undefined symbol: fmodf`（AC 模块无 CRT，登记 D-1167-04，见下条）。
- [x] T-03 D-1167-04 修复（text-runtime `61f58f2b9c`）：`fmod`/`fmodf` 以精确整数长除法实现
      （无浮点 `%`、无 libm），AC 模块的浮点取余与解释器逐位一致。门禁 `acmod_state_lane` **7/7**
      （7.5 % 2.0 = 1.5、除数 0 = NaN）。**024-charts 构建并装载成功**，首错前移为 Tick 投递
      （D-1167-05：AC 车道无 Tick 泵，属宿主时钟面）。
- [x] T-03 D-1167-05 修复（auto-ui `b46a5f10`）：AC 引擎增 `tick_interval_ms()`/`live_identities()`，
      宿主 Tick 泵覆盖 AC 车道（`Tick` 以 int 载荷走 `acmod.call`），装载期拒绝删除。
      **024-charts 全项通过**（`seed=list:6`、`monthly=list:6`）；AC 套件单线程 20/20。
- [x] T-03 D-1167-06 修复（`e1a4fcbee0`）：文本扫描族在状态根车道落地——text-runtime 新增
      `ac_rt_trim_range`（保留长度 + 首偏移，裁 space/tab/LF/CR）与 `ac_rt_str_find`（标量索引、
      miss=-1、错误只在 -2 以下）；`StrTrim` 落 owned 文本或标量计数，`StrFind` 与解释器同索引。
      门禁：**012-clock 全项通过**；ace-native **361/384**（23 失败与基线一致）。
      覆盖说明：合成组件/包夹具触达不到该面（auto-language profile 门控），页级 oracle 为证据。
- [x] T-03 D-1167-02 修复（`1a8f37b3c2`）：`ListFieldView` 落地（peek 借用元素 Cell + path 逐段
      `mn_coll_field_get` + 新导出 `mn_coll_str_view` 的零拷贝借用视图，中途字段 Cell 逐个 drop）。
      `acmod_list_cell_lane` **10/10**（新增 `[]str` 元素视图经 `StrToOwned` 拷出）；013-todo **构建通过**。
- [x] T-03 D-1167-07 修复（auto-ui `2c1aca54`）：AC 载荷帧扩到 7 字（统一字视图，Win64 槽位对所有
      整数形参同形），013 的 7 参 `St_RequestTodo` 被接纳。AC 套件单线程 20/20。
- [x] T-03 D-1167-08 修复（`34d95567d8`）：包导入的 store 记录列表保留元素身份——①`model_type`
      的动态列表规则只对**无注解**列表生效；②`CallGlobalSet` 携带全局**声明类型**，adapter 不再按
      赋值值（init 的 `[]` = `List<dyn>`）记账。**013-todo 全项通过**（根 cell `[]Todo`）；
      `acmod_package_lane` 记录列表用例 4/4 + 负控（换回 `value.vt` 即红）。
- [x] T-03 文本叶显示扩展（`ea1e22610d`）：`TextDisplay` 支持 `str`/`StrView`（`ac_rt_own_clone`）
      与 `bool`（新 `ac_rt_own_display_bool`，`true`/`false` 与解释器一致）；**widgets/menubar 全项通过**。
- **WAVE2 基线（本分支，六轮四块并行 + 按输入去重）**：**71/107**（本轮起点 66/107；012、013、
      014、024、menubar 转 ok，无回归）。
      由 `build-pkg` 转 ok，无回归）。**更正**：此前把 4 个图表 widget 的失败记为本分支缺少 1097
      包派生提交——实测两分支都已含 `200105eb04`/`470f36fd47`（`0c5b616c3c` 合并），且用 1097
      worktree 运行同一 4 页得到**相同**的 `app::alertdialog: unknown function toast`；故 1167 与
      1097 分支当前差值不是分支差异，09:18 的 70/107 也不可复现，合入 1097 后以新测为准。与 1097 分支的 70/107 差 **4 个图表 widget**（`line/area/bar/donut-chart`
      报 `app::alertdialog: unknown function toast`）——已在 `dd99a20dba`（本轮改动之前）逐页复现，
      归因为本分支缺少 1097 的包派生核心提交（`200105eb04`/`470f36fd47`），不是本轮回归。
      余下 36 个失败里 **34 页是包/模块门**（`bind source.undefined` / `module-symbol` /
      `age.component-unsupported` / `age.structure` 等，属 1097 包派生面），本车道只剩 1 页
      `http.client/1`（032，HTTP 宿主面，不属本计划）；另有 1 页属包面 `text source` 诊断。
- [x] T-03（部分，`222e15f52` + auto-ui `cbcb6967`）：List **返回值/参数**按集合 handle 跨私有 ABI
      （返回移动 handle 并置零源 cell；参数按借用 handle 建 `owned=0` 的 Cell 像）；宿主 AC 构建在
      `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB` 存在时把 in-process 集合库作为第二支撑库传入。
      门禁：`acmod_list_cell_lane` 5/5、`acmod_state_lane` 6/6、auto-ui AC 套件 **20/20**。
      **四页真实首错（1167+1097 分支合并后实测）**：012 `on_Init` 调 `av.host-console/1`（控制台车道，
      非列表面）；013 `List<Dyn>` 元素（动态元素）；014 `object/dynamic slot type 3`（Dyn）；024
      `slot Place(List)`（list-place 链）。四页进入 WAVE2 通项尚需：控制台 host-call 桥、动态（Dyn）
      列表/槽位、list-place 链——逐项归 T-03 后续切片，不以放宽校验绕过。
- [x] T-03 诊断切片（`81dfa21e9`）：宿主/平台调用的拒绝现在**点名符号**；`auto.widget.*` 的
      PlatformCall（如 `auto.widget.storage.get.v1`）具名为 `mn.unsupported.widget-host: … AC-HOST`。
      **012 首错更正**：其 `on_Init` 的 `storage.get` 是 widget-host 平台调用（不是控制台 print）；
      组件面没有 console print（那是 exe 车道），因此"控制台 host-call 桥"对 012 无效——该尝试
      已回退（未入库），只保留上述具名诊断。012 进入 WAVE2 依赖 **AC-HOST**：在进程内为模块提供
      widget-host 服务（storage/router/file）的宿主桥，属 Design 63/AC-HOST 的设计决定项。
- [x] T-03 AC-HOST 存储桥（`e771434ed`）：①`text-record` 描述符补 `eval` 语句与 `unit` 类型词
      （仅 AGE 包面文本记录域），widget-host `UnitAsI32` 结果在语句位可绑定；②collections 运行时新增
      模块内存储表（`ac_rt_storage_get/set`，owned 键值，首用安装文本分配器）；③stateful 车道收
      `auto.widget.storage.get.1/set.v1`（get 经 4KiB 栈缓冲 + `ac_rt_own_from_lit` 得到 owned 文本，
      缺键返回空串；set 回答 unit status）；④storage 模块在 `support_lib_plan` 里链接 collections 运行时。
      门禁：`acmod_storage_host` **2/2**（set→get 往返 "hi"、跨调用保持、缺键空串）；
      `acmod_state_lane` 6/6、`acmod_loadable_module` 13/13、`acmod_package_lane` 3/3、
      `acmod_list_cell_lane` 5/5、core 包派生 3/3。
      **实测前提更正**：此前 `ERR_SHIM=-6` 是探针未先调 `init`（状态根未 open），不是存储服务缺陷。
- [~] T-03 旧观察（保留为历史）：AC-HOST 存储首探①`storage.set` 在适配层即被拒——
      生成的 Atom 文本引用 `unit` 类型（`bind.dangling-type-ref: unit`）与 `eval` 语句，AGE 包面
      未绑定 Unit 结果；②`storage.get` 的 lowering 可达链接（模块只导入 kernel32），但运行期返回
      text runtime `ERR_SHIM=-6`：模块内存储服务的分配器/状态初始化路径不成立（collections 运行时的
      分配器安装纪律需在该调用形状上先建立）。⇒ AC-HOST 存储需要独立设计切片（含 Unit 适配、
      运行时初始化纪律、宿主侧存储语义），不以机会性桥接落地。WIP 已回退，只保留 `81dfa21e9` 诊断。
- [x] T-03 list-place 链（`1c8801522`）：Place 槽位按 16B Cell 像、`ListPlace/PlaceGet/PlaceSet`
      与 `ListSet` 在状态化车道落地（元素 Cell 复用 push 装填；`str` 元素经 `mn_coll_str_copy` +
      `ac_rt_own_from_lit` 回填）；列表 `GlobalGet` 改为**借用**像（`owned=0`，本地不释放根持有的节点）；
      collections 运行时增 `mn_coll_init_hosted`（安装文本分配器 + 开预算），由状态根 `open` 在集合类模块
      上先跑一次——此前 `precheck` 预算为 0 会让 place mint 失败。
      门禁：`acmod_list_cell_lane` **6/6**（新增 `rows[0] = 9` 构级门禁）、`acmod_state_lane` 6/6、
      `acmod_storage_host` 2/2、`acmod_loadable_module` 13/13、`acmod_package_lane` 3/3。
      **D-1167-01 已修（`2995a388f`）**：根因是 place 写回形状 `GlobalSet rows ← 同一列表` 在列表分支
      先 drop 旧像再拷贝，释放了正要写回的节点。修法：同一 bits 不 drop；列表写按 MOVE 清零源像；
      列表读为借用像。门禁：`acmod_list_cell_lane` **8/8**（同调用写后读、跨调用写后读）。
- [x] T-03 Dyn 面（`cb92290a8e`）：`MirType::Dyn` 槽位按 16B Cell 像；`DynPack/DynIs/DynTake` 经
      `mn_coll_dyn_pack/is/take`（类型标识取 `collections_layout::descriptors` 的四字）；`List<Dyn>`
      元素在布局中登记为 `dyn`（宿主读回仍具名拒）；List/Dyn/Place 的 `Clone` 走 `mn_coll_clone`；
      `auto.widget.time.now-sec.v1` 落到文本运行时 `ac_rt_time_now_sec`。
      门禁：既有 acmod 套件 8/6/2/13/3 全绿。**逐页实测（首错前移，仍三面未合）**：
      012 `slot 680 is not an aggregate (slot type 0)`（`DynTake` 的 dst 是类型化槽，需经 scratch Cell +
      `def_element_from_cell` 回填）；013 `av.collections/1 list/variant instructions…`（未覆盖的
      ListInsert/Remove/ListField* 之一）；014 `object/dynamic slot type 5`（Object 面）。
- [x] T-03 续（`b83b1d8d3`）：`DynPack` 打包类型化源（经元素 Cell）、`DynTake` 经 scratch Cell 落回类型化
      dst、list/Dyn 槽位纳入退出清扫（`mn_coll_drop`，借用像 `owned=0` 不释放）、list/Dyn 作为列表元素时
      走 `mn_coll_clone` 共享。套件 8/6/2/13/3 全绿。
- [x] T-03 续（`16e4baae91`）：`ListFieldGet`（`rows[i].field`）落地——`mn_coll_list_peek` 取元素
      Cell，按 path 逐段 `mn_coll_field_get`，叶值按形状回填（标量/`str`/list-Dyn；record 仍 T-02b）；
      被拒的集合指令现在**点名指令**（`list_field_get`/`list_field_view`/…），便于逐页定位。
      套件 8/6/2/13/3 全绿。
      **013 新结论**：下一个缺口是 `list_field_view`——**集合车道本身也没有 lowering**（`collections_lower`
      无该指令臂，仅 av-core 解释器/ABC 与 verify 有），属 native 两车道共同的**前端/desugar 缺口**，
      不属状态根车道的遗漏；013 由此转出 1167 的增量移植队列（登记为跨车道待办）。
- [x] T-03 Object 面（`ad521730a5`）：`Object{elem}` 槽位按 16B Cell 像；`ObjectNew`（staged Cell +
      逐键 `mn_coll_object_set(initializing=1)` + `mn_coll_move` 到 dst）、`ObjectGet`（key 标签
      1/2/3 + 元素描述符四字 + `def_element_from_cell`）、`ObjectSet`；Object 列表元素经
      `mn_coll_clone` 共享，布局登记 `object` 元素类（宿主读回具名拒）。套件 8/6/2/13/3 全绿。
      **014 复测**：全部集合/对象 lowering 通过，首错进到代码生成
      `Compilation(CodeTooLarge)`（`d_p3_appm12_weather_data_hourly_for`）——新类：该生成函数的
      IR/代码体量超限（记为 D-1167-03）。量测（`dd99a20dba`，`ACE_DUMP_MIR` 前移）：该函数
      **1327 MIR / 19 块**，MIR 不大——超限来自每条集合操作的代码展开系数（元素 Cell/分支块/
      16B scratch 槽/逐槽退出清扫）；下一刀是降展开系数。
- [x] T-03 D-1167-03 修复（`3a97091448`）：`CodeTooLarge` 的真身是 regalloc2 的 **2M 虚拟寄存器上限**，
      膨胀项是**每个 guard 站点都内联复制整张退出清扫表**（槽位 × 检查调用，二次增长）。
      ①失败块改为每函数清扫一次（guard 带状态字直跳），`emit_checked_call`/`branch_to_trap_on`/
      `LangFail`/place 与 storage 的短缓冲臂全部去掉站点内清扫；②元素回读帧按**模块 global 序号**
      导出与记账（原先用 program 字段序号，014 先报 `undefined symbol: acmod.list.21.elem.v1`；
      `AcmodCell` 增 `ordinal`）；③`ACE_DUMP_MIR` 增打 CLIF 体量（values/insts/blocks/stack slots，
      在 `define_function` 之前）。
      **量测（014 `d_p3_appm12_weather_data_hourly_for`）**：修复前 values **1,075,598** / insts
      **3,540,212** / blocks **5,018**（超限）；修复后 values **26,998** / insts **40,513** /
      blocks **2,519**（定义成功）。门禁：ace-native 固定组 **359/382**，23 个失败与基线逐项一致
      （22 `sched_m2_1067` 链接缺 `mn_pio_*` + 1 platform-io 审计，均已在基线提交复现，环境/工具链归因）；
      状态根套件 8/6/2/13 全绿。**014 首错前移**至 record 列表元素宿主值型（T-02b）。
- [x] T-03 架构评估（Design 66 §6b）：**委派不在本计划内切换**——集合车道全槽 Cell+frame/globals 纪律
      与状态根类型化槽+epoch ABI 不同，单元级委派需逐参数 Cell↔类型转换，整程序委派则改 `ac.state/1`
      的 cell 与宿主读回契约（L2 设计议题）。计划继续增量移植；实测长尾：012 `av.text.scan/1`、
      013 未覆盖 list/variant 指令、014 Object 面、024 record 元素宿主值型。
- **012 复测（`wave2-list-pages.json`）**：存储不再是首错；012 现停在
      `slot 657 type 6 (Some(Place(List)))` —— 与 024 同一 **list-place 链**（`ListPlace/PlaceGet/PlaceSet`）。
      下一刀：list-place lowering；随后 Dyn 列表/槽位（013/014）与写回释放/回滚。
- [x] T-04 L3 负控与 WAVE2（`27f592c1f1` + `34d95567d8`）：V-1167-NEG 由既有具名拒用例承担
      （元素形状/元素类/`elements` 缺失）；新增回滚用例（写后失败恢复旧列表，`acmod_list_cell_lane`
      **11/11**）与记录列表身份用例（**负控**：换回 `value.vt` 即红）。四页（012/013/014/024）
      进 WAVE2 通项，全量 **71/107**（本轮起点 66/107，无回归）。
      V-1167-WRITE 的"释放恰一次"以 epoch 队列 + 回滚/重写用例间接覆盖，未用运行时计数器直接断言
      （D-1167-09）。
- [x] T-05 复核 → 合入 → 规范沉淀 → D-1166-01 关闭 → 1097 回填（见复审记录与 1097 r42）。

## 复审记录

### 2026-11-30 独立复核（PLAN-1167 T-04/T-05）

**AC 审计（逐条对代码与实测，勾选即断言）**

| AC | 结论 | 证据 |
|---|---|---|
| AC-01 布局与 lowering | 通过 | `acmod_list_cell_lane`（scalar/str/record 构建 + 读回 + 写 + 元素视图，**11/11**）；不可承载元素形状在 `list_element_meta` 具名拒（`acmod.state.unsupported-element`）；`acmod_state_lane` **8/8** |
| AC-02 宿主读回 | 通过 | `ace_node_desktop_ac` **20/20**（单线程；record 断言已翻转）；页级 012/013/014/024 状态读回（`hourly=list:8`、`daily=list:5`、`seed=list:6`、`monthly=list:6`、`st_todos` 7 条记录） |
| AC-03 写回与释放 | 部分按设计、按记录降级 | 写后读（同调用/跨调用）**2 例绿**；回滚复原 **1 例绿**（写后除零失败 → 旧列表可读、`release` 仍成功）。"释放恰一次"无宿主可达计数器 → **D-1167-09** |
| AC-04 负控 | 通过 | 越界元素/缺 `elements`/不支持的 element 形状均为具名拒（既有用例）；D-1167-08 的记录列表用例带真负控（回退修复即红） |
| AC-05 WAVE2 与无回归 | 通过 | 107 输入 **71 通**（起点 66）；逐输入比对仅 012/013/014/024/menubar 由失败转通，无回退 |
| AC-REVIEW | 通过（含三项记录） | 见下 |

**所有权/epoch 纪律**：List cell 是 16B `Cell` 像，根持一个引用；`GlobalGet` 借用像（`owned=0`）、
`GlobalSet` 按 MOVE 清零源像、同一 bits 不 drop（D-1167-01）；退出清扫在**失败块一次**执行
（D-1167-03）；回滚按快照恢复并按 ledger 释放本 epoch 未被引用的分配（回滚用例见证）。
`ListFieldView` 为零拷贝借用，节点仍由元素/列表持有（与 `StrView` 同纪律）。

**宿主协议 fail-closed**：缺 `elements`、`dyn`/`object` 元素、`record` 无字段描述、payload 超 7 字、
未知消息一律具名拒；未见静默丢弃路径。

**健康检查**：本分支新增/修改的 auto-lang 文件 `rustfmt` 干净（core `resolve.rs` 保持既有长行风格，
强格式化会牵动约 1100 行无关代码，故不入）；无游离 `dbg!`/无条件 `println!`（`ACE_DUMP_MIR`/
`ACE_DEBUG_MODEL_TYPE` 均为环境变量门控的诊断钩，留作量测手段）；`cargo build -p ace-native` 无新警告
（既有 4 条在基线同样存在）。

**遗漏/延后/Workaround 扫描（均登记，未静默）**

- D-1167-08 已关闭；D-1167-09（"释放恰一次"计数器断言）新登记。
- `dyn`/`object` 列表元素、嵌套 `List`/variant 元素仍具名拒（Design 66 的"不做"面，非延后）。
- 包/模块门 34 页、`http.client/1` 1 页属 1097 包派生面与 HTTP 宿主面，不在本计划范围。
- 真窗帧（V-AC-DESKTOP）需交互式桌面，归 1097。

**规范影响**：重写 `docs/specs/auto-ac/native-instance-state.md`（§2 布局、§3 帧表、新增 §3a、
§7 宿主值型/载荷帧/Tick、§8 未交项）。无 GOAL 状态变更（W2 进度记在 1097 账本）。

## 合入记录

2026-11-30：auto-lang `1948b981c4`（merge plan-1167-dev → master）、auto-ui `a357ff57`（同）。
根计划归档为本文件（`status: archived`）；`plan-1167-dev` 分支已删、`D:/autostack/.wt/lang-1167/`
组已按 wt-guard（四个 worktree 全 clean）移除、`plan-artifacts/plan-1167/` 已按裁定整目录删除
（证据摘要已折入本文与 1097 r42）。

**合入后门禁（master）**：`cargo t ace-native` **364/387**（23 个失败与基线逐项一致：22 个
`sched_m2_1067` 缺 `mn_pio_*` + 1 个 platform-io 审计）；auto-ui `ace_node_desktop_ac`
**单线程 20/20**（先跑 `ace_node_desktop_window --prep-only`）。

## 待澄清事项

- Q-1167-01：元素 record 的 `str` 叶偏移表随 `cells[].elements.offsets` 发布是否够用，还是需要
  独立 `elements` 数组键（宿主按列读）？L1 首切片实测后定。
- Q-1167-02：013 的 `st_todos` 由部件属性注入，是否需要在 AC 侧真的读回（页面源码不引用它），
  还是可对"无引用注入字段"不建 cell（另一口径，需 Design 66 追加一节）？
