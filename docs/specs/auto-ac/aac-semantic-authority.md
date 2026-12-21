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
  - `typecheck.at` 仅在局部借用逃逸检查处通过 `enclosing_frame_or_handler()` 将 `age-on-widget-handler` 视为独立帧边界；`enclosing_function()` 对事件处理器保持返回 `-1`（处理器无返回通道，不削弱 `.?` 传播或 `return` 检查）。`age-handler-param-name` 跳过 `inference_error()`（其类型应来自对应 `msg` 变体载荷槽）；在载荷槽类型注入接通前，该项按 fail-closed 落入 `type_unknown()`。
- **诊断来源**：
  - 领域结构与 arity 拒绝报 `source.age.component-event`、`source.age.msg-duplicate`、`source.age.msg-unknown`、`source.age.handler-parameter-type` 或 `source.age.component-unsupported`（保留原始作者字节跨度，拒绝前零业务效果）。
  - 载荷值类型错（如向 `Add(int)` 传 `true`）报共享 `source.type-mismatch`；同步双可变借用冲突与局部视图逃逸沿共享 `verify` 阶段拒发（`mir.borrow-escape` 等）。
- **声明式领域角色表**：
  - `domain_validate_roles` / `domain_classify_by_roles` 仅按精确规则名查表（禁止 `cfg-`/`age-`/`ui-` 前缀猜测），支持 `cfg-pair`、AGE、UI 及无前缀自定义规则，缺角色/非法标识/未知角色/重复规则/大小写冲突一律 fail-closed（零部分行产出），且映射变化不影响无关普通语句。
- **已验证范围与未验边界**：
  - Spark Linux ARM64 证据由 `tests/aac-syntax/tests/m4/domain.rs`（`ace-aac-frontend`）承担，使用真实 `age-component` 与 `config-document` + `auto-config.at` overlay 解析行及模拟事件输入（无需窗口）；真实 AGE/UI/LSP 宿主、Windows 专属组与 Aunix x64 实跑仍标未验，分别交下游与 `M4-W`/`M4-A`。
