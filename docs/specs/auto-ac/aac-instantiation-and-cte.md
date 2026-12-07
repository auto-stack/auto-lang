# AAC 实例化与编译期执行编排 (aac-instantiation-and-cte)

Spec 归 PLAN-1048 (SD-01) 交付。描述已落地的 Auto 侧实例化/身份与 CT 读取集
机制;执行尾仍为 1055 基础 MIR + 1051 AV 桥。

## 1. 实例化与实例身份

- **模板收集**:Auto 模块 `aac/semantics/instances/instances_core.at` 从
  `fn-item` 的 `type_params` 收集声明序参数(类型参数与 `<const N>` 值参数,
  声明类型缺省 u32);`type-param-tail` 中的后续参数同样入表。
- **身份字节**(与 Rust `source-query/ident::sq_hash` 一致):
  - `logical = sq_hash("ac935/instance-logical/v1", [package, module, "tpl",
    template])`,帧为 `SQ_PRODUCER "plan934/source-sq" ‖ 0 ‖ domain ‖ 0 ‖
    {u64le(len) ‖ part}*`,仅 parts 带长度前缀;
  - `key = sq_hash("ac935/instance-key/v1", [logical, "sig", sig_version,
    "body", body_version, 声明序交错 (param, suffix)/(param, "u32", value-hex),
    algo, schema])`。Auto 侧 sig/body 版本为模板签名/体文本在
    `plan934/fn-sig|fn-body` 域上的 blake3(文档化 Auto canonical;logical 与
    Rust 字节一致,key 保证确定性与实参区分)。
- **具体名**:`模板名 + "_" + ty_suffix(i32/bool/text) / "_u32_<值>"`,
 与 Rust 装配拼写一致(`id_i32`/`rep_u32_2`)。
- **调用求解**:`instances_solve.at` 按声明序消费显式实参(`name<...>(args)`)
  或位置实参的字面形状/形参注解;缺参或越权拒为 `instance.arity`;
  同名跨模块以调用者模块优先,歧义拒为 `instance.unsupported`。
- **展开**:`instances_expand.at` 生成编辑表(模板删除、callee 改名、显式
  实参区删除)与按模块追加的具体函数文本;driver 按模块重写并重新解析,
  具体声明与调用走同一 binding/typecheck(生成文本无独立权威)。
- **有界 profile**:类型/值参数与跨模块实例;约束、记录/枚举/方法实例、
  嵌套容器与递归预算为具名后继(1050/1053)。

## 2. 静态 meta 投影

- `aac/semantics/meta/meta.at` 提供纯进程内投影(签名/记录形状/required
  标注),不绑定、不执行 AV;静态 meta 不计作编译期执行。
- `#[required(...)]` 以 `key = value` 属性值拼写解析到声明 owner。

## 3. 编译期执行编排

- CT 目标经 1055 客户端车道执行:`ct-mir` 生产 ABC(受检闭包 → 基础
  Typed MIR)→ bridge → AR01 typed envelope;成功(值)才发布,失败/资源
  超限/坏帧不发布。
- 读取集(`aac/semantics/cte/cte.at`)在 Auto 内投影(闭包引用的模块常量名),
  纯静态;常量变化使闭包体版本变化,新查询重算,旧冻结值不复用。
- 高阶 CT 生成(资源/库/领域节点、`#` 表达式族)为具名后继(1050/1053)。

## 4. 泛型记录、跨模块实例与 CT 展开（SD-02，PLAN-1142）

- **泛型 record 类型**：`type Box<T> { value T }` 的在用点已具体的使用位被改写
  为物化记录名（`Box_i32`），模板声明删除，具体声明经与函数实例相同的驱动追加表
  写回；嵌套应用（`Box<Box<int>>` → `Box_Box_i32`）与「函数实例需求记录实例」
  协同物化（`fn wrap<T>(v T) Box<T>`）。别名指向泛型 record 实例（`type A =
  Box<int>`）暂以 `instance.unsupported` 具名拒绝（变通，见 KNOWN-DEBT）。
- **实参推断与展开**：类型实参支持 `Str` 与 `List<T>` 类型码；`typed-ctor`、
  `.clone()`、`List<T>.new`、嵌套模板调用的实参可推断；多轮展开至多 3 轮
  （`wrap<U>` 转发 `identity<U>`）；跨模块实例把实例文本回写模板所在模块并带
  `pub`、调用点加模块前缀；类型实参按形参注解位置匹配；未调用且无注解形参的
  函数报 `source.inference`；同一类型形参的多源约束不一致报 `type-mismatch`。
- **诊断**：`source.instances-argument-kind`、`type-arity-mismatch`、
  `source.literal-range`；对非模板成员的显式应用报 `source.instances-unsupported`。
- **具名后继（r8 移交）**：泛型 enum、类型上的模板方法、约束反控。
- **编译期边界与展开**（`ct_bounds.at` / `ct_expand.at`）：能力集作为输入管线
  传入 worker（`AAC1147_CAPS`，未声明保持遗留行为）；声明了能力却缺
  `ac.source.cte.scalar/v1` 而使用 `#` 构造报 `source.cte.capability`，缺
  `cte.meta.fields/v1` 而查元信息报 `source.cte.meta-capability`；静态拒绝层
  覆盖未知宏名、未登记的 `sys.<fact>`、超 1024 次的 `#for`、非标量值域、CT 闭包
  内调用控制台。展开仅在授予 cte 能力时运行一轮并重解析：`#{ expr }` 折叠为标量
  （字面量、算术/比较/布尔、单 return 函数调用，深度 64、帧预算 512 →
  `cte.resource/Frames`）、`#if` 选支、`#for` 展开（≤1024 次且不读循环变量）、
  `#name(args)` 宏糖、`#is` 臂选择、`ct_field_count` / `ct_has_field` 元查询、
  跨模块常量（`use auto.math.BASE`）与类型元查询、`#debug/#info/#warn/#error`
  日志宏（经 `eprint` 内建写 stderr）、`#in sys` 块的目标投影、宿主目标属性
  裁剪。`16_comptime`（1091）21/21 通过。

## 5. PLAN-1252 更新（泛型模板、枚举、方法与约束，2026-12-07）

- **泛型 record 别名、泛型与多载荷 enum、模板方法**：通过
  `aac/semantics/instances/{instances_core,instances_expand,instances_methods,instances_solve,instances_types}.at`
  与 `desugar_source.at` 落地泛型 record 别名（`type Pair<T, U>` 等）、泛型及多载荷
  `enum` 实例化、类型上的模板方法及 `mut` 接收者写回；在用点展开与单态化复用既有
  `instances_expand.at` 驱动写回与重新解析链路。
- **跨模块身份与遮蔽保持**：跨模块模板实例身份与本地作用域遮蔽在展开与重写后保持
  确定性，不发生跨模块名冲突或错误消解。
- **约束与负控诊断**：补齐模板元数/约束错配及列表元素类型错配诊断
  （`mismatch_list_element` 等），CL 语料库 `pending-work/templates` 降为 `0`。

