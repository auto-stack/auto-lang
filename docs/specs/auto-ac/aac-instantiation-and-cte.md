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

## 6. PLAN-1533 更新（泛型实例的记录形参逐槽所有权保持，SD-01，2026-12-31）

- **声明模式逐槽保持**：`aac/semantics/instances/instances_expand.at::concrete_fn_text` 在具体化模板函数时不再按类型域对记录或枚举形参一律合成 `move`，而是严格保留源模板各形参原有的显式模式（零次或一次 `move`/`mut`），避免重解析出现重复修饰或改变主调槽生命期。
- **只读视图与真实消费边界**：未声明 `move` 的普通记录形参在重解析、绑定与 MIR/ABC 中保持只读 `RecordView`，同一主调槽连续传入只读泛型实例或交替实例（如 1364）不消耗原槽；需要按值返回、写入字段、装入容器/变体载荷或作为拥有接收者时，普通可复制记录在受检 HIR 按绑定物化副本，资源记录仅允许经显式移动或合法所有权转移进入拥有位置，裸实参对拥有/资源位的非法复用在执行前拒绝（`verify/mir.ownership-required`、`verify/mir.use-after-move`）。
- **展开后资源与写回一致**：实例展开完成后，语义驱动在重解析结果上强制执行受检资源与多参写回阶段（见 `aac-complete-semantics.md` PLAN-1535 增量），确保真实实例调用、无关模板共存与展开后源码的借用冲突检查、`mut` 形参写回及原绑定定位一致，且不改动既有实例键、工作表格式或默认 RACE 路径。

## 7. PLAN-1534 更新（泛型名义约束的逐槽判定与原调用/实参定位，SD-01，2026-12-31）

- **逐出现点来源保留与多轮逆映射**：`aac/semantics/instances/{instances_core,instances_solve,instances_types,instances_expand}.at` 按出现点保留每处函数调用与类型模板应用的模块、原始调用/应用范围、贡献实参范围、声明槽位与约束依据；记录/枚举模板去重后由 `check_type_instance_bounds` 遍历全部 `(site, c)` 出现点并按各自 `use_mod` 与逐槽 `arg_mods` 检查名义约束（含跨模块同名类型隔离），`rewrite_range_bytes_with_origins` 与 `run_instance_pass_with_sites` 保留多轮展开切片与追加实例跳点，供 `semantic_driver.at::remap_span_coords` / `remap_row_location` 还原原始 UTF-8 半开字节区间。
- **共享名义约束求解与状态区分**：函数与类型两条模板路径共用名义声明与继承求解，按本模块及显式导入作用域解析声明，严格区分成立、明确冲突（`resolve/source.instances-bound`）、未知（`type.unresolved`）、继承环未决与燃料耗尽（`resource.semantic`），缺证、环或耗尽均不发布成功工作表或产物。
- **四入口一致拒绝与首诊格式**：`semantic_driver.at` 对支持的模板在 `verify`（`check`/`emit-rust`）与 `mir`（`run`/`build`）统一阶段次序（先展开与约束校验，再做展开后资源检查），首诊输出 `ERROR source.instances-bound <mod> <lo>..<hi> resolve type argument \`<concrete>\` does not satisfy \`<bound>\` (slot <slot>, arg <arg_mod> <arg_lo>..<arg_hi>)`，保持既有 `m8-aace-cli` 包络字段、`AAC1047_NO_DESUGAR=1`、显式 `AAC1048_INSTANCES=1` 工作表、未决 CT/foreign `aac.pending-work/1` 交接与 RACE 默认轨道不变；拒绝时零新产物、零后端子进程启动且不覆盖既有成功输出。

## 8. PLAN-1538 更新（受检实例与原始调用来源关联，SD-01，2027-01-01）

- **逻辑实例与调用点分离身份**：`aac/semantics/instances/instances_expand.at` 新增 `run_instance_pass_with_provenance`（完整保留 PLAN-1534 的 `run_instance_pass_with_sites`），沿 `expand_instances → project_tail → observe` 向 `aac/semantics/instances/checked_facts.at` 传递模板、实例与逐出现点来源。逻辑实例由 `(package, module, decl, ordered typed args)` 唯一确定，并独立记录 `signature_version`、`body_version`、`dep_versions` 与目标；每次调用出现点独立记录源版本、模块、原文 UTF-8 半开字节跨度、贡献实参范围、声明槽位、约束依据与所选受检 HIR 定义（支持跨模块同名声明、中文/多字节 UTF-8 位移与多层嵌套泛型转发），禁止凭生成名、行号或展开后偏移猜测关联。
- **编辑版本精确区分**：1364 六版编辑对照验证 `base`（2 逻辑实例、3 调用点，首尾同键、第二处实参反序）、`shift`（仅重定位跨度，签名与体版本不变）、`body`（体版本变化、签名版本保持）、`signature`（签名版本变化）、`missing`（仅第二处冲突，首尾仅留诊断局部事实，整体不发布成功页）与 `restore`（与独立冷建逐字节一致）。

## 9. PLAN-1539 更新（受检签名查询、受检求值准入与零参入口合成，SD-01，2027-01-01）

- **只读受检签名读者（`aac/semantics/meta/meta.at::query_checked_signature`）**：经 `semantic_driver.at`（`AAC1047_HIR=checked-meta`）直接消费 PLAN-1538 受检事实页，按模块、精确调用点 UTF-8 跨度、已决声明、有序代换、可见性与签名版本（`SIG_KEY`）回答只读签名；严格保证 `GRANTS_EXECUTION_PERMIT false`、`CT_EXECUTED false` 且绝不请求执行许可。函数体/值依赖/效果未决或缺失时仍可回答独立已决签名；隐藏调用、错模块、缺签名、未满足约束或伪造调用跨度一律具名拒绝。
- **受检求值准入与 fail-closed 零参入口合成（`aac/semantics/cte/cte.at`、`aac/semantics/instances/checked_facts.at`）**：`admit_checked_cte_eval` 在 `AAC1047_HIR=checked-cte-admit` / `checked-cte-emit` 阶段消费 1538 事实页（含 NB-03 `consumer.trailing-bytes` 尾字节拒控），对齐 `ct-mir` 与 `mir` 模板展开，核验 `CLASS published`、唯一 owner、已决约束槽、`pure` 效果闭包、全部 `POS-DEP` 与零 `NEG-DEP`、借用/挂起事实、目标、预期类型与严整型预算（`cte_parse_strict_uint`）；`extract_site_wrapper_and_args_hash` 配合 `cte_check_no_arg_mutation` 对前置赋值/字段写/可变方法调用/控制流/遮蔽一律 fail-closed 拒绝（`cte.arg-mutation-unsupported`，零 AAV 派发，绝不静默丢弃语句），并由 `checked_facts.at::analyze_cte_arg_ranges` 对实参构造链运行 1538 传递效果与依赖分析，将实参闭包依赖折入 `DEP_HASH` 与 `VALUE_KEY`（非纯实参构造准入即拒零派发，纯辅助函数体变更触发准确缓存失效），禁止脚本代算或手造返回常量。

## 10. PLAN-1569 更新（跨模块类型组合、非根 CTE 无冲突桥接与 AAV 调度记录验证，SD-01，2027-01-01）

- **模块作用域别名与跨模块类型隔离（`aac/semantics/instances/{instances_core,instances_solve,instances_types,instances_methods,instances_expand}.at`）**：`find_type_decl_in_scope` 按“本模块声明 → 显式 `use <mod>.<Type> [as <Alias>]` 导入目标模块 → 唯一非模板回退”解析类型模板与名义类型，防止未导入模块的同名类型劫持模板求解或串用约束；跨模块同名记录（如一边持有 `Box<Str>`、另一边标量）各自独立展开并保留原调用 UTF-8 跨度、贡献实参范围与声明槽位，单边撤权仅拒绝违规侧，合法侧不受波及；`instances_types.at` 同步清理未使用的模板残留声明。
- **非根模块 CTE 无冲突桥接（`aac/semantics/cte/cte.at`、`tests/aac-syntax/semantic_driver.at`）**：`cte.at` 对 `generic-call` 纳入受检求值匹配；非根模块（`qmod_id > 0`）生成 module-0 桥接入口时经 `cte_pick_unique_bridge_alias` 避开根模块中全部既有函数/常量/注释标识，统一发射 `use <qmod>.__aac_ct_eval as <unique_alias>` 并直调别名，杜绝同名本地函数劫持或误派发（不改 `core_hir.at` 524,288 B 上限与 `desugar_source.at` 429,632 B 上限）。
- **AAV 调度器记录/控制台准入与全量验证加固（`aav/core/abc_decode.at`、`aav/core/exec.at`）**：调度验证器支持 1370 `440` 等含 `Record`/`RecordView` 与 `print`/文本显示的异步组合，并在 `ct_mode == 0` 运行期执行 `exec_platform_io_call` / `exec_console_host_call`（`ct_mode == 1` 编译期仍严格 `cte.foreign-forbidden`、`EXTERNAL_CALLS=0`）。同时强制 5 项内存/类型安全不变量：（1）拒绝 `View(StrView)`；（2）严校 `op_platform_call` 目标/按流类实参与活借用保护、`op_host_call` 实参白名单 `{i32, bool, Str, StrView, char}` 与 `op_text_display` 源操作数白名单；（3）全链追踪 `Record` 根与 `RecordView` 视图借用生命周期（含多跳 `FieldGet` 与返回逃逸拒控）；（4）通过有界 `record_types_match` 与双 31-bit `(owner_module, record_name, field_names...)` 名义哈希在 `op_view`/`op_copy`/`op_move`/`op_clone`/`task_call`/`op_field_get`/`term_return` 强制精确记录/视图匹配；（5）通过 `record_leaf_allowed` 与三色 DFS `record_fields_valid` 在 `task_function` 与 `op_aggregate` 禁止任何借用/令牌/函数/闭包字段及循环记录图，保持与 Rust `ace_av_core::verify_abc_bytes` 在 `STEPS=0` 双轨一致。

