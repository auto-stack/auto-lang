# auto-mir: 定长数组类型与 `ArrayNew`（PLAN-1355）

来源：[Design 82](../../../design/82-fixed-length-array-type.md)。

## 类型与指令

- `MirType::Array(ArrayTypeRef { len, elem })`：与 `List` 不同的类型，长度是类型的一部分。
- `MirInstr::ArrayNew { dst, array_ty, elems }`：以等长元素构造数组。

## 校验（`mir_verify`）

- 类型表准入；元素域检查（元素类型须在允许的集合内）。
- `ArrayNew` 的 `elems` 个数必须等于声明长度，每个元素类型须为元素类型。
- 改变长度的指令（`ListPush`/`ListInsert`/`ListRemove`/`ListClear` 等）作用于 `Array` 时拒绝。
- 定义、操作数与初始化数据流登记与 List 指令同规则；所有权侧 `ArrayNew` 按移动语义归格。

## 执行（AV）

- `ListBuf` 带定长标记；`ArrayNew` 分配恰好 `len` 个元素并封存。
- 封存节点上的改长度指令在运行期拒绝；越界下标走列表下标失败通道。

## 线格式（ABC）

- 版本 6：`TY_ARRAY = 25`、`OP_ARRAY_NEW = 0x5A`。
- 以 `AVAD` 魔数族加 `ABC_ARRAYS_VERSION` 标定数组世代；旧版本（v3）解码遇到数组节点时降级拒绝。
  不含数组的模块仍按 v3 往返。

本页取代 [collection-place-profile](collection-place-profile.md) 中「`[N]T` 按 List 处理」的部分。
