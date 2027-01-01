# auto-ac: AAC 语义权威与受检 HIR

> **Status**: experimental（PLAN-1047 的 Windows x64 基础语义阶段）

## 运行边界

`experimental/ace/aac/semantics/` 消费 [AAC 源码前端](aac-source-frontend.md)
的严格 AST、源码范围和有序模块目录。`experimental/ace/aac/hir/` 负责本阶段
HIR 生成和复验。阶段载体由 Gen0 显式预建。载体处理用户源码时，名字绑定、类型求解、
声明规范化和 HIR 校验在 Auto 内执行。Rust 前端提供独立参考和下游安全复验。

## 绑定和类型事实

词法作用域、包和模块决定声明归属。公开别名和重导出保留真正定义身份。
调用依源码顺序求值，实参到形式槽位的映射另有独立表。全局初始化依已绑定
的读取与调用计算，循环有独立拒绝。原型归同模块唯一实际函数，原型注解填充
正文缺失的类型，受检 HIR 只发射该定义。

类型表显式区分基础数值宽度、Bool、文本、名义类型、函数、tuple、List、
Option、Result、Future 和 Iter。宽值检查、显式转换、构造载荷、解构字段及
绑定归属保留原范围。浮点字面量事实记录按目标宽度产生的位串。语义工作表
只在求解过程中使用。求解失败、无效源码、供应未决、资源拒绝与 OS 失败分别报告。

`aac.semantic-facts/1` 把已产出的绑定、类型、全局、声明标注和具名待办发布为
值快照。`SOURCE` 记录拼接源码的字节数和 BLAKE3，`MODULE` 记录逻辑名、
sourceId 及该范围。`DECL`、`USE`、`PROTOTYPE`、`ARG`、
`TYPE` 和 `TY` 的行号、映射及范围从同一份有序输入解释。原文变化触发
重新产出。声明标注保留 owner、名称和实参来源，实际消费者沿该身份读取。

## 外部供应和 HIR 权限

`FOREIGN-AUTHORITY` 只在已准入的 967 规范化页实际进入类型检查后出现。
Auto 对照签名、参数与返回类型、句柄来源、命名回调及已支持的 C 只读记录布局。
缺供应以及待编译期、实例或高级效果的工作有具名记录，整个候选暂停 Checked 发布。

已交 Checked HIR 阶段包含标量函数、局部读写、终结条件及早返回的后续块、
全局初值与访问、受检文本和借位以及可复制记录的构造与字段读取。
符号引用、owner、表达式图、调用映射、类型、初始化与借位由 verifier 从内容重验。
跨进程 Atom 或调用方的标志只传递候选，读回时再次经过同一验证，
涉及全局访问时同时比对原源码布局、初始化与访问签名。错误或未决保留已发布产物。

共享阶段规则见 [HIR 阶段合同](../auto-hir/stage-contract.md)。
PLAN-1055 的基础受检闭包保留结构化循环、`break`/`continue` 移向、惰性布尔及精确宽标量。
原始位宽、类型、循环归属及可达初始化经 Auto 复验。基础闭包交
[AAC Typed MIR 和 CT 调用](aac-base-mir-and-ct.md)。1048、1049 消费实例、CT 和效果工作，
1050 扩用同一 MIR 入口。
1051 的机器服务和 1068 的三端验收沿各自证据覆盖完整语言分母。
当前 AC 的同源差额与交付历史见 [PLAN-1047](../../plans/archive/1047-aac-binding-types-and-checked-hir.md)。

## 领域语义与共享检查边界（AACE 研发线 · PLAN-1425）

> **Scope**: 仅在 `aace-dev` 研发线生效；不改变 M3/M3.5 候选或主线生产入口。

普通表达式在模块与组件事件上下文中沿同一条绑定、类型和借用校验链求值，领域约束与普通错误分别归属：

- **职责切分**：
  - `aac/semantics/domains/domains.at` 仅校验领域结构与声明身份（节点、消息变体、模型字段、`on` 处理器形参、重复变体/重复形参、显式形参注解拼写、`.` 字段赋值目标）以及派发前重复变体/arity/载体准入（`domain_check_dispatch` 在重复变体报 `source.age.msg-duplicate`/`-4`、arity 错报 `source.age.component-event`/`-1`、不支持载体报 `source.age.component-unsupported`/`-2` 并清零 `effects[0] = 0`，不重实现值类型表）。
  - 普通值类型、借用冲突、局部借用逃逸和泛型/spec 约束由共享 `binding.at`、`typecheck.at` 与下游 `verify_mir` 统一判定。
- **作用域与形参身份**：
  - `binding.at` 为 `age-node-item`、`age-node-c-item`、`age-pub-node-item` 与 `age-on-widget-handler` 打开独立词法作用域，将 `age-handler-param-name` 作为共享 `parameter_decl()` 绑定至所属处理器作用域（不泄露至外层）。
  - `typecheck.at` 仅在局部借用逃逸检查处通过 `enclosing_frame_or_handler()` 将 `age-on-widget-handler` 视为独立帧边界；`enclosing_function()` 对事件处理器保持返回 `-1`（处理器无返回通道，不削弱 `.?` 传播或 `return` 检查）。`age-handler-param-name` 不经 `inference_error()` 推断，其类型由下文的载荷槽注入给出；没有对应载荷槽的形参按 fail-closed 落入 `type_unknown()`。
- **载荷槽注入与受检执行（PLAN-1430）**：
  - `infer_source` 由 `seed_handler_payload_typing` 按 `msg` 变体载荷的声明顺序为每个 `age-on-widget-handler` 的 `age-handler-param-name` 槽注入共享类型 lane；形参上的显式注解与载荷不合报 `source.age.handler-parameter-type`（阶段 `typecheck`，作者注解跨度）。
  - 处理器体内的 `age-on-let*` / `age-on-var` 与普通函数的 `let` / `var` 走同一套局部声明绑定；`age-model-field` 是节点作用域内的全局单元。对不可变形参或 `let` 局部赋值按共享不可变绑定规则在处理器与普通函数以同一诊断码拒绝（`BIND|-12`），局部视图逃逸按共享借用规则拒绝（`INFER|-118`）。`age-on-member` 与 widget 处理器共享作用域与帧边界。
  - 派发时领域门管消息身份、重复、数量与载体，拒绝落在作者实参跨度（声明跨度保留在消息尾部），并清零 `effects[0]`；载荷值由共享类型规则按与调用实参相同的提升与名义见证规则逐实参判定，错值报 `source.type-mismatch` 并定位作者实参跨度。
  - 发布入口 `checked_core_atom` 在产生任何可执行结果之前运行 `checked_event_program_gate`：声明审计（重复变体、未知消息、数量、重复形参、`.` 字段目标）加每个已声明处理器的共享派发视图。任何拒绝都不编码 ABC 字节、不产出全局单元；结构化诊断 `[码, 作者跨度, 消息, 阶段]` 经 `checked_event_diag_record` 交给 1431 的诊断入口。门的拒绝不跳过共享检查，绑定、类型检查与发布入口各自独立拒绝。
  - 通过共享检查的处理器降为基础 MIR 函数，经受检 HIR 发布的 ABC 实际执行；执行读回的状态对处理器算术敏感。
- **诊断来源**：
  - 领域结构与 arity 拒绝报 `source.age.component-event`、`source.age.msg-duplicate`、`source.age.msg-unknown`、`source.age.handler-parameter-type` 或 `source.age.component-unsupported`（保留原始作者字节跨度，拒绝前零业务效果）。
  - 载荷值类型错（如向 `Add(int)` 传 `true`）报共享 `source.type-mismatch`；同步双可变借用冲突与局部视图逃逸沿共享 `verify` 阶段拒发（`mir.borrow-escape` 等）。
- **声明式领域角色表**：
  - `domain_validate_roles` / `domain_classify_by_roles` 仅按精确规则名查表（禁止 `cfg-`/`age-`/`ui-` 前缀猜测），支持 `cfg-pair`、AGE、UI 及无前缀自定义规则，缺角色/非法标识/未知角色/重复规则/大小写冲突一律 fail-closed（零部分行产出），且映射变化不影响无关普通语句。
- **已验证范围与未验边界**：
  - 载荷槽注入、处理器局部声明、事件程序门与受检执行的 Spark Linux ARM64 证据由 `tests/aac-syntax/tests/m4/checked_events.rs`（`ace-aac-frontend`）承担，驱动为预制的 Gen1 编译入口（`semantic_driver.at`，`AAC1047_HIR=events`）。
  - Spark Linux ARM64 证据由 `tests/aac-syntax/tests/m4/domain.rs`（`ace-aac-frontend`）承担，使用真实 `age-component` 与 `config-document` + `auto-config.at` overlay 解析行及模拟事件输入（无需窗口）；真实 AGE/UI/LSP 宿主、Windows 专属组与 Aunix x64 实跑仍标未验，分别交下游与 `M4-W`/`M4-A`。

### 受检事件导出与外部调用（PLAN-1450）

> **Scope**: 仅在 `aace-dev` 研发线生效；1449 的制备模式、1451 的生成器锁与 UI 侧会话/发射不在本规范增量内。

- **生产方投影**：`checked_event_export` 在真实声明预检、绑定、提升、顺序、类型推断与全局事实之后，从生产 AST 与事实表投影所选组件的节点、消息及载荷槽、处理器及形参绑定、发送点、受检实参、条件分支、字段/索引步骤、绑定目标与同名遮蔽、内联闭包和事件占位。其发送点经共享 `checked_event_dispatch` 复核消息身份、数量与载荷类型；拒绝沿用 `domain`/`typecheck` 码与作者跨度。输出不解析展示文本或探针自报字段，旧 `AAC1430_PROBES` 语义保持。
- **最小前端接线**：组件视图中由 `on*` 条目或闭包/视图调用语句发出的多实参 `.Msg(args)` 事件发送，经共享类型检查识别为事件发送而不是普通 `leading-dot` 成员表达式；处理器级 `for <name> in <iter>` 的迭代绑定进入处理器词法作用域并按可迭代表元素类型参与共享绑定/类型检查。上述接线只服务真实组件事件实参与其求值顺序，不新增语法或改变普通表达式的类型规则。
- **独立命令协议**：`tests/aac-syntax/examples/m4-checked-events.rs` 提供 `prepare` 与 `check`。请求 `M4CE/1` 带文件集（文件内 `version`/`epoch`）、包、入口、所选组件/实例、`module_generation` 以及预期的编译器、编译包与检查契约身份；生产方重算可执行件摘要与源码闭包指纹，绑定检查版本并拒绝错包、遗漏依赖、重复/越界文件及跨代请求。响应区分成功、语义拒绝、传输/生产方失败与过期结果；定位拒绝带模块与作者文件内字节范围，无位置时显式标识。`--state` 原子保留上次成功结果，失败不覆盖；截断、取消与超时回收子进程，生产方被禁用或身份被篡改时在启动前/执行前拒绝。
- **交接与边界**：`docs/guides/m4-checked-events.md` 与 `examples/m4-checked-events/samples/` 的 AGE Counter、组件 `SelectDay` 两份样本可由独立进程重放；AGE 样本的 `(7,7)`、`(12,5)` 状态由已发布 ABC 真实处理器执行。组件样本的事件检查可与 Gen1 的 HIR/ABC 发布状态分开（如直接消息的发布降层仍待 UI-291 的发射链）；UI 会话采用、组件编译运行、Windows/Aunix 与联合签收仍由相应计划验收，不由本导出代签。

## Spec 类型形参与闭合 Witness-Enum 受检 HIR 降层（AACE 研发线 · PLAN-1446）

> **Scope**: 仅在 `aace-dev` 研发线生效；零 `aac/mir/base_ir.at` / `verify_base.at` / `base_abc.at` / AV 线格式改动，零源码文本改写与重解析（保留作者原始字节跨度）。

在受检 HIR 管道中，具至少一个具体实现声明（`type X as S`）的 `spec-item` lane 以闭合单载荷 `enum_marker`（`-6`）表示，与 RACE PLAN-1088（`materialize_spec_values` / `adapt_spec_value`）语义齐平：

- **Witness 形状登记（`aac/hir/core_records.at`）**：
  - `register_spec_witness_shapes` 在 `source_record_shapes` 之后按稳定 AST 声明顺序扫描 `spec-item` lane，经 `app.specs.declaration_claims` 收集所有声明实现该 spec（含传递 super-spec）的具体 `type-item` 记录 lane 并去重。
  - witness 数量 ≥ 1 时登记单载荷 `enum_marker`（`-6`）行，arm `i` 存 `(i, witness_record_lane_i)`；零 witness 的 spec 保持未登记，在受检 HIR 处以 `hir.unsupported`（`-30`）受控拒绝；无 spec 程序完全不受影响。
- **共享类型检查齐平（`aac/semantics/typecheck.at`）**：
  - `validate` 对 `let`/`var` 初始化、赋值、`return` 与隐式尾表达式返回值统一执行与调用实参相同的 `spec_owner` / `nominal_owner` / `declaration_claims` 校验，未声明 `as Spec` 的类型一律以 `spec_witness_missing()`（`INFER|-97` / `source.type-mismatch`）、精确作者跨度和空 ABC 拒绝。
- **HIR Witness 打包与派发（`aac/hir/core_hir.at`）**：
  - `spec_witness_pack_value` 在调用实参、绑定与返回边界将具体 witness 记录打包为 `enum_pack_op() + arm_idx`（跳过 `record_view_op()`；相同 spec lane 直接透传；非 `move` 记录形参先插 `clone_op()`）。
  - `lower_call_expression` 与 `emit_spec_dispatch_defs` 按 `(spec, method)` 去重合成闭合派发函数（单 witness 直接投影，多 witness 生成 `enum_guard_op` + `enum_project_op` + `record_view_op` + 具体 `method_decl` 调用）；`reachable_definitions` 按定义槽位索引，`render_definition` 支持合成 def ID。合成 ID 占用独立不冲突段：`580 * count`、`581 * count`、`582 * count`、`600 * count` 与自 `620 * count` 起的单调 `next_id`。
- **MIR 视图到自有克隆对齐（`aac/mir/lower_base.at`）**：
  - 对非 `move` 记录形参（`parameter_slot()`，对应 `RecordView`），`clone_op()` 发射既有 `clone_instruction()`，对齐 AV `MirInstr::Clone` 的 `RecordView -> Record` 合同（无新操作码或线格式变化）。
- **已验证范围、已知缺口与边界**：
  - Spark Linux ARM64 证据由 `tests/aac-gen1/tests/spec_param_hir.rs`（显式 `AAC1047_NO_DESUGAR=1`，跳过 `pre_desugar_sources`、`expand_instances` 与 `desugar_spec_dispatch` 并经 AV 解码校验执行）与 `tests/aac-syntax/tests/m4/spec_param_hir.rs`（`core_records` 形状登记）承担；AGE `node` 事件处理器（`AAC1047_HIR=events` / `checked_events.rs`）在处理器内调用 spec 形参函数并执行已由 PLAN-1430 变基复验：`tests/aac-syntax/tests/m4/checked_events.rs` 的 `v03_spec_parameter_constraint_in_handler_and_ordinary` 链接发布出的程序并读回状态。
  - 已知缺口：受约束泛型 `#[with(T as Spec)] fn read<T>(x T)` 不在本案范围，不产出 ABC（`AAC1047_NO_DESUGAR=1` 下停在 `aac.pending-work/1`，`checked_event_report` 下为 `INFER|-20`）。
  - 后续边界（T-05 NB-01～NB-03）：模块级全局 `var` 赋 spec 值、具体方法内直接传 `self` 给 spec 槽位、spec 方法重排命名实参与值位置 `if` 表达式尚未覆盖，留作有界跟进项。

## 受检 HIR 与受检实例事实共同发布及保旧边界（SD-03，PLAN-1538，2027-01-01）

- **结构化只读事实页（`aac.checked-instance-facts/1`）**：`aac/semantics/instances/checked_facts.at` 在 `tests/aac-syntax/semantic_driver.at::observe_bound` 的受检 HIR 之后产出内部只读事实页（经显式 `AAC1538_{FACTS_OUT,FACTS_STAGED,DIAG_OUT,FACTS_IN,GEN,MIN_GEN,EFFECT_BUDGET,CANCEL}` 激活，未启用时零开销），汇总包/目标/前端身份、`SOURCE`、`TEMPLATE`、`INSTANCE`、`CALLSITE`、`SLOT`、`EFFECT`/`EFFECT-CHAIN`/`CYCLE`、`POS-DEP`/`NEG-DEP`、`RESOURCE-*`/`LAST-USE`、`SUSPEND-*`、`EVALUABLE` 与规范 `PAGE-DIGEST`；已同步登记至 `tests/aac-syntax/src/native.rs`、`crates/av/examples/prepare_m7_aa2r_closure_native.rs` 与 `crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`（`gen1_modules()` 自动纳管），保持 `core_hir.at <= 524,288 B`、`desugar_source.at < 429,632 B`、`aace-module-dependencies` 0 违例与 RACE 默认不变。
- **失败保旧与迟到旧代防护**：`publish_checked_facts_atomic` 在检查失败、取消、预算耗尽或迟到旧代（`GEN < MIN_GEN`）时零新成功发布、原样保留磁盘上既有良品页（摘要逐字节不变，供下次真实读取继续使用）；错误工程仅向 `DIAG_OUT` 写入 `build_diagnostic_only_page` 局部诊断记录，严禁提交成功页、可求值事实或可执行物；修复后重新发布结果与独立冷建逐字节一致。
- **真实消费端独立准入门（`AAC1047_HIR=admit-checked-facts`）**：`admit_checked_facts_page` 拆分为 `admit_structural_records`、`admit_structural_effects`、`admit_live_headers_and_instances` 与 `admit_live_effects_and_resources`（全部控制在 16 MiB 所有权分析预算内），同时校验页摘要、结构不变式（`EVALUABLE true` 须全员 `pure` 且零冲突/未知/环/耗尽，非纯/环/未知须具齐备链与负依赖）及与现场重算结果的全记录族逐行比对（除受 `MIN_GEN` 约束的 `GENERATION` 与 `PAGE-DIGEST` 外全量核验），即使攻击者重算 `PAGE-DIGEST`，任意篡改槽位、调用跨度、目标、依赖、资源代次、末用记录、挂起状态或伪造 `EVALUABLE true` 均以具名 `consumer.*` 码拒绝。交 PLAN-1539 接入 `meta.at`/`cte.at`/`query.at`/`store.at` 实际读者。
