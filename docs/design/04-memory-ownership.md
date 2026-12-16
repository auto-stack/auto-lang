# 04 - Memory and Ownership

<a id="status"></a>

## Auto 内存安全与确定性回收

2026-12-13 · 长期设计。交付进度、待验收项和后续候选统一见[内存路线](strategy/auto-memory-roadmap.md)。本章说明语言原则和当前 ACE 的保证边界。[Design 44](44-av-data-layout-place-and-ownership.md)详述 AV 表示，[Storage 专题](memory/storage-and-allocation.md)讨论内存从哪里分配。后端已交付行为以对应规范和可复验用例为准。

<a id="design"></a>

### 面向使用者的原则

Auto 的目标是让普通代码无需手写 `'a`、`'b` 等生命周期参数。读者应当能判断谁有权使用值、何时失效、何时释放以及是否发生复制或共享。回收以所有权、作用域退出、显式关闭或最后持有者释放为依据，不引入追踪式 GC。遇到无法证明安全的操作，规定明确的编译诊断或受检运行期错误。未确定的语义保持待裁定，不以猜测所有者、隐式深拷贝或隐式共享消解歧义。

区分三个可单独验证的承诺。以将 `k.move` 交给容器为例，源绑定失去使用权，接收者取得销毁责任，底层存储可以继续存在。容器再转移该值时，责任随值传递。借用有效期间不得发生冲突写入或移动。最后一个合法持有者退出后才应结清相应资源。整个过程是否使用引用计数，需要检查具体后端表示和成本。

| 问题 | 需要的证据 | 不能据此推论 |
|---|---|---|
| 这个绑定还能用吗 | 对同一程序比较读取接收者和读取已移走源的结果，记录拒绝阶段及原因 | 编译失败就说明所有权检查生效 |
| 资源何时释放 | 按对象身份记录创建、转移、关闭、最后释放或交给宿主，分别核对正常、错误和取消出口 | 程序退出成功、计数相等或操作系统收回进程就代表逐对象释放 |
| 执行成本是什么 | 区分借用、复制、共享、保留缓冲和分配器缓存，测量存活上界及必要的引用计数操作 | 语言层唯一所有权就代表实现中没有 RC |

### ACE 当前边界

以下限定在已验收的类型、入口和平台。普通源码、特定编译入口、手工 MIR 和宿主 ABI 的证据分别记录。旧版“局部分析、一次调用者分析、再次逃逸转为共享”是历史思路，不能据此估算 ACE 的覆盖率或 RC 占比。

- **共享检查。** 源码前门和 Checked HIR 约束参数、捕获和转移。[MIR 验证](../../crates/av-core/src/mir_verify/mod.rs)对拥有型和集合域复用[数据流分析](../../crates/av-core/src/ownership.rs)。合流时初始化要求所有路径成立，移动、释放和活跃借用考虑任一可达路径，循环迭代至状态稳定。返回视图需保留有效根，本帧局部根逃逸受限。受测入口能区分 `mir.use-after-move`、`mir.mut-conflict` 和 `mir.borrow-escape`。分析资源耗尽单列。
- **AV。** [ABC 装载](../../crates/av-core/src/abc_verify.rs)重新验证。[运行时表示](../../crates/av-core/src/contract.rs)中 `StrHandle` 使用 `Rc<StrBuf>`，`StrViewSrc::Share` 可延长缓冲存活，`ListHandle` 使用 `Rc<RefCell<ListBuf>>`。容器位置另有结构与元素代次，受测失效访问在读写前报错。限定的共享捕获有独立语义。详见[借用、移动和存储](../specs/auto-av/language-parity.md)与[位置规则](../specs/auto-av/place-ownership.md)。
- **AC。** [原生降层](../../crates/native/src/lower.rs)区分拥有型文本替换和借用切片，前者在覆盖槽前释放旧值。调度器收尾检查任务和文本余额，有残值时走专用退出码 72。普通非调度入口仍须独立给出释放证据。闭包、任务消息和回复的支持范围按入口核定，见[调度规范](../specs/auto-ac/native-async-scheduler.md)。
- **宿主。** 挂起需要保留有效的拥有值，已移交的外部视图可活到最后一次合法关闭。取消请求、实际到达取消点、任务结束和最后释放是不同事件。外部强制终止只能验证进程回收。验收使用[资源生命周期观察合同](../specs/auto-test-case/resource-lifecycle-observations.md)，观察本身不得延长对象寿命或触发清理。

### 未来语言设计问题（P2，未定案）

| 方向 | 待讨论的选择 | 将来用什么判断 |
|---|---|---|
| 普通借用与返回来源 | 在多参数、分支、跨模块和递归调用处推导来源集合，评估显式指明所有者的最小提示 | 单一来源自动推导，多来源仍能解释有效期，无法证明时指出冲突路径和可行修改，无需手写生命周期参数 |
| 少写借用绕行代码 | 评估最后使用点、互不重叠字段、受控更新、移动后重新初始化及错误退出恢复 | 用真实容器更新和提前退出实例比较需要抽出再放回的次数，确认每条路径上的销毁责任 |
| 普通引用零 RC | 将普通借用与用户有意共享分开，比较编译期证明、稳定存储和明确拒绝的可用性及成本 | 对声明支持的普通引用给出不依赖 RC 的证据，单列真正共享和宿主保留，不以百分比替代证明 |
| 树与有意共享 | 评估唯一所有权、稳定节点存储、受控父级反向引用，以及显式共享关系的环处理 | 覆盖扩容、换父、摘除、销毁、重入和别名冲突。字段名 `parent` 本身不产生特殊语义，弱引用、关系声明和具体语法均未选定 |

上述候选不改变现行 ABI、参数默认值、源语法或后端表示。先完成当前行为验收，再决定设计取舍。

## 历史设计与旧引擎背景

[PLAN-667 的证据](../plans/reports/667-memory-safety-evidence.md)描述旧 AutoVM 帧与 RC 保护、旧 A2R 逃逸分析及当时未接线的 `ownership/` 模块。ACE 的共享 MIR 分析有独立实现。以下历史提案保留早期术语与示例，包含 `hold`、参数模式、生命周期分层、跨任务共享和嵌入式栈估算，均须按当前入口逐项核实。

### The Trinity: view, mut, move

The original proposal groups access into three modes. Costs depend on the backend.

| Mode | Permission | Ownership | Call Site Syntax |
|------|-----------|-----------|-----------------|
| `view` | Read-only | Borrowed | `obj` (default) or `obj.view` |
| `mut` | Read-write | Borrowed | `obj.mut` |
| `move` | Full ownership | Transferred | `obj.move` |

The fourth operation, `clone`, is explicit and carries O(N) cost with parentheses as a visual warning: `obj.clone()`.

**Definition site** (function parameters):

```auto
fn print_user(u User) { ... }         // implicit view (default)
fn update_user(u mut User) { ... }    // explicit mut
fn consume_user(u move User) { ... }  // explicit move
```

**Call site** (postfix accessors):

```auto
let data = User{...}
process(data)           // view (default magic)
update(data.mut)        // mut (warning: data is being modified)
consume(data.move)      // move (data dies after this line)
backup(data.clone())    // clone (expensive, visually marked with ())
```

**Key asymmetry**: At the definition site, the default is `view` (safe, no annotation needed). At the call site, the default is also `view` (just pass the variable). When something more powerful is needed, both sides must agree -- `mut` or `move` at the definition requires `.mut` or `.move` at the call.

### Move Semantics

When a parameter is declared `move`, the function takes absolute ownership:

```auto
fn consume_user(u move User) {
    u.age += 1   // OK: move parameters are fully mutable inside the function
}
```

Inside the function, `move` parameters are implicitly mutable -- no additional `mut` declaration needed. After the call, the original variable is dead and cannot be used.

For resource types (lists, files, `!T` error values), assignment with `=` is prohibited. Transfer must be explicit:

```auto
let result = read_sensor()   // result is !int
let b = result.move          // explicit transfer; result is now dead
```

### Deprecated Keywords

- **`take`**: Replaced by `move`. The word "take" conflicts with collection methods (`take(n)` gets the first n elements). Retained as a deprecated alias for backward compatibility.
- **`copy`**: Removed entirely. Hidden deep copies violate the "transparent costs" principle. For heavy types, use `move` and let the caller decide whether to `.clone()`. For trivial types (int, bool), the transpiler automatically uses register-passing -- no keyword needed.

### Path Binding with `hold`

Deep data modification is a known pain point in ownership-based systems. AutoLang introduces `hold` for temporary path binding:

```auto
hold x.y.z as value {
    value.field = new_value
    // borrow released automatically at end of block
}
```

The `hold` expression (`ast/hold.rs`) records a path expression and a binding name. The compiler:
1. Records the access path (no immediate borrow).
2. On block entry, locks the intermediate structures to prevent conflicting access.
3. Materializes the path into a mutable reference.
4. On block exit, releases the borrow.

Generated code is equivalent to a scoped mutable borrow with compile-time offset calculation -- zero overhead compared to raw pointer access.

### Storage Modifiers

AutoLang uses four storage types, collectively called "storages" (存量):

| Keyword | Name | Mutability | Scope | Use |
|---------|------|-----------|-------|-----|
| `let` | Fixed quantity (定量) | Immutable | Block-scoped | Default for values |
| `mut` | Variable (变量) | Mutable | Block-scoped | When modification is needed |
| `const` | Constant (常量) | Immutable | Global | Compile-time constants |
| `var` | Phantom (幻量) | Mutable | Inferred | Type-inferred mutable binding |

The term "storage" (存量) replaces the contradictory "immutable variable" / "mutable variable" terminology. Each storage type has a distinct name reflecting its nature.

### Lifetime Levels

AutoLang defines a hierarchy of lifetime levels, from permanent to instantaneous:

| Level | Name | Chinese | Scope | Example |
|-------|------|---------|-------|---------|
| 0 | Immortal | 长生不老 | Survives program end | NVM-backed data |
| 1 | Process | 寿与天齐 | Program lifetime | Global variables |
| 2 | Shared (RC) | 六道轮回 | Reference-counted | Heap objects |
| 3 | Task | 浮生若梦 | Task completion | Task-local state |
| 4 | Start/Stop | 缘起缘灭 | Manual stop | Managed resources |
| 5 | Period | 白驹过隙 | One frame | Game loop state |
| 6 | Scope | 朝生暮死 | Block exit | Local variables (default) |
| 7 | Instant | 瞬息蜉蝣 | Single statement | Temporary values |

Global variables default to Process level. Local variables default to Scope level. The `task` keyword assigns `@Task` lifetime to its members.

### Parameter Passing: Semantic View, Implementation Copy

The default parameter mode is semantically `view` (immutable reference), but the transpiler applies automatic optimization:

**For trivial types** (int, float, bool, char, byte): The transpiler generates direct value passing (register copy) instead of a pointer. This is faster on modern hardware while maintaining the same immutability guarantees. The frontend type checker still enforces immutability -- attempting to modify a `view` parameter is a compile error regardless of how it is passed at the machine level.

**For heavy types** (String, Vec, struct): The transpiler generates reference passing (`&T` in Rust, pointer in C).

The optimization is transparent to the programmer. From the user's perspective, all default parameters are `view` -- the implementation detail of copy-vs-reference is an ABI concern.

### Cross-Task Safety

Tasks communicate through ownership transfer (move semantics) by default, ensuring no two tasks can simultaneously write to the same memory. When shared access is required:

- The `shared` type provides atomic reference counting (ARC).
- On MCU, hardware atomic instructions handle preemptive task switching.
- Static analysis validates `shared` object access in interrupt service routines.

### Concurrency: Stack Analysis

For embedded targets with constrained memory, the compiler analyzes the call graph of each task to compute the maximum stack depth. Stack space is reserved at compile time, eliminating runtime stack overflow risk.

## 内存分配专题：Storage 与资源实例

[Storage 与内存分配资源](memory/storage-and-allocation.md)（2026-11-09，设计方向 r1）补充本章：以 `List<T, S>`/Storage 为用户层主模型，prelude 提供默认政策，Storage 实例保存实际内存来源；按需在底层抽取共享分配接口，不预先要求 Zig 式处处传 allocator。容器布局、分配资源与 view/mut/move/析构分别承担职责。

固定容量只限定容量，存储位置和操作失败条件需另行说明。无 libc、无通用堆和严格无运行期分配分别定义。接口、实例构造、ABI 与验证范围以对应标准库规范为准。

## P0/P1 验收对账（PLAN-1338，2026-12-16）

[PLAN-1338](../plans/archive/1338-ace-memory-safety-acceptance.md) 在不改动既有语义、ABI 与 GC 策略的前提下，在 Windows x86-64 上完成了普通源码所有权（P0）与确定性回收（P1）的 AV 与直接 AC 双端实测对账；现行行为与边界分别沉淀于 [AV 语言能力矩阵](../specs/auto-av/language-parity.md)、[资源生命周期观察合同](../specs/auto-test-case/resource-lifecycle-observations.md) 与 [原生调度车道规范](../specs/auto-ac/native-async-scheduler.md)，路线进度见[内存长期路线](strategy/auto-memory-roadmap.md)。P2 的新语法推导与普通引用方案仍处于候选待设计阶段，维持下文既有开放问题。

<a id="open-questions"></a>

## Historical open questions

- How to infer a returned view’s owner and explain ambiguous sources without user-written lifetime parameters.
- How `hold` path binding interacts with the enum pattern matching system.
- Whether `shared` should be a keyword or a library type.
- The exact rules for when the compiler can prove "last use" and automatically insert a move.

## Source Documents

- [raw/memory.md](raw/memory.md)
- [raw/new_memory.md](raw/new_memory.md)
- [raw/value-access.md](raw/value-access.md)
- [raw/param-passing-default.md](raw/param-passing-default.md)
- [raw/storages.md](raw/storages.md)
