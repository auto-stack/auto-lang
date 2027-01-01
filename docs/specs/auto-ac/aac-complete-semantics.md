# AAC 完整语义控制面 (aac-complete-semantics)

Spec 归 PLAN-1049 (SD-01) 交付。描述已落地的 Auto 侧控制效果分类、资源
审计与领域节点分类;闭包/动态/异步与完整资源体系的执行尾为具名后继
(1050/1051/1053)。

## 1. 控制效果分类

- `aac/semantics/control/control.at` 对函数体内的短路 `&&`/`||` 位点给出
  静态分类(`CTL-LAZY <op> <span> RHS=<trap|pure>`):RHS 含除法/取余/调用等
  trap 能力的位点标 `trap`,否则 `pure`。
- 短路右侧不得成为无条件效果;1055 基础 MIR 已按 CFG 惰性执行布尔控制流。
- 分支/循环/早退/错误传播、`?T`/`!T` 区分、闭包 capture 与函数值为具名
  后继(1050/1053)。

## 2. 资源审计(有界)

- `aac/semantics/resources/resources.at` 在绑定前审计函数体的 `.move`
  转移后对同一局部的裸引用,以 `resource.use-after-move` 具名拒绝
  (后端前拒绝);合法近邻(无转移或无转移后读取)通过。
- 完整 borrow/move/drop/alias 事实、跨分支合流、循环回边、foreign 句柄/
  回调/future 限制为具名后继(1050/1051)。

## 3. 领域节点分类

- `aac/semantics/domains/domains.at` 对 Schema/AutoUI/AGE `node { view {
  text ... } }` 声明给出模块/名字/span 分类(`DOMAIN-NODE`),不把领域节点
  静默当作标量运行时代码;无 renderer 时本阶段只签语义,真实 host 执行
  为具名后继(1053)。

## 4. 原语方法与泛型构造事实（SD-AACCL-02，PLAN-1068）

- **`Str` / `char` 原语方法**：`builtin_member_call` 与 `type_prefix_ref` / `type_prefix_kind` 共同识别 `Str.char_at(int) -> char`、`char.to_codepoint() -> int` 与静态 `char.from_codepoint(int) -> char`，接入推导与校验；非接收者类型（如 `int.char_at`）或错参类型在 typecheck 阶段具名拒绝（`type.member` / `type.argument`）。
- **`List<T>.new()` 泛型构造**：在推导与校验中共用 `generic-atom` 的 `List` / `new` 识别，复用注解类型应用与 intern 表构造 `List<T>`（含嵌套 `List<List<int>>.new()`），零实参通过、额外实参报 `type.argument`，未知类型/参数数错误/未知方法报 `type.unresolved`，不引入隐式转换。

## 5. AAC 源语义与诊断对齐（SD-01，PLAN-1142）

下列行为由 `experimental/ace/aac/semantics/**/*.at`（自举 Auto 实现，驱动
`experimental/ace/tests/aac-syntax/semantic_driver.at`）在 Gen1 链上落地，诊断的
（阶段, 码）按 AV oracle 判分（判分器 `ac_gen1.rs::stated_diagnostic` 只信任报告
自述的 `source.*` / `verify.*` / `mir.*` / `cte.*` 前缀与 `type-mismatch`、
`ambiguous-candidates`）。CL 矩阵现状 **208 PASS / 17 FAIL / 399 named_gap /
0 adapter_error**（645 行）；未过行不是本节合同的一部分。

- **所有权与借用**：`view` / `move` 扫描对 `move` 转移后再读报 verify
  `mir.use-after-move`（MIR 初始化分析另记「可能已移动」位）；返回借自局部 owned
  值的视图报 `mir.borrow-escape`；从列表下标读出含 owned 字段的 record 整体报
  resolve `source.view-escape`；对 `let` 绑定或 `let` 接收者调用 `mut fn` 报
  verify `verify.immutable-write`，同一绑定的两个 `mut` 形参报
  `verify.mut-conflict`；对不含 owned 字段的普通 record 做 MOVE 报 verify
  `mir.ownership-required`；`move` 形参按 owned 局部降低。
- **`self` 与方法**：非静态方法内显式 `self` 可绑定，`mut fn` / `ext` 块方法体的
  `self.n = …` / `+=` 降低到合成 self 槽；对接收者本身赋值（`self = …`、
  `self += …`）报 resolve `source.unsupported`。嵌套具名函数读取外层局部报
  `source.nested-fn-no-capture`。
- **闭包**：lambda 形参/体定型，HIR 为每个 lambda 开独立函数；捕获外层局部在
  create_closure 表达式上登记（按值），体内读改写为 `env_get`；线格式按 av-core
  已冻结布局（create-closure `(dst, callee, count, (kind, slot)*)`、env 声明
  `(flag, count, type_idx*)`），未改 Rust 协议。native 车道的 `EnvGet` 未实现，
  捕获闭包在该车道为具名缺口 `gen1.native-closure-env`（owner PLAN-972）；
  AV 车道可执行。
- **诊断对齐（节选）**：未处理的 Option 在 let/赋值位置报 verify
  `source.type-mismatch`；数值宽度错配报 resolve、跨车道比较报 verify；调用非
  函数报 resolve `source.not-callable`；模块族（`source.module-missing` /
  `-private` / `-cycle` / `-init-cycle`）、原型无定义 `source.unresolved`、属性
  三分（`source.attribute-unknown` / `-position` / `-duplicate`）、未定义参数化
  类型 `source.undefined`、多 spec 成员歧义 `ambiguous-candidates`、模式重复/
  非穷尽、空数组/空列表字面量、`Str` 谓词错配、`print(bool)` 落 `true`/`false`。
- **`ext` 块运算符方法**：六条拒绝对齐 oracle（type 体内声明、重复槽位、未绑定、
  与内建混算、按名调用等）；**正向调用路径（`a + b` 调 `ext` 方法）未实现**。
- **具名后继（PLAN-1142 r7/r8 移交）**：跨调用效果/异常/异步（`try`/`catch`/
  `yield`/调度，MIR 与 ABC 尚无对应指令）、FFI 入口（worker 未接 provider）、
  运算符重载正向路径、列表 HOF 的 lowering。

## 6. PLAN-1252 更新（CL 语言完备性、效果、调度与 FFI，2026-12-07）

- **语言语义补齐**：落地 `ext` 块运算符方法正向分派、列表高阶函数（HOF）、借用与切片
  语义、非标量/移动全局对象、静态对象，以及 `desugar_source.at` 顶层 `.?` 传播守卫
  （`007_propagate_some` / `008_propagate_none` 通过）。
- **效果与并发调度**：落地 `try/catch/finally/rethrow`、`~Iter<T>` 生成器
  （`yield`/`close`）、捕获闭包、`async/await`、`task`、actor 与协作式调度器；
  CL 语料库 `pending-work/effects` 降为 `0`。
- **受检 C/Rust FFI**：通过 `source.foreign-capability`、`source.use-rs.provider`、
  `admit_foreign_provider_with_spans` 及预处理 provider（`f0_text`、`parity1093_c`）
  打通 `use.rs` / `use.c` 端到端 FFI 准入与执行；`pending-work/foreign` 降为 `0`。
- **Python 边界**：`use.py` 按 `PLAN-1164`（`AC-SCOPE-PYTHON`，归属 AV 与 A2PY 车道）
  在 CL 624 required 分母中保持为具名范围边界（`named_gap`，67 行，`0 adapter_error`）。
- **CL Gen1 语料现状**：在 `d6bf647b95`（合并 `master` 后 44 文件 / 715 行，
  `language.suite.ad` SHA-256 `4c051302...`）与冻结 41 文件 / 645 行（`d86ae77e30`）均达成
  **506 PASS / 8 FAIL / 110 named_gap / 0 adapter_error**（required 分母 624，较基线
  208 PASS 净增 **+298 PASS**；`no_paired_av_check` 41 文件为 21、44 文件为 91）。


## PLAN-1429 增量（SD-01，仅 `aace-dev` 研发线生效）

本节记录 M4 生成式前端领域角色侧表（5 列角色行 + 同代 10 列 AST）的真实消费与 `domains.at` 修复；`master` 与 M3/M3.5 候选入口保持不变。

- **角色侧表消费模块（`aac/semantics/domains/domain_rows.at`）**：对生成包 `aace_gen_ast.at::extract_domain_role_rows` 产出的 5 列角色行（`row, kind_id, role_id, start, end`）与同代 10 列 AST 按模块联合验证：五列对齐、行界、种类与角色字典一致（复用 `domains.at::domain_validate_roles_bounded`）、字节/行基址、范围与模块来源配置、角色映射摘要代次，以及每个映射规则必有一行的完整性。任一失败以具名码拒绝（`-1` 对齐、`-2` 行界、`-3` 种类、`-4` 角色、`-5` 范围、`-6` 来源配置、`-7` 代次、`-8` 重复、`-9` 缺失、`-10` 顺序），零部分声明发布；未映射的合法普通节点不拒绝、不产生伪角色。通过后按 `append_source` 的字节/行基址计算工程行号与范围并保留原文件位置，投影出 Config（`cfg-document`/`cfg-pair`/`cfg-node` 三种 dep 名/范围、`CFG-PAIR`/`CFG-NODE`）与组件（`age-node`/`age-msg`/`age-msg-variant`/`age-payload`/`age-field`/`age-handler`/`age-param` 等）声明。
- **前端角色查询门面**：`semantic_tree.at` 统一暴露 `rule_kind_base`/`n_rules`/`rule_kind`/`rule_name`/`domain_role_count`/`domain_role_name`/`domain_role_id`/`domain_role_of_rule`/`domain_map_hash`/`extract_domain_role_rows`；生成适配器 `aace_generated_frontend.at` 以锁定生成包实现，手写 `semantic_frontend.at` 以 `syntax_program` 实现规则查询并返回空角色字典。`domains.at` 移除对 `source_ast`/`syntax_program` 旧表的直接导入，改经 `semantic_tree` 访问。
- **`domains.at` 修复**：`collect_node_messages` 遍历全部 `age-msg-variants` 兄弟块（换行分隔的多行 `msg` 变体零丢行、重复变体仍报 `source.age.msg-duplicate`）；`str_list_get`/`contains`/`find` 的 O(n²)/O(n³) 全表旋转改为扁平字节 arena + stride-2 目录的 O(1) 行读取（符合 Gen1 `verify.view-escape`）；`domain_validate_roles`/`domain_classify_by_roles`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report` 补齐 `fuel`/`deadline` 守卫（`domain_validate_roles_bounded` 返回 `-6` `domain.role.budget`）；`allowed` 与 `rule`/`source` 空白/换行、非法标识均具名拒绝，并清理 `domain_classify_by_roles` 冗余参数 `src`。
- **测试与独立样本（`tests/aac-syntax/tests/m4/domain_rows.rs`，`mod.rs` 登记）**：新增独立生成的 Config/UI/dialect 样本包（`tests/aac-syntax/fixtures/aace-domain-rows/`，非公共语言套件，不伪造 Case ID），覆盖 V-01（Config 三种 dep + 换行多行 msg 变体/载荷/模型字段/handler 读回，普通节点零伪角色）、V-02（`--domain-map` 与 `--dialect` 的 A→B→A 合法映射实差与恢复、同一文件第二模块工程位置与原切片往返、缺失字节基址拒绝）、V-03（行号/角色/范围/重复/缺失/错代/错对齐具名拒绝且零部分发布、原合法输入重放）；配有 `cargo test --offline -p ace-core --test conformance plan982_config_document` 独立参考。

## 7. PLAN-1535 更新（按绑定与代次的统一同步借用与移动检查，SD-01，2026-12-31）

- **按绑定与代次的整次调用检查**：`aac/semantics/resources/resources.at` 衔接 `binding.at` 与 `typecheck.at`，对普通调用、具名参数、方法隐式接收者（含括号基底与字段链）、`take-atom` 单参调用及闭包调用（含字段/下标/IIFE 闭包求值，优先读 `facts[pf]`）按源码求值序与声明槽位执行整组借用/移动访问检查，同时保留 `AAC1049_RESOURCES` 旧审计入口。全组验证通过后才原子提交状态变化；遇到重复独占、共享/独占冲突、未知来源或燃料耗尽时零部分提交，解除冲突后可干净重试。
- **词法块视图生存期与隐式移动**：`str` 借用视图与本地借用绑定按词法块级生存期跟踪（对齐 `lower_base.at`），覆盖 `for (cond)` 与外层循环、显式 `.move`、隐式值移动（`Str`、含资源记录、枚举/Option/Result/List、闭包及捕获）、花括号构造器（`ctor-expr`）、列表字面量、变体载荷封装、直接写入、集合修改及同调用兄弟实参冲突（`verify.mut-conflict`）。普通只读记录在进入局部、赋值、字段、列表或变体载荷等拥有位置时按字段物化副本；借入资源记录及其资源子字段禁止隐式逃逸（`verify.ownership-required`）。
- **检查/运行共路与改写定位**：`tests/aac-syntax/semantic_driver.at` 使 `check`、`run`、`build` 共用受检资源检查、展开后复检与受控 `mut` 参数写回；改写生成名自动避让用户标识，求值顺序与写回点保持在原控制流位置，绑定/类型/资源/HIR/MIR 诊断均逆映射回模块原文 UTF-8 半开字节区间。编译拒绝时不发布新成功事实、缓存、ABC 或 ELF。同时保留 `before_resource_rewrite` 改写前接入点供跨挂起借用检查（PLAN-1536）直接扩展，且保持 RACE 默认路径不变。

## 8. PLAN-1536 更新（跨挂起借用检查、原位诊断与活值事实，SD-01，2027-01-01）

- **原始 AST 捕获与挂起边分析（`aac/semantics/desugar_sched.at`）**：在闭包/异步改写前经 `scheduler_source_edges` 采集同步闭包借用读、异步体捕获与挂起点（`sleep` / `.wait`），追踪多跳不可变与 `var` 别名链（含条件分支汇流与同块覆写控制）、成员/扩展方法返回类型及字符串拼接借用源；通过 `ds_closure_direct_sync_only` 区分挂起前同步直调（正常提升，含带形参 `~T`/`#[async]` 异步函数体）与跨挂起/跨模板逃逸（延后至泛型展开后的 `before_resource_rewrite` 统一判定，避免提前触发零跨度 `resolve/source.closure-capture-unsupported` 遮蔽 1536 Verify 诊断或 1534 `source.instances-bound` 约束错），并完整保留非异步 `1363` 与直接借入 `str` 形参近邻行为。
- **跨挂起借用检查与挂起点活值事实（`aac/semantics/resources/resources.at`）**：经 1535 共用入口 `before_resource_rewrite` 接入 `check_suspension_edges`，在 Phase-1 只读核验每条边的绑定、单调代次（保活 V-05 篡改拒绝与多代 `var` 重赋）、借用源、燃料预算与挂起跨度，Phase-2 原子提交并按模块、源版、原文 UTF-8 半开字节区间、绑定与代次发布捕获、同步消费、借用结束（区分借用结束与资源释放）、各挂起点活值与清理归属（主调者 vs 异步体）以及 `resolved`/`conflict`/`unknown`/`budget` 状态；供 PLAN-1538 消费。
- **原位拒绝与零污染合同**：异步体捕获仍借用局部值的闭包（含 1370 `470` 及传递/`var`/条件汇流/方法返回/字符串拼接/内联/异步函数体变体）在 `check`/`run`/`build` 三入口均于原调用 UTF-8 跨度报 `verify / verify.closure-borrow-escape`（含 `cannot be captured by another closure`），绝不发布虚假 `SUSPENSION-STATUS resolved`、零部分资源转移、零 ABC/ELF/执行产物与零 AAV 调用；拒绝后恢复至合法源码与同源冷建一致。保持 `tests/aac-syntax/semantic_driver.at` 零修改、`aac/semantics/desugar_source.at < 429,632 B`、`aac/hir/core_hir.at <= 524,288 B` 及 RACE 默认轨道不变。

## 9. PLAN-1538 更新（有界传递效果闭包、借用消费与正负依赖，SD-02，2027-01-01）

- **1535/1536 资源与挂起事实消费**：`aac/semantics/instances/checked_facts.at` 在改写前与受检后消费 `resources.at` 与 `desugar_sched.at` 的真实绑定、资源代次、读写/独占访问、末用（`LAST-USE`）、移动/恢复及跨挂起活值/清理归属（`SUSPEND-FACT`/`SUSPEND-STATUS`），按作用域与调用点分别绑定（绝不将某处安全借用扩至另一作用域或将 460 成功事实回填 470）。
- **有界传递效果闭包与改写前 `mut` 写入采集**：`capture_pre_rewrite_mut_facts` 在 `run_resource_stage` 与 `desugar_mir_sources` 剥离 `mut` 参数写回和 `mut fn`（`__mutm_<Type>_<method>`）前采集 `PMUT-FN`/`PMUT-METHOD` 并还原 `<Type>.<method>` 名称（过滤 `__MpRet_*`/`__MutResult_*`/`__mutr_*` 合成载体）；`analyze_owner_effects` / `walk_fn_effects` 沿受检调用边遍历标量、只读字段、内建算术/比较、已选静态函数与具体接收者方法（含 `type`/`ext` 方法与未执行死分支），仅当完整闭包零可观察写入、零控制台/外调/平台服务、零挂起、零未知动态边、零未证依赖环且零预算耗尽时才证明 `pure`（纯局部 `var` 写入保持 `pure`），同时记录正依赖（`POS-DEP`）、负依赖（`NEG-DEP`）、传播链（`EFFECT-CHAIN`）与回边环（`CYCLE`，不拒绝合法运行时递归）；未解析后缀内建方法（`-4`）与直接调用（`-3`）分离判定，避免遮蔽平台 I/O 名。
- **燃料、取消与未知边界**：沿用显式燃料预算（`AAC1538_EFFECT_BUDGET`）与取消标记（`AAC1538_CANCEL`），严格区分 `budget` 耗尽、语义冲突、`unknown` 与 `unproved-cycle`，且未决效果不抹除独立已决的签名事实。

## 10. PLAN-1569 更新（跨模块限定事实解析与选定方法效果失效分离，SD-02，2027-01-01）

- **跨模块限定调用受检解析（`aac/semantics/instances/checked_facts.at`）**：`resolve_checked_call` 补齐 `direct_callee` 跨模块限定调用路径解析，使多模块同名记录与泛型实例（如 1088 `535` 与双模块 `Box<Str>`/标量对照）准确命中真实目标声明与正依赖，消除伪 `unknown` 与伪 `NEG-DEP`。
- **选定方法效果精确传播与签名/求值失效分离**：在 1364 两键三处（`Alpha,Beta`、`Beta,Alpha`、`Alpha,Beta`）中仅编辑中间调用实际选中的 `Beta.first` 方法体增设控制台打印时，传递效果闭包仅将依赖该具体选定实现的 `Beta,Alpha` 标记为 `impure/console`（运行时实测打印 `beta-first` 且受检 CTE 求值即使存在旧值缓存亦拒绝执行与复用），同时保持未受影响的 `Alpha,Beta` 实例 `pure` 热缓存命中，并保持受影响调用的只读签名查询（`query_checked_signature`）在零执行下仍可读；编辑未被选中的方法（同宽 `unused` 对照）不触发任何伪失效。
- **候选增删、错证拒控与恢复一致**：在同工程增删候选方法/遵从关系、重送旧关联或篡改依赖后重算事实页摘要时，1538 真实准入与 1539 真实消费双端一律拒收；冷建、重开、三点撤权与恢复均记录真实计数且恢复与独立冷建一致，保持 RACE 默认与各后端真实支持面（1370 `440` AAV 实跑 `42/40/2/43` 得 `42`、`LIVE_ALLOCS=0`，Native `D-1144-01` 与 AA2R 记录型边界如实分列）。
