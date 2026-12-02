# Design 69 —— AGE 对象值域的单元素型限制与递归记录承载（L2 r2 已冻结）

- **状态**：r2 实施合同已冻结（2026-12-03 用户裁定，PLAN-1190 T-06）。r1 保留为 §0–§7。
- **2026-12-03 用户裁定**：`treeview`、`filetree` 保留为 1068/T-04 必验项，不按排除收尾；路线 B 按 U-1/U-2/U-3 冻结：首批交付 AV + AC（含 `av/src/cache.rs` 递归类型闭包修复），A2R 递归记录另立跟进并由 1068 接收三端最终证据。
- **来源**：PLAN-1097 D-1097-26（treeview / filetree 在 WAVE2 的首错）
- **相邻**：D-1097-24（状态根 `dyn` 元素无宿主值型）、D-1097-25（`Dyn` 源进文本叶）、
  D-1097-14（动态行列表按合同排除）、Design 65 §8（状态根未交项）

---

## 0. 结论先行

D-1097-26 不是 lowering 的缺陷，是 **AGE 对象字面量的值域设计** 与 **Dyn 的物化表示**
两处既有边界叠加出的结果。任何一处不改，treeview/filetree 都不可能越过。三条候选路线里
**只有 B 能同时满足递归与现有 Dyn 语义**；A 与 C 各有硬性缺口（§4）。

---

## 1. 现象与实测链路

treeview / filetree 的模型初值是**对象字面量数组**：

```at
var tvNodes List<TreeNode> = [
    { id: "project", label: "project", … children: [ { … }, … ] },
    …
]
```

`TreeNode` 自带 `children List<TreeNode>`，即**经 List 自引用的记录**。

MIR 实测（`ACE_DUMP_MIR`，`d___age_ev_init`）：

```text
ListNew { dst: 326, list_ty: 40, cap: 4 }        ; 40 = List<TreeNode>
Move    { dst: 20, src: 326 }
…
DynPack { dst: 394, src: 19 }                    ; children 列表被包进 Dyn
ObjectNew { dst: 395, keys: [...], vals: [..., 394] }
ListPush { root: 20, value: 395 }
…
DynPack { dst: 416, src: 20 }
DynTake { dst: 417, src: 416, ty: 7 }            ; 7 = TreeNode（递归）
Aggregate { dst: 418, record_ty: 5, operands: [... 415, 417] }
```

验据拒绝：

```text
mir.dyn.whitelist: DYN_TAKE type operand 7 is outside the erasable closure
```

`dyn_whitelisted` 对 `TreeNode` 的判定必然失败：`TreeNode → children → List → TreeNode`
是回边，而该函数的规则是 **"path-based cycle detection（只允许 DAG 共享，不允许回到当前路径）"**
（`av-core/src/mir_verify/mod.rs:1638` 的注释与实现）。同一函数里 `List` 分支还要递归进元素型，
所以连 `List<TreeNode>` 本身也不在闭包内。

---

## 2. 两处根因（各自独立，缺一不可）

### 2.1 对象字面量的值域是 `Object(Dyn)`（resolver 层）

`resolve.rs` 把对象字面量收敛成单元素型动态对象：成员访问路径的注释明写

> AGE 对象字面量仍是**单元素型**（heterogeneous 装载是 S1 后续件）

于是 `children: [ … ]`（本该是 `List<TreeNode>`）在 HIR 里先被 `DynCast` 成 `Dyn`，
再作为 `ObjectNew` 的 value。lowering 只能照发 `DynPack`。**这不是 lowering 可以自行纠回的**：
到了 `ObjectNew` 时字段的类型信息已经不在了。

### 2.2 `DynType` 是有限物化树（运行期表示）

`av-core/src/dynamic.rs:197` 的 `DynType` 是递归 enum，但构造是**按值物化**的一棵树：

```rust
Record { owner, name, fields: Vec<DynField> },
List(Box<DynType>),
```

一个经 List 自引用的记录没有有限物化展开。所以在当前表示下，**递归类型在 Dyn 里无解**，
不是"阈值放宽"能救的。

---

## 3. 为什么不按合同排除（先说明，供裁定）

D-1097-14 的先例是"所需载体正落在 §8 已载明的边界内"——`native-instance-state.md` §8 写的是

> `dyn`/`object` 列表元素与嵌套 `List`/变体元素仍无宿主值型（装载期具名拒）

**递归记录不在这句话的射程内**：这里缺的不是"宿主值型"，而是"值型无法物化成 DynType"。
若要把 D-1097-26 按 §8 排除，需要**扩写 §8 的边界声明**（把"递归记录经容器"写进去），
这是一次合同变更，不只是引用既有条款。这一点必须在裁定里明确。

---

## 4. 候选路线

### A. 对象字面量对该字段绕开 Dyn（只改 resolver 的字段值域）

**做法**：当对象字面量出现在**已声明记录类型**的上下文（`List<T>` 初值、具名构造），
字段值按声明字段型求值，不再统一 `DynCast` 到 `Dyn`；`children` 直接是 `List<TreeNode>`。

**优点**：不动运行期，不动 DynType；MIR 里 `DynPack`/`DynTake` 直接消失。

**硬缺口**：`List<TreeNode>` 里仍然装着 `TreeNode`，而下一层 `ListPush` 需要把对象转记录——
那条路（`push_dynamic_row` → `record_from_object`）同样要 `DynTake ty=TreeNode`。
除非**同时**让对象→记录的构造也走直接 `ListNew`+逐元素 `push`，即**把 §2.1 的单元素型限制
在这一整条构造链上解除**。体量接近重写对象值域，且要保住 026/029 的动态行语义（它们依赖
`Object(Dyn)` 的异构承载）。

**结论**：不是本计划能做的切片；若走这条，需先独立设计"对象字面量的声明型构造"。

### B. DynType 引入句柄节点（改运行期表示）

**做法**：`DynType::Handle { owner, name }`（或 `Ref`）——把递归记录表示为**具名引用**，
物化时只展开到第一次出现，回边用句柄。`DynTake`/`DynPack` 遇到句柄按名比对，
运行期值仍是 Cell 引用（collections 已经是引用语义）。

**优点**：一劳永逸地覆盖递归；不动 resolver 的对象值域；`TreeNode` 与未来任何
自引用结构都成立。

**代价**：
- `dyn_whitelisted` 的环检测要改成"环可表示"（白名单里出现句柄即合法）；
- `DynType` 的相等/派遣/预算遍历（`MAX_DYN_DEPTH`、`frame_slots_bytes` 的 deep_size）全部要认句柄；
- 装载期与运行期两侧同时改，属 L2。

**结论**：最完整，也最贵。

### C. 状态根对递归记录改建 record-cell 镜像

**做法**：treeview/filetree 的数据不进 Dyn 值域，直接作为状态根的 record-cell 树。

**硬缺口**：状态根的 record 布局是**定长字节镜像**（`native/src/layout.rs`），递归记录
没有有限布局——这正是 D-1097-16 (b) 层"根内记录 cell 的嵌套列表叶尚无形式"记的那一条。
而且两页的元素是**列表元素**，不止是根 cell。

**结论**：在 (b) 层关闭前不可行；(b) 层本身也需要递归承载方案，回到 B。

---

## 5. 建议

**推荐 B**，理由：A 的缺口是把对象值域整条链改成声明型（会碰到 026/029 已交付的
动态行语义，回归面大）；C 依赖 (b) 层且最终仍回到递归承载。B 是唯一只增加"新的 Dyn
形态"而不改既有语义的路线。

但 B 是运行期 + 验据两侧的 L2 改动，**不应作为 PLAN-1097 的切片**——1097 是在收 W2 收据，
不是开新的运行时能力。建议：

1. 另立计划（编号待取），先出本设计的 r2（B 的详细方案：句柄的相等语义、预算记账、
   与现有 `DynType` 的兼容、装载期审计如何覆盖）；
2. treeview/filetree 在 1097 记为**外部依赖**，不充 PASS；
3. 若用户裁定 W2 必须在递归之前签发，则**必须同时扩写 §8** 把"递归记录经容器"
   写成具名边界（合同变更），并按 D-1097-14 先例登记为合同具名排除。

---

## 6. 影响面（供评审）

| 项 | 受影响 |
|---|---|
| WAVE2 分母 | 2 页（treeview、filetree），均在已签发 `UI-W1-AV` 的 70 Widgets 分母内 |
| 运行期 | `DynType` 形态、`dyn_whitelisted`、预算遍历 |
| 验据 | `mir.dyn.whitelist` 规则 |
| 既有语义 | 不改对象值域、不改动态行（026/029），不改状态根布局 |
| 规范 | `native-instance-state.md` §8（若走排除）、新增 Dyn 形态条目 |

---

## 7. 未决问题

- Q-69-01：`DynType::Handle` 的相等语义按 `(owner, name)` 还是按结构指纹？
  （按名最小、与 `MirType::Record` 一致；按指纹能兼容跨单元同名记录。）
- Q-69-02：句柄的出现是否让 `dyn_whitelisted` 的深度上限失去意义？（句柄不展开，理论上深度恒定。）
- Q-69-03：装载期审计（`IMPORT_ALLOWLIST` 与物化预算）对句柄形态要新增什么检查？
- Q-69-04：若不立项，W2 是否接受"扩写 §8 边界 + 2 页具名排除"？这需要用户裁定，
  因为它改变 `UI-W2-AC` 的验收边界。

---

## 8. r2 —— 路线 B 的实施合同（已冻结，2026-12-03）

本节只写可验证的合同；"须实测"的条目在实施阶段以用例落实，未落实前不视为已交。

### 8.1 决定（对应 §7 的四个问题）

| 问题 | 决定 | 依据 |
|---|---|---|
| Q-69-01 句柄的相等 | **按受检类型身份**比较：`(owner, name)`，与 `MirType::Record` 的 nominal 规则一致；不做结构指纹 | 用户裁定 2026-12-03。跨单元同名记录沿用既有 nominal 规则，不另开按指纹相等的口子 |
| Q-69-02 预算 | **两本账都记**：① 类型遍历的深度与节点数（`dyn_whitelisted` 与 `DynType` 构造）；② 实际值访问的深度（`pack` / `take_as` / `borrow_as` / `describe` / `deep_size`）。句柄让①有界，但不免除② | 用户裁定 2026-12-03 |
| Q-69-03 装载审计 | 装载时逐个句柄校验：**能解析到同模块类型表里一个合法的 record 类型**，且该类型回到句柄所代表的递归边（§8.4） | 用户裁定 2026-12-03 |
| Q-69-04 两页归属 | 不排除；`treeview`、`filetree` 是 1068/T-04 必验项 | 用户裁定 2026-12-03 |

### 8.2 句柄形态

```rust
pub enum DynType {
    …
    /// r2：递归记录的回边。只在"该记录已在当前路径上出现"的位置产生，
    /// 指回它第一次出现的那次物化。
    Handle { owner: String, name: String },
}
```

- **产生规则**：`MirType → DynType` 的转换在进入一个 record 前查当前路径；该 record 已在路径上 → 发 `Handle`，
  不再展开。首批 `Handle` **只允许出现在 record 字段和 list 元素位置**（U-2 裁定），**不能是顶层**
  （顶层类型按完整 record 物化，与今天一致）；variant 递归载荷保留具名拒绝。
- **兼容**：不含递归边的类型，转换结果与 r1 逐字节相同（不出现 `Handle`）。`Handle` 是新增形态，
  派生 `PartialEq` 仍是类型等价：`Handle{A} == Handle{A}`，`Handle{A} != Record{A,…}`。
- **值侧不变**：句柄处的值仍是 collections 的 Cell 引用（引用语义，今天已是如此）；`Handle` 不引入新的值布局。

### 8.3 验据：`dyn_whitelisted` 的"环可表示"

- 保留路径环检测，但**回边不再判负**：走到 `path.contains(idx)` 时，若 `idx` 是 record 类型，记一次回边并判该分支为真；
  其它类型的回边（list/variant 自引用而无 record 包裹）维持拒绝。
- **递归形态的允许范围**（冻结合同，U-2）：首批只允许"record 经其字段、或经 `List<record>` 一层回到自身或祖先 record"。
  variant 递归载荷保留具名拒绝；不允许 `List<List<…>>` 的无 record 自引用，不允许经过 `Object`/`Dyn` 的回边（这两类本就在语言值面之外）。
- 记账（U-1 冻结）：每个递归类型闭包最多展开 **256 个类型节点**、记录 **256 条回边**，分别计数（`MAX_RECURSIVE_TYPE_NODES = 256`、`MAX_RECURSIVE_BACK_EDGES = 256`）；实际值访问继续受 `MAX_DYN_DEPTH = 256` 与现有字节预算约束。
- 失败一律具名：`mir.dyn.whitelist: recursive edge through a non-record type`、`mir.dyn.whitelist: recursive edge through variant payload`、`mir.dyn.whitelist: recursion budget`。

### 8.4 运行期与装载审计

| 面 | 合同 |
|---|---|
| `pack` / `take_as` / `borrow_as` | 类型比较按派生 `PartialEq`；遇到 `Handle` 时与值的实际描述符按 `(owner, name)` 比对，**不展开**值的子树做类型比对（值子树的访问另记②账） |
| 值访问深度 | `pack`/`take_as`/`describe`/`deep_size`/`frame_slots_bytes` 的递归各记深度，超 `MAX_DYN_DEPTH` 具名失败；环状**值**（对象图成环，而非类型递归）仍被拒，今天即如此 |
| 装载审计 | 每个 `Handle{owner,name}` 必须：① 在同模块类型表解析到一个 record 类型；② 该 record 的某个字段/元素/载荷类型在有限步内回到句柄的发起 record。任一不满足 → `dyn.handle.unresolved` / `dyn.handle.not-recursive`，装载失败 |
| `IMPORT_ALLOWLIST` 与物化预算 | `Handle` 不引入新导入；物化预算按"展开一次的树"计，与 r1 同口径 |
| 可移植冻结（`portable.rs`）/ 快照（`program_snapshotstore.rs`） | `Handle` 须能序列化并回读为同一描述符；回读到不认识的形态 fail-closed |
| JSON 值层（`json_value.rs`） | 树形数据的序列化按值访问记账（②），`Handle` 不改变输出 |

### 8.5 各后端的落点（r1 低估的影响面，r2 实核）

`DynType` 不只在 `av-core`：

| 位置 | 是否触及 | 说明 |
|---|---|---|
| `av-core/src/{dynamic.rs, av.rs, contract.rs, layout.rs, json_value.rs, portable.rs, program_snapshotstore.rs}` | 是 | 值语义、预算、冻结、`dyn_type_equal` |
| `av-core/src/mir_verify/mod.rs` | 是 | `dyn_whitelisted` |
| `av/src/cache.rs` (`split_units` 类型闭包排序，行 1227) | 是 | PLAN-1190 实测 `filetree` 越过前门后首个真错：`unit d_p3_appm3_app___age_p_hidden_runtime_view_0_fragment_0: unresolved type closure`（`TreeNode { children: List<TreeNode> }` 导致按类型依赖拓扑排序无法归零，需允许受检递归 record 边） |
| `lowering/src/hir_adapter.rs` | 须实测 | `DynPack`/`DynTake` 的类型操作数是否需要携带句柄信息 |
| `native/src/{lower.rs, collections_layout.rs}` 与 `collections-runtime` | 是 | AC 的 `DynPack`/`DynTake`、`descriptors`/`json_type_table` 要认 `Handle` |
| `a2x-rust/src/{coll.rs, lower_coll.rs}`、`a2x-ts` 运行时 | 是 | A2R 生成端的类型描述符与运行时要同一规则，否则 A2R 与 AV/AC 分叉 |
| 测试语料（`av/tests/cases/plan11{39,49,52,53,57}_*`、`av_dynamic_*`、`public_dynamic`、`int1026_external_964`） | 须全部保持绿 | 这些是用例的判据，不得因新增形态放宽 |

### 8.6 判据（已冻结，分批落实）

1. **首批正例（PLAN-1190：AV + AC）**：`treeview`、`filetree` 的原 `TreeNode { … children List<TreeNode> }` 经 ACE AV、AC 各自装载（含 `av/src/cache.rs` 递归类型闭包修复、`treeview` `expanded` 列表类型统一），并以原入口验证展开、选择、读回和关闭；另配九层树、宽树、恰好到限（256 节点/回边）正例，两端读回值相同。
2. **三端最终证据（PLAN-1068 接收）**：A2R 递归记录另立跟进，完成后由 1068 接收 AV / AC / A2R 三端最终对账证据；`treeview`、`filetree` 保留为 1068/T-04 必验项。
3. **独立预期**：读回的 `children` 长度与各层 `id` 由用例写死，不从实现输出反推。
4. **反例**：`type A { x List<List<A>> }`（无 record 包裹的回边）具名拒；variant 递归载荷具名拒；句柄解析不到 record 或非合法回边具名拒；值图成环具名拒；超 256 类型节点或超 256 回边预算具名拒；把回边判定改回"一律拒"时正例变红（判定力）。
5. **不回归**：§8.5 的全部既有 Dyn 用例逐例保持绿；026/029 的动态行语义不变。
6. **规范落地**：`native-instance-state.md` §8 的递归记录条目改写为"AV/AC 已承载 + 允许的递归形态（record 字段 / List 元素）+ 256/256 预算 + A2R 跟进由 1068 收口"；`m2-autoui.md` 两页保留在分母内。

### 8.7 冻结裁定记录（2026-12-03 用户确认）

- **U-1（已冻结）**：每个递归类型闭包最多展开 **256 个类型节点**、记录 **256 条回边**，分别计数；实际值访问继续受 `MAX_DYN_DEPTH = 256` 和现有字节预算约束；覆盖九层树、宽树、恰好到限与超限拒绝。
- **U-2（已冻结）**：首批 `Handle` 只允许出现在 **record 字段和 list 元素**；variant 递归载荷保留具名拒绝；沿用 `(owner, name)` 受检类型身份比较与装载时目标记录/合法回边核验，环状值继续拒绝。
- **U-3（已冻结）**：PLAN-1190 首批交付 **AV + AC**（含 `av/src/cache.rs` 递归类型闭包修复与 `treeview` `expanded` 列表类型统一），两页以原入口验证展开、选择、读回和关闭；A2R 递归记录另立跟进，由 PLAN-1068 接收三端最终证据并保留两页为 1068/T-04 必验项。
