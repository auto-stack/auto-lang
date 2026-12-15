# auto-a2r: A2X 输出的定长数组（PLAN-1357 / PLAN-1348）

A2X 的共享语义视图（`Ty::Array(u32)`）是 Rust 与 Python 两个出口的共同输入；规范签名与语义指纹都携带长度
（见 [fixed-length-arrays](../auto-semantics/fixed-length-arrays.md) §4）。

## A2R（Rust 输出）

- `pub type A2xArray<E, const N: usize> = A2xList<E>`：传输与存储沿用列表，类型参数保留长度。
- 构造：`a2x_coll_array_new::<E, N>(Vec<E>)`，长度由编译期保证，不在运行期断言。
- 箱带 `fixed: bool`；`push`/`insert`/`remove`/`clear` 在定长箱上拒绝。
- 数组形参按列表形参的借用规则渲染（`&'a mut A2xArray<E, N>`）；嵌套行作为实参时的借用限制见 D-1346-03。

## A2Py（Python 输出）

- `A2xList.fixed` 标志；`a2x_array_new` 构造并置位；`push`/`insert`/`remove`/`clear` 在定长列表上抛错。
- 释放路径在 `a2x_list_clear` 之前解除定长标志。

## 其他出口

- A2TS：定长数组的具名拒绝 `a2ts.array-unsupported`。
- A2C：未接线，无专门测试（D-1348-03）。
