# auto-mir: 数组切片的降低（PLAN-1347）

切片不新增 MIR 表示。`xs.slice(lo, hi)` 发出隐式 `let` 与一次越界探针，探针经所有者自身的下标失败通道
（`av.trap.list-index`）失败；之后：

| 源码 | 降低 |
|---|---|
| `s[i]` | `start + i` 的一次下标属性读 + `0 <= i < s.len()` 守卫 + `ListGet{root, start+i}` |
| `s.len()` | 读长度局部 |
| 其余（写元素、其他方法、作为 List 实参、复制、闭包捕获、`for`） | 不降低，resolve 期 `source.slice-escape` |

`Slice<T>` 形参只在 `fn_sig_of_coll` 与 resolve 的签名识别里存在，用于跨模块的 `Slice<T>` 实参类型不匹配拒绝。
冻结的 grammar-id 用例随 core 套件通过，本计划未改任何产物格式。
