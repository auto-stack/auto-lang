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

