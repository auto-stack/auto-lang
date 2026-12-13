# Design 80 · 动态数组、借用切片与定长数组

2026-12-13 · 目标设计，待实施。用户已同意让 `[]T` 表示动态数组。以下分期和首批支持范围为建议。进度由 [v0.6 M3-A](../roadmap-v0.6.md#array-types) 维护。

## 1. 一条可递归的类型规则

| 类型 | 如何读 | 允许的操作 |
|---|---|---|
| `[]T` | 长度可变的数组，与内建 `List<T>` 同一类型 | 沿用 List 的构造、索引、扩缩容、复制、借用和移动规则 |
| `Slice<T>` | 对已有存储的一段只读借用 | 在有效范围内读长度和元素，不能改变所有者或带走元素 |
| `[N]T` | 长度为 N 的数组，N 参与类型身份 | 可变绑定允许等类型元素替换，不能增删元素 |

从左向右读外层到内层。`[][]int` 的各行可长短不同，`[][3]int` 可追加三元行，`[3][]int` 有三行且每行可增长。`[2][3]int` 有两行三列。类型不承诺连续矩阵、栈分配或 C ABI。参数传递的借用与移动由[所有权规则](04-memory-ownership.md)决定，写 `[]T` 本身不会要求复制或转移。

目标示例（分期开放）：

```auto
var rows [][]int = []
var row List<int> = [1, 2]
rows.push(row)
var rgb [3]int = [20, 30, 40]
```

## 2. 现状与风险

- [文法](../../grammars/auto-source.at) 的 `age-list-ty` 依入口限制元素和长度。[投影](../../crates/core/src/source/cst/project.rs) 的 `classify_word_at`（元素递归调用 `classify_storage_word`） 在部分位置把两种方括号注解都转为 List，并把存储位的 str 转为 Str。[组件字段](../../crates/core/src/source/age_component.rs) 与[视图访问器](../../crates/core/src/source/cst/frontdoor.rs)还会自行判断拼写。不能据此推断所有位置已支持嵌套或检查了长度。
- [普通包](../specs/ace-migration/m2-modules.md)已有列表返回值，[AGE](../specs/ace-migration/m2-age.md)有可写状态列表。[教程](../tour/ch07-collections/01_arrays.at)却把 `[]T` 解释为视图。[旧文件接口](../specs/auto-lang/vm/native-fs.md)提到生成 Rust 借用参数。宿主借用可能只是传参优化，需核实当前 Auto 调用者能观察的行为。
- [冒号切片](../specs/auto-syntax/grammar-contract.md)已有 Python 对象语义。首批保留它及文本 slice 的原行为。显式类型出现次数不能衡量运行时借用频率。

### 联合 M2 复核（2026-12-13）

[联合标签验收](../reviews/1336-windows-joint.md)的源码基线是 `cae97b7a8f1d`。以下是静态核查，运行结果由各计划在专树复验。

- **动态数组。** 普通语言的 [325-array-copy-nested](../../crates/auto-lang/test/cases/language/15_generics/list-methods.case.ad) 已用嵌套 List 检查深复制。[旧集合入口](../../crates/core/tests/cases/collections_rejects.rs)则要求拒绝嵌套。只在普通语言的现有 List 能力范围补齐类型写法，保持各入口的准入规则。
- **借用。** [现行文件声明](../../stdlib/ace/avrs/file.at)使用 `List<u8>`。[1305 测试](../../crates/abi/tests/cases/ffi_1c_owned_str_bytes_1305.rs)区分调用时借用与返回时拥有。现有宿主参数传递和新语言视图分别验证。ACE 将 byte 与 u8 解析为同一无符号类型，[Tauri 生成器](../../crates/auto-api-contract/src/targets/tauri.rs)的 `to_rust_type` 却把 byte 映为 i8。新增拼写不能悄悄改变边界类型。
- **定长。** [参数分类](../../crates/auto-api-contract/src/contract.rs)对两种方括号写法均产生 Array，Tauri 也都可能发射 Vec。传输容器本身无法证明长度。已支持的入口需保留声明约束并在写入前校验，未支持的组合明确拒绝。

## 3. 迁移次序与发布边界

1. **动态数组先行。** 联合 `v0.6-M2` 已签收并回读，1346 可进入 M3-A 首批实施。先用标签对应的工具和源码记录旧行为，再与实施基线比对。类型位置递归解析 `[]` 前缀，与内建 List 共用类型身份、泛型实例、布局和运行库。保留原拼写和位置供诊断。现有 `List<T>` 和 `List<T>.new()` 继续支持，无弃用期限。保留无注解字面量的推断规则。暂不开放 `[]T.new()`。
2. **切片单独验收。** 在 [1338 的 P0 规则](strategy/auto-memory-roadmap.md)明确后，先提供同步调用期间的只读视图。首批建议用显式 `xs.slice(lo, hi)` 接收动态数组的半开区间，非拥有且无元素缓冲复制。先查方法冲突和签名。禁止隐式转换、逃逸、并发转交和借用期内改变底层存储。可写缓冲继续走已验证的接口。可写切片、借用返回与普通数组冒号表达式留待独立设计。
3. **定长数组独立保长。** 在类型检查和所有公共签名保留长度，先支持非负整数字面量和嵌套组合。值传递沿用元素的所有权约束。下层可复用已有存储，但所有可改长度的出口必须封闭，包括通过别名、跨模块写入和组件状态更新。与动态数组之间不隐式转换。常量泛型、通用矩阵和 FFI 布局另议。

每步独立合并和回退。若第一步查出真实旧视图会改变含义，先隔离受影响入口并提供迁移方案，必要时调序先交切片。未解决前禁止将该入口按动态数组发布。旧的定长标注若实际依赖增长，逐个核实后显式迁往动态类型。外仓由对应维护者验收。不得靠按调用位置猜类型、静默复制或批量替换源码规避不兼容。

## 4. 演进与验证

M2 保持原签收范围。M3-A 在同源 AV、AC、A2R 上比较结果、所有权、错误阶段与资源释放。每阶段记录语法和类型身份变化，验证增量重编译与冷构建一致。涉及持久类型、签名或指令变化时更新相关版本并拒绝不兼容旧产物。冻结实验 profile 的限制不得借机放宽。

沿用 [Design 78 §4](78-v06-aace-and-product-architecture.md#bootstrap) 的种子要求。先用小型 AAC 等价样例验证，再让能解析新写法的种子自举并留存恢复路径。此后才考虑把 AAC 主体和公共标准库示例逐步迁往新写法。各阶段只发布已实测的范围，文档与示例保留兼容写法说明。
