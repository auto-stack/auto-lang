# Design 69 —— AGE 对象值域的单元素型限制与递归记录承载（L2 草案 r1）

- **状态**：草案，待评审（2026-12-01）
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
