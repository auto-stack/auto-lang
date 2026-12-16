# auto-semantics: 只读数组切片（PLAN-1347）

来源：[Design 80](../../design/80-array-types-and-slices.md)。切片是 resolve 层的局部别名，不是运行期值，
也没有新增 HIR/MIR 类型或节点（1347 的设计偏离，复审接受，见该计划 §9）。

## 1. 创建

- `xs.slice(lo, hi)`（AGE 拼写 `xs[lo..hi]`）只在 `let` 与一次性的调用探针里发出。
- 切片存活期间其所有者不变：`push`/`pop`/`insert`/`remove`/`clear`、下标写、整体替换（`=` 与 place-assign）、
  把所有者再传给其他函数，均报 `source.slice-owner-frozen`（诊断跨「修改」与「切片创建」两处）。块退出即解冻。
- 切片不是值：复制到新绑定、闭包捕获、`for` 迭代、写入元素、其他方法、作为 List 实参均报 `source.slice-escape`。
  `Slice<T>` 出现在返回类型、字段、元素类型上均具名拒绝。
- **逃逸后次生诊断抑制（PLAN-1360，闭合 `D-1347-04`）**：`var t = s` / `let t = s` 触发 `source.slice-escape`（锚点保留在被复制的 `s` 上）后，为 `t` 绑定恢复期切片标记以抑制后续 `t.len()`、`t[i]` 的连带 `source.undefined`/类型错误；同一函数体内其他不相关的独立错误仍照常报告，合法邻例 `s.len()` 不受影响。

## 2. 读写

- `s[i]` 展开为「下标属性值一次 + `0 <= i < s.len()` 守卫 + `ListGet{root, start+i}`」。
- `s.len()` 读长度局部；越界下标与非法定界均经所有者自身的下标失败通道 `av.trap.list-index`。
- 定长数组（`[N]T`）的切片同样可用，规则一致（PLAN-1348）。

## 3. 范围外

- 不支持：迭代切片、`for x in s`（具名拒绝）、切片嵌套的修改诊断、闭包捕获的连带诊断收口。
- AC/A2R 侧的地址与元素复制计数探针未做；现有证据是 AV 账本与三端同值。

降低细节见 [array-slice-lowering](../auto-mir/array-slice-lowering.md)。
