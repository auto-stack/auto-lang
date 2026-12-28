---
status: proposed
describes: target-state
created_at: 2026-12-08
updated_at: 2026-12-08
implemented_by_plans: []
---

# Design 76：ACE 按需/增量/流式静态管线与真解释器架构

关联：[Design 39 增量语法平台](39-ac-incremental-syntax-and-language-platform.md)、[Design 40 产物与全局缓存](40-compiler-artifacts-and-cache-lifecycle.md)、[Design 42 语义元信息与 CTE](42-semantic-metadata-inference-and-comptime.md)、[Design 43 ACE 统一架构/Typed MIR/ABC](43-ac-av-typed-mir-and-abc.md)、[Design 44 AV 数据布局与所有权](44-av-data-layout-place-and-ownership.md)、[Design 60 ACE Rust 路线](60-ace-rust-route.md)、[三阶段实施路线](strategy/ace-demand-driven-streaming-roadmap.md)、[ACE 后端演化总路线](strategy/auto-native-backend-evolution.md)。

---

## 0. 背景与问题诊断：为什么现有 ACE/AV 退化成了“无缓存的 AOT 编译器”

ACE 在 [Design 43](43-ac-av-typed-mir-and-abc.md) 中确立了“解释器（AV）、按需/优化 JIT（AJ）、提前编译（AC）与源码转译（A2X）共享同一套语义权威与分层产物缓存”的融合架构（参考 V8 Ignition/TurboFan 与 WebAssembly 的分层执行思想）。

但在大型真实工程 `auto-edit`（11 个 `.at` 源单元、约 6,400 行源码，其中 `editor_store.at` 单文件约 3,900 行、60+ 状态字段与 100+ 事件处理函数）接入 `-r av` 后，暴露出严重的架构漂移：每次启动 `auto run -r av` 都会出现约 38–42 秒的无响应阻塞，且二次启动完全不加速。根因并不在“静态检查太重”，而在当前实现把静态管线做成了**进程内、整包全量、一次性批处理且零持久缓存**：

1. **包前门强制整包急切编译**：`auto-ui` 运行时桥接（见 [live.rs](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_package_bridge/live.rs) 的 `compile_age_package_widget_runtime`）在首帧渲染前，对整个应用及全部依赖模块、所有 widget、所有 `on` handler 和所有分支 view 执行全量 CST 解析、包绑定、脱糖与类型检查。
2. **`WidgetProgram::prepare` 整包降阶 + 冗余编码往返 + 零落盘**：在 [live_session.rs](../../experimental/ace/crates/av/src/age_package/live_session.rs) 中，`WidgetProgram::prepare` 对整包约 2,660 个生成的 MIR 函数执行整模块 `verify_mir(&mir)`，随后对每个单元同步执行 `crate::cache::split_units(&mir)` → `WireCodec::LegacyAbc.encode(&unit)` → 立即内存 `admit_bytes`（`verify_abc`）→ `FunctionCode::admit_unit`。全部结果仅留在进程内存中，未写入 [Design 40](40-compiler-artifacts-and-cache-lifecycle.md) 的 `ManagedStore`，进程退出即丢弃。
3. **既有增量底座仅覆盖极窄切片**：ACE 仓内实际已有函数级增量与查询缓存雏形——`PLAN-828`（[session.rs](../../experimental/ace/crates/av/src/session.rs) + [program_snapshot.rs](../../experimental/ace/crates/av-core/src/program_snapshot.rs)）验证了单函数 `verify_function` / `lower_function_unit` / `FunctionCode` 与 `ProgramSnapshot` 按函重链接，`PLAN-934/950`（[source-query/src/lib.rs](../../experimental/ace/crates/source-query/src/lib.rs) 与 [modules/packages.rs](../../experimental/ace/crates/source-query/src/modules/packages.rs)）实现了签名/体版本键与 `ManagedStore` 持久化。但两者目前仅覆盖 `SourceProfile::Scalar`（`i32`/`bool`）与单文件会话，完整 `Auto` 类型与 `AGE/AutoUI` 包路线均在入口处回退到整包全量编译。

**核心架构纠偏**：

> “所有执行代码必须通过完整的 AC 静态前端（含名称解析、类型检查、所有权/生命周期与 MIR 准入）”与“AV 作为真解释器按需边执行边推导、编译并缓存字节码”**绝不冲突**。真正需要改造的，是把静态管线本身从**全量阶段批处理（Whole-Program Phased Batch）**改造为**按需、增量、流式查询管线（Demand-Driven Streaming Query Pipeline）**。

---

## 1. 架构目标、核心不变量与非目标

### 1.1 目标

1. **恢复 AV 真解释器的执行形态**：冷启动仅处理入口模块与首屏渲染实际触达的代码路径；未触达的模块、`on` handler 与冷分支零解析、零降阶、零字节码生成。已编译验证的 `FunctionCode`/ABC 写入 `ManagedStore` 持久缓存，复用于后续启动、增量编辑与未来 **AJ**（JIT）消费。
2. **统一前端与单引擎驱动**：用同一套按需/增量/流式静态管线同时承接：
   - **AV（懒驱动 / Lazy Driver）**：运行时按执行流触发按需编译与缓存；
   - **AJ（热点驱动 / Hot Tiering）**：直接消费已缓存且受检的 `MirUnit` / `FunctionCode` 做快编或优化编译；
   - **AC / `-r rs` / `auto check` / 发布构建（全量收敛驱动 / Eager Driver）**：枚举全部根声明，通过同一查询引擎并行/全量收敛，消除两套并行语义前端。

### 1.2 四大核心不变量

| 编号 | 不变量名称 | 约束内容 |
|---|---|---|
| **I-1** | **汇合等价性（Confluence & Equivalence）** | 对同一不可变源码快照，按需/流式管线收敛完成全部根声明后的 CST/AST/语义事实/Checked HIR/Typed MIR 与诊断集合，必须与全量静态管线语义等价，且**绝不依赖于运行时的调用顺序或事件触发顺序**。 |
| **I-2** | **单一语义权威（Single Semantic Authority）** | 所有执行单元仍必须经过真实的 `resolve` / `typecheck` / HIR `verify` / `mir_verify` 准入；延续 [Design 40](40-compiler-artifacts-and-cache-lifecycle.md) 与 [Design 43](43-ac-av-typed-mir-and-abc.md) 原则，从磁盘恢复不跳过重验，绝不引入“无类型动态回退”或“trusted cache”标志。 |
| **I-3** | **严格按需最小工作集（Demand-Bounded Work）** | AV 冷启动仅解析入口相关模块骨架并编译入口执行闭包（如 `main` 或 `App.init` + 首屏 `view`）；未触达的函数体与 handler 在触发前体阶段计数必须为 `0`。 |
| **I-4** | **逻辑身份与内容分离（Logical + Content Identity）** | 每个编译单元分离稳定逻辑身份（`ModuleId`/`UnitId`/`TypeId`）与双轴版本键（`signature_version` vs `content_version`），兼容 `A00–A12` 分层生命周期与未来 `block` 级扩展（[Design 43 §8.1](43-ac-av-typed-mir-and-abc.md#81-函数级首版与block级扩展方向2026-10-20)）。 |

### 1.3 非目标

- **不**退回无静态类型检查的动态 AST 解释器；
- **不**重写 Cranelift 原生代码生成器或 A2R 目标语法发射器（只统一其上游语义与查询驱动）；
- **不**在近期阶段强行引入活帧迁移（Live-Frame Migration）、任意位置 OSR 或自动语义分块（保留接口预留）；
- **不**破坏已冻结的外部 C/Rust FFI ABI 或 `auto-edit` 既有端到端交互契约。

---

## 2. 两层增量全局 Context 模型（Tier A 声明骨架 + Tier B 流式函数体管线）

设计按需流式管线的最大难点在于：**某些语义推导依赖全局符号、类型布局或扩展方法可见性**。若简单做成“只包含当下已经执行/扫描过的代码”，形成严格执行顺序依赖的“增量全局 Context”，会在 4 类真实场景中破坏 **I-1（汇合等价性）**：

1. **前向引用与互递归**：文件前方 `fn a()` 调用定义在后方的 `fn b()`，或 `type A` 引用后方的 `type B`。纯按执行到达顺序构建 Context 时，`a` 无法确定 `b` 的签名或参数模式（目前 [resolve.rs](../../experimental/ace/crates/core/src/source/resolve.rs) 通过先预注册顶层声明签名、再解析函数体保证合法）。
2. **`ext` / `spec` 方法解析漂移**：若某模块后部为已有类型补充 `ext Str { fn helper() ... }`，先执行路径 A（未扫到该 `ext`）与先执行路径 B（已扫到该 `ext`）可能把同名方法绑定到不同目标或错误报错，导致行为随用户点击顺序漂移。
3. **跨体隐式集合反推**：`store` 中声明 `var items = []` 时，若依赖“扫描到哪个 `on {}` handler 的 `.push(x)` 才决定元素类型”，先点 handler 1 与先点 handler 2 会推导出不一致的槽位类型或中途失败。
4. **重复定义 / 冲突诊断的顺序污染**：同名冲突符号如果在第一个执行路径上暂未扫到第二个定义，会先以合法结果缓存脏 `FunctionCode`，直到很久以后触达冲突定义才发现早期假设失效。

为此，本设计将“增量的全局 Meta Context”明确拆分为**两层均按需加载、但粒度严格解耦的模型**：

```mermaid
flowchart TD
    SRC["源码快照 (A00 Source Snapshot)"] -->|"按模块首次触达 (use / 入口)"| TA["Tier A: 浅层声明骨架扫描 (Shallow ItemTree / 跳过所有函数与handler体)"]
    TA --> CTX["按需增量全局 Meta Context (ModuleItemTree + ExportMap + WidgetSchema + NegativeDep)"]

    AV["AV 懒驱动 (T0): Init + 首屏 View + 运行期 CompileLazy 桩"] -->|"按调用点/事件按需请求单元"| TB
    AC["AC / A2R / auto check 全量驱动: 枚举全部根声明"] -->|"全量/并行请求全部单元"| TB

    CTX -->|"只读声明与签名, 记录读集"| TB["Tier B: 单单元流式静态管线 (parse body -> resolve -> typecheck -> HIR verify -> MIR lower -> mir_verify -> FunctionCode/ABC)"]
    TB <-->|"按 signature + content key 读写/失效"| MS["ManagedStore (A06/A07/A08/A09)"]
    TB -->|"热装配 / 追加 GlobalId 与 LazySlot"| SNAP["ProgramSnapshot (T0 AV)"]
    MS -->|"复用 Checked MIR / FunctionCode"| AJ["AJ 分层编译 (T1/T2) & A2X / Native"]
```

### 2.1 Tier A：按模块按需声明骨架（Shallow ItemTree）

- **触发时机**：仅当模块通过入口或 `use` 边首次被触达时按需加载（未 `use` 到的标准库与工程模块完全不扫描，类似 V8 `PreParser` 的声明预扫描）。
- **扫描范围（零函数体）**：只做线性词法 + 顶层结构扫描，提取该模块内的顶层声明头与签名，遇到函数体 `{ ... }`、handler `on { ... }`、`view { ... }` 块时**仅按括号配对记录源码切片边界（`LocalSpan` + 内容哈希），完全跳过内部 token 解析与语义检查**。
- **抽取内容**：
  - `ModuleItemTree`：模块内 `fn` 签名（名称、参数模式、返回类型、泛型参数、可见性）、`type`/`enum`/`store` 字段声明与名义身份、`ext`/`spec` 实现头与方法签名、`const`/`var` 声明头与显式类型标注；
  - `WidgetSchema`：AGE 组件的 `model` 字段签名、`msg` 变体签名、输入属性/store 绑定、`handler(Msg)` 与 `view` 槽位存根（不展开函数体）；
  - `ExportMap` 与 `NegativeDep`：当前模块导出表及“某名称在该模块/作用域确定不存在”的负向依赖集合，用于保证跨模块重导出与冲突/重定义检查在模块首次加载时即确定且**与执行顺序完全无关**。
- **性能代价**：对 `auto-edit` 全部 6,400 行仅扫顶层头，耗时在数毫秒量级；且单文件单模块缓存后，局部函数体编辑只要未改动顶层签名，`signature_version` 不变，Tier A 骨架零重算。

### 2.2 Tier B：按单元流式全套静态管线

- **查询单元**：单个普通函数、单个 `on Msg` handler 脱糖单元、单个 `view`/分支渲染单元、单个全局初始化单元、或单个泛型单态化实例 `InstanceKey(fn_id, concrete_type_args)`。
- **执行流程**：对**单个目标单元**完整执行完整静态链：
  `parse_unit_body`（按切片局部 parse）→ `resolve_unit`（只读 Tier A 索引，按需请求外部函数签名或触发泛型实例 query）→ `typecheck_unit` → `hir_emit_unit` → `verify_function`（所有权/借用/资源清理）→ `lower_function_unit` → `verify_unit_mir` → `FunctionCode` / `ABC`。
- **依赖记录**：单元查询严格复用 [source-query](../../experimental/ace/crates/source-query/src/lib.rs) 的读写集（read-set）契约：只读到的 callee `signature_version`、读到的 `type` 布局版本、`NegativeDep` 版本与能力配置进入该单元依赖清单。被调用函数体修改只要未改变其 `signature_version`，调用方 `FunctionCode` 零失效。

---

## 3. 统一驱动模型：AV 懒驱动 vs AC / A2R 全量收敛驱动

在同一套两层查询引擎之上，AV 与 AC / A2R 不再是两条实现路径，而是**同一个 Query Engine 的两种外部驱动策略**：

| 维度 | AV 懒驱动（Lazy Driver，`-r av`） | AC / A2R 全量驱动（Eager Driver，`auto check` / `-r rs` / 发布构建） |
| :--- | :--- | :--- |
| **启动根集合** | 仅 `entry`（`main` 或根 Widget `App.init` + 首屏 `view`） | 工作区及依赖闭包内所有模块的公开/内部根声明与组件全成员 |
| **Tier A 加载范围** | 沿静态/动态触达的 `use` 边按需加载模块骨架 | 遍历完整包图加载全部模块骨架 |
| **Tier B 执行时机** | 启动仅编译首帧闭包；其余函数/handler 在首次调用或点击派发命中 `CompileLazy` 时按需执行 | 主循环或工作线程池按拓扑/并行批处理 demand 全部 Tier B 单元直至收敛 |
| **错误发现时机** | 未执行分支/未点开的 handler 里的体错误延后至首次触达时报错；一旦触达即报完整 AC 诊断 | 启动/构建期一次性暴露全部模块、全部 handler 的所有静态诊断 |
| **缓存双向共享** | AV 运行过程中按需编译落盘的 A06/A08/A09 单元，**直接被后续构建或 AJ 命中复用** | 构建期预热缓存后的 `FunctionCode`/ABC，**直接被后续 `-r av` 启动毫秒级加载命中** |
| **收敛结果等价性** | 沿用 **I-1**：若交互覆盖全部分支，最终缓存态与状态产出与 Eager Driver 全同 | 100% 覆盖传统全量前端语义与检查矩阵 |

### 3.1 模块级 `const`/`var` 与包初始化顺序（按需闭包拓扑）

当前 [binding.rs](../../experimental/ace/crates/core/src/source/packages/binding.rs) 必须在启动前构造整包 `BoundPackages.init_order`。在按需流式模型下：
- 模块 `M` 的全局变量初始化仅依赖于 `M` 自身的 Tier A `use` 闭包与初始化表达式实际引用的全局依赖；
- 首次执行引用到模块 `M`（或其函数/handler）时，按 `use` 子图局部求拓扑序初始化 `M` 及尚未初始化的依赖模块（diamond 依赖去重、循环初始化按所在模块闭包给出确定性诊断），**不因工程内某无关模块存在全局声明而被迫提前编译或初始化它**。

### 3.2 泛型单态化查询化（替代全程序重跑发现）

当前 [resolve_instances.rs](../../experimental/ace/crates/core/src/source/resolve_instances.rs) 通过反复重跑整程序 `resolve_detailed_in_mode` 来收集 `AutoInstanceDemands`。按需流式化后：
- 泛型函数/泛型枚举定义保留在 Tier A 模板索引中；
- 仅当 Tier B 解析某个具体函数体遇到泛型调用 `callee<T>(...)` 时，发起嵌套查询 `query_instance(callee_id, resolved_type_args)`：先拿实例签名继续完成调用者检查，并按需（懒驱动下在执行到该调用点时，急切驱动下立即）生成并缓存对应单态化 `FunctionCode`，彻底消除 O(N * 轮次) 的整程序重复解析。

---

## 4. 关键子系统改造契约（对应现有代码 6 大缺口）

对照 `experimental/ace` 与 `auto-ui` 当前代码，落地本架构需打通以下 6 个具体技术接缝：

### 4.1 产物缓存与 `WidgetProgram` 持久化（衔接 `ManagedStore`）

- **现状问题**：[live_session.rs](../../experimental/ace/crates/av/src/age_package/live_session.rs) 的 `WidgetProgram::prepare` 每次启动对全包函数执行 `verify_mir(&mir)` 后逐单元做 `split_units(&mir)` → `encode(&unit)` → `admit_bytes` → `FunctionCode::admit_unit`，既重复做编解码又未接入磁盘持久化。
- **改造契约**：
  1. **热编译路径去冗余编码**：内存刚生成的受检单函数 MIR（已通过 `verify_mir` 准入）可直接构造运行时执行表示并异步/后台落盘 `ABC`，不再强制启动关键路径上“刚编码又立刻全量解码”。
  2. **接入 `ManagedStore`（[cache.rs](../../experimental/ace/crates/av/src/cache.rs)）**：复用 `MIR_LAYER`（A08）与 `ABC_LAYER`（A09）的 `QueryKey`、`EnvelopeIdentity` 与 `UnitSidecar` 规范，把单函数/单 handler 的 `ABC` 单元写入全局 `ManagedStore`；重启加载时对命中的持久化单元严格执行**解码 + `verify_abc` 重验（守住 I-2）**后再装入 `ProgramSnapshot`。

### 4.2 运行时 `CompileLazy` 桩与动态可扩展 `ProgramSnapshot`

- **现状问题**：[program_snapshot.rs](../../experimental/ace/crates/av-core/src/program_snapshot.rs) 目前要求启动前通过 `link_with_host_inputs` 把全部可达函数与全部 `producer.globals` 一次性链接冻结；[av.rs](../../experimental/ace/crates/av-core/src/av.rs) 中遇到未绑定的 `CalleeRef::Import` 直接报错，无触发编译的回调机制。
- **改造契约**：
  1. **引入 `LazySlot` 与 `LazyCompileHook`**：在 `ProgramSnapshot` 链接表中允许导入槽位指向“已解析签名、尚未编译函数体”的 `LazySlot(LogicalUnitKey)`；AV 解释器分派 `CalleeRef::Import(ix)` 命中 `LazySlot` 时挂起当前调用入口并调用宿主注入的 `LazyCompileHook`（类似 V8 `CompileLazy`）。
  2. **原子槽位回填与代际隔离**：`LazyCompileHook` 先查 `ManagedStore` 命中重验，未命中则驱动 Tier B 编译该单元并落盘，随后按不可变/写时复制快照规则回填调用绑定槽并续跑目标函数，**不销毁当前活跃 VM 状态（如已初始化的 `store` 细胞与在途调用帧）**。
  3. **追加式逻辑全局表**：用逻辑 `GlobalId` 动态追加绑定取代启动前必须冻结全包 `MirModule.globals` 长度的校验（`host_inputs` 与已知 `store` 字段按已触达模块增量扩展）。

### 4.3 `AGE / AutoUI` 声明与体分离（组件 Schema vs 按 Handler/View 懒脱糖）

- **现状问题**：[age_package.rs](../../experimental/ace/crates/core/src/source/age_package.rs) 与 [widget_runtime.rs](../../experimental/ace/crates/core/src/source/age_package/widget_runtime.rs) 在 `add_widget_runtime_state` 阶段就把全部可达组件的所有 `on Msg` handler、全部 `timer`/`watch`、`outbound`/`focus`/`navigation` 包装函数与整棵 `view` 全部脱糖为 `__age_p_hidden_*` 函数并注入统一 AST。
- **改造契约**：
  1. **Schema 阶段（Tier A）**：仅从 `ComponentNode` 提取组件 `model` 字段布局、`msg` 消息列表与载荷签名、`imported_stores` 引用、以及每个 `on Msg` / `timer` / `watch` 的**逻辑桩入口名与签名**，记录其原始 AST/CST 源码位置，不生成也不校验函数体。
  2. **按需脱糖阶段（Tier B）**：
     - 首帧启动仅脱糖并编译 `App.init`、首屏 `view` 与当前可见（未折叠/当前路由）子组件渲染函数；
     - 每个 `on Msg` handler（以及特定条件才挂载的子窗口/模态框 view）直到该事件第一次派发或子组件首次挂载时，才经 `CompileLazy` 按单单元脱糖 → Tier B 编译校验 → 落盘并执行。

### 4.4 `BoundPackages` 去扁平化与模块级按需绑定

- **现状问题**：[binding.rs](../../experimental/ace/crates/core/src/source/packages/binding.rs) 的 `BoundPackages` 通过全局字符串偏移平移（`PackageSegment.start`）把所有模块拼接为扁平 `Program` 再做统一绑定与诊断定位。
- **改造契约**：
  - 将 `BoundPackages` 演进为按模块隔离的索引图：源码坐标统一采用 `(ModuleId, LocalSpan)`，**取消物理扁平拼接与坐标平移**；
  - 命名修饰与符号解析直接在 `(ModuleId, LocalSymbol)` 上进行，按模块 `use` 边懒加载 Tier A 导出表，诊断直接用 `LocalSpan` 定位原文件。

### 4.5 `ace-source-query` 扩面与类型/验证单元化

- **现状问题**：[source-query/src/lib.rs](../../experimental/ace/crates/source-query/src/lib.rs) 与 [modules/packages.rs](../../experimental/ace/crates/source-query/src/modules/packages.rs) 目前因 `PortableTy` 仅涵盖 `i32`/`bool` 而对所有 Text/Record/Collection/AGE 工程退化为全量 `resolve`；且 [resolve.rs](../../experimental/ace/crates/core/src/source/resolve.rs) 使用单模块稠密 `Rec(usize)`/`List(usize)`/`Variant(usize)` 数组索引，[verify.rs](../../experimental/ace/crates/core/src/verify.rs) 产出的 `CheckedModule` 也是整模块聚合产物。
- **改造契约**：
  1. **全局可寻址逻辑 `TypeId` Interner**：将 `VT` 与 `MirType` 中的名义/复合类型改为基于“所属模块 + 逻辑声明身份 + 结构规范形”的追加式逻辑 ID，使不同时刻按需编译的函数单元天然共享同一 `TypeId` 口径。
  2. **`PortableTy` 与事实页全扩面**：扩展 `source-query` 事实页覆盖 `str`/`Str`/`Rec`/`List`/`Variant`/`Tuple`/`Object`/`Function`/`Task`/`Future`/`Dyn` 与 AGE 宿主类型。
  3. **全局使用单函数校验与降阶接口**：统一由 `verify_function` → `lower_function_unit` → `verify_unit_mir` 产出携带函数自身 `TextResourcePlan` / `CollectionsPlan` / `ForeignResourcePlan` 切片的自包含单元，不再要求先聚合整模块 `CheckedModule`。

### 4.6 收敛 `auto-ui` 的 `ace_source_prep.rs` 全文本预处理

- **现状问题**：`auto-ui` 侧的 [ace_source_prep.rs](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs)（12,276 行）在 ACE 前端见源码前，对整包源文本执行大规模文本扫描与改写（包括 `prepare_component_source` 内联 `style` 文本、`prepare_store_units` / `infer_fn_list_locals` 通过全量扫描各 handler 对空列表 `[]` 的 `.push(...)` 调用来重写源码插入类型标注等）。
- **改造契约**（按性质三分类收敛，彻底移除对“先读全文件体再改文本”的依赖）：
  1. **依赖 `style` / 模块引入类（如 `use stylekit.*`）**：移入 Tier A 模块导出解析，由 ACE 正常 `use` / 常量求解承担，不再做前置文本替换；
  2. **跨体隐式反推类（如 `prepare_store_units` 扫全部 handler 反推 `var xs = []`）**：对无局部上下文可推导的字段，改为语言显式类型标注要求或受限于当前 `store` 静态成员索引的有界查询，不再全包扫描文本改写；
  3. **纯语法规整类（如 `normalize_owned_text_lists`、`${...}` 视图插值等）**：吸收进 `ace-core` CST/AST 语法前端规则，确保 `ace-core` 直接吃原生 `.at` 源码且跨路径结果一致。

---

## 5. 与现有 ACE 架构文档的衔接与边界

| 关联文档 | Design 76 对接关系 |
|---|---|
| **[Design 39](39-ac-incremental-syntax-and-language-platform.md)** | 继承其局部重扫与分页 CST 模型；Tier A `ModuleItemTree` 建立在分块词法/括号骨架之上，实现零全树常驻。 |
| **[Design 40](40-compiler-artifacts-and-cache-lifecycle.md)** | 将 Design 76 产生的 Tier A 摘要归入 `A04/A06`、单函数 HIR 归入 `A07`、Typed MIR 归入 `A08`、单函数 ABC 归入 `A09`、运行热插拔代际归入 `A12`，全盘复用 `ManagedStore` 与内容寻址恢复重验规则。 |
| **[Design 42](42-semantic-metadata-inference-and-comptime.md)** | CTE 本身就是按需执行受控碎片；Design 76 使运行时 AV 与编译期 CTE 共享同一套按单元查询、增量 Meta Context 与 `FunctionCode` 缓存底座。 |
| **[Design 43](43-ac-av-typed-mir-and-abc.md)** | 落实 §6.4 函数级增量与 §8 分层执行：T0（AV）通过 `CompileLazy` 驱动 Tier B 并缓存，T1/T2（AJ）直接以热点函数的已验证 `MirUnit`/`FunctionCode` 为输入，AC/Release 通过 Eager Driver 驱动全闭包收敛。 |
| **[Design 44](44-av-data-layout-place-and-ownership.md)** | 保持 `Place`/所有权/全出口清理语义不变，通过单函数化 `verify_function` 切片级产出清理计划，不削弱所有权静态检查。 |
| **[Design 60](60-ace-rust-route.md)** | `-r rs`（ACE/A2R）作为 Eager Driver 消费者之一复用同一套扩展后的 `source-query` 与去扁平化包图，获得跨次构建函数级增量能力。 |

---

## 6. 正确性、等价性与性能验证框架（Verification & Parity Gates）

任何阶段推进不得以“速度变快但语义放松或缓存绕过校验”为代价，统一设立 5 道硬门禁：

1. **G-EQ（全量等价门）**：同一不可变快照下，Eager Driver 全量收敛产出的诊断码/位置、Typed MIR 语义及执行输出，与现有全量基准对比必须 100% 一致。
2. **G-ORD（顺序无关门）**：针对同一 UI 应用（含互递归、`ext` 方法与多事件分支），使用不同事件触发顺序（如先 A 后 B vs 先 B 后 A）跑 AV 懒驱动，验证推导出的 `TypeId`、`FunctionCode` 语义与最终 UI 状态完全一致。
3. **G-DEMAND（按需最小工作门 / 结构门）**：复用并扩展 `PLAN-828` [session.rs](../../experimental/ace/crates/av/src/session.rs) 的 11 阶段 per-function 计数器（`project|resolve|typecheck|hir_build|mir_lower|abc_emit|decode|verify_hir|verify_mir|verify_abc|load`）：
   - 证明 AV 冷启动时，未触发 handler 与未 `use` 模块的体阶段计数器严格为 `0`；
   - 证明修改单个 handler 体（签名未变）时，仅该 1 个单元重跑编译，其余单元与调用方计数严格为 `0`。
4. **G-CACHE（持久化与失效门）**：覆盖冷启动写入 → 重启热命中（`verify_abc` 重验通过）→ 改 body 精确单单元失效 → 改签名级联调用方失效 → 损坏/驱逐 cache 条目时安全降级再生且零崩溃。
5. **G-REAL（真实大型应用门）**：以 `auto-edit`（11 文件、约 6,400 行、100+ handlers）及全部既有端到端测试（如 `ape_diff_e2e.py`、`ape_editor_tab_e2e.py`、`smoke_t234_diff.py`）作为真实负载门，分阶段收敛启动与单次操作延迟（具体阶段阈值与实施路径见 [三阶段实施路线](strategy/ace-demand-driven-streaming-roadmap.md)）。
