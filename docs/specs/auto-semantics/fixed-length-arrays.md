# auto-semantics: fixed-length arrays `[N]T`（PLAN-1355/1356/1357/1348）

来源：[Design 82](../../design/82-fixed-length-array-type.md)。本页记录已实现并经测试的行为；
未支持项在末尾具名列出。

## 1. 类型

- `[N]T` 是与 `[]T`（`List<T>`）**不同的类型**，`N` 为非负整数字面量（含 0）。长度参与类型身份：
  `[2]int`、`[3]int`、`[]int` 两两不同，不隐式互转。
- 维度可任意嵌套并与动态维度混用：`[2][3]int`、`[][3]int`、`[3][]int`。
  `[][3]int` 的行长是固定的，行数可变；`[3][]int` 的三行各自是动态列表，行数固定。
- 表示：HIR `TypeKind::Array{len, elem}`、MIR `MirType::Array`、字面量 `ArrayNew`、ABC `TY_ARRAY`/`OP_ARRAY_NEW`。

## 2. 构造与写入

- 明确类型上下文中，字面量元素数必须等于 `N`（每一维都查），否则 `source.array-length`
  （嵌套行长短写作 `source.array-length`，整行异长赋值写作 `source.type-mismatch`）。无类型上下文的
  字面量仍是动态列表。
- 负长度与超过元素上限的长度在分配前拒绝：`source.array-length`。
- 可按下标替换元素；整体赋值的右值必须是同长度同元素类型的数组。
- `push`/`insert`/`pop`/`remove`/`clear` 不能作用于定长维：静态可见时 `source.array-size`。
- 定长数组作为拥有值传入 `push` 时按 List 规则需要 `.move`；数组字面量不能直接作为 `push` 的实参
  （先绑定到带类型的局部量，见 §6）。
- 下标越界在运行期受控失败（同 List）。

## 3. 切片

`xs.slice(start, end)` 对定长数组可用，结果是**只读**元素视图（与 List 切片同一规则）：
借它写回拒绝 `source.slice-escape`。切片不保留长度信息，不能赋回定长数组。

## 4. 签名、跨包与缓存身份

- 函数参数、返回值与跨包导出签名携带长度：调用方以其他长度或动态列表传参在绑定期拒绝，
  与模块绑定顺序无关。
- A2X 规范签名与语义指纹包含长度（`([2]i32)->i32`）；数组字面量按元素类型与长度进入函数指纹，
  调用方指纹含被调方签名，因此导出长度变化使旧调用方缓存失效。

## 5. 后端

| 后端 | 状态 |
|---|---|
| AV 执行 | 支持（`ArrayNew`、定长封存节点） |
| AC 原生 | 支持（`mn_coll_list_new` + 插入 + `mn_coll_array_seal`，封存节点拒绝增删） |
| A2R | 支持（`A2xArray<E, N>` 是带 `fixed` 标志的列表别名，运行期守卫增删） |
| A2Py | 支持（`A2xList.fixed` 运行期守卫） |
| A2TS | 具名拒绝 `a2ts.array-unsupported` |
| A2C | 未接线；定长数组在该出口无专门测试（见债务记录） |

## 6. 未支持与已知边界

- 不支持常量表达式长度（仅字面量）、常量泛型、隐式补零、截断、自动扩容。
- 不支持定长数组与 List/Slice 之间的转换。
- 常量下标的越界不在编译期报告（运行期受控失败）。
- API 生成：传输布局保持 `Vec<T>`/JSON 数组；Tauri 命令在调用适配层之前逐维校验长度，
  不符即 `Err(String)`，命令返回类型因此为 `Result<T, String>`。其他生成入口未接线（记录原拒绝）。
- AGE：store model 的 `[N]T` 字段按定长处理；`insert`/`remove` 由 handler 转移检查先行拒绝
  （`source.age.widget-runtime-handler`）而非 `source.array-size`。
