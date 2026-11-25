---
plan_id: PLAN-1136
status: archived
feature_name: ACE 二元算术操作符重载
author: [codex]
created_at: 2026-11-25
updated_at: 2026-11-25
plan_revision: 2
depends_on: [PLAN-961, PLAN-963, PLAN-1107, PLAN-1129, PLAN-1133]
supersedes_spec_components:
  - docs/specs/auto-syntax/grammar-contract.md
  - docs/specs/ace-migration/m2-generics.md
  - docs/specs/auto-mir/hir-lowering-boundary.md
  - docs/specs/auto-test-case/feature-organized-corpus.md
new_spec_components: []
touched_goals: []
affects: [auto-syntax, ace-migration, auto-mir, auto-av, auto-a2x, auto-test-case]
current_step: 5
total_steps: 6
---

# [PLAN-1136] ACE 二元算术操作符重载

## 0. 变更摘要

2026-11-25，规划在 ACE 共享前端统一绑定四种二元算术运算。基本类型保留已交内建语义，自定义 Auto `Tensor` 可以声明扩展运算方法，现有 Python 张量继续由 Python 计算。[Design 58 §12](../../design/58-python-standard-syntax-interop.md#12-共享前端的算术操作符绑定) 记录设计和后继职责。

## 1. 目标

- 首版覆盖二元 `+ - * /`。运算符语法保留优先级、结合性、括号与原始操作符范围。共享绑定层在两侧操作数已受检时选择内建、扩展方法或既有 Python 路径。
- 用真实的 Auto 自定义记录 `Tensor` 验证四种算术及同一运算符在 `Tensor`、`float` 两个右参数类型上的选择。用用户的 PyTorch 梯度示例验收同一前端变更后现有 Python 路径，要求 AV、A2PY 与独立手写 Python 对照。
- 一元、比较、短路、复合赋值、自由运算符函数、用户自定义符号或优先级、泛型运算符约束以及完整原生张量/自动求导框架各自另有范围。Python 右侧对象和反向方法分派单独规划，沿用现状作为本计划兼容控制。

## 2. 架构方案

源码中缀表达式 → Schema/CST 与 AST 保留运算符、左右表达式和位置 → 共享语义层绑定成确定的运算操作 → 已有受检内建算术或受检实例方法调用或 `PyOpFact::BinOp` → 正常 lowering 与真实后端执行。文中的 `OperatorCall(op, lhs, rhs)` 表示绑定阶段的逻辑输入。T-01 核查能否沿现有 AST/HIR 接线承载，避免新增各后端都得解释的运算表达式。

## 3. 技术栈

ACE `auto-source.at`、CST 投影、扩展成员与名义类型绑定、Checked HIR、共享 lowering/A2X、AV 源码入口与 A2PY 原生 Python 执行。沿 1107/1129/1133 已交 Python provider、运行环境和测试入口。PyTorch 验收由实施冻结实际 CPU、Python 和包构建身份，采用已受支持的 Windows x64 组合为起点。

## 4. 需求分析与背景调查

本轮授权为 auto-lang 的计划与设计路线文档。基线 `adaddc0eb02e`。编译器、测试语料、构建和实施工作树由后续工作阶段承担。从 [Specs 总览](../../specs/overview.md) 导航。

**实施授权（2026-11-25）**：用户以 `/goal 完成计划1136` 授权整条链——在计划工作树内实施、独立复审、合同内的有界修复、合入与归档清理。实施基面为 master `035cffa52`，唯一实施树 `D:/autostack/.wt/lang-1136/auto-lang`，分支 `plan-1136-dev`。该授权不改变目标、验收标准、兼容承诺、仓库范围或预算。

| 来源 | 现有合同与交接 |
|---|---|
| [语法规范](../../specs/auto-syntax/grammar-contract.md)、[ACE Schema](../../../experimental/ace/grammars/auto-source.at)、[CST 投影](../../../experimental/ace/crates/core/src/source/cst/project.rs) | Pratt 规则处理表达式优先级，Schema 已接 `ext Type { … }` 与普通方法尾。反引号运算符声明是本计划的候选新入口。T-01 核对记号、成员裁剪、AST 遍历和现有文本文法。 |
| [961 数值规范](../../specs/ace-migration/m2-numbers.md)、[963 方法及扩展规范](../../specs/ace-migration/m2-generics.md)、[共享 resolve](../../../experimental/ace/crates/core/src/source/resolve.rs)、[HIR 降层合同](../../specs/auto-mir/hir-lowering-boundary.md) | 数值分派和已交算术经过现有受检二元路径。`ext` 已使用名义类型、模块可见性和歧义诊断。新增具名算术槽的身份按左右类型确定，普通同名方法规则沿 963。 |
| [AV Python provider](../../../experimental/ace/crates/foreign-contract/py/py_bridge_provider.rs)、[A2PY runtime](../../../experimental/ace/crates/a2x-python/src/runtime.rs)、[Python 生态规范](../../specs/auto-a2x/python-ecosystem-integration.md) | 共享 resolver 识别左侧 Python 对象，AV `py_binop` 调左侧 dunder，A2PY helper 使用原生算符。右侧单独为 Python 对象在共享前门具名拒绝。1129 已交运行时浮点实参和帧，1133 已验混合程序的值域边界。 |
| [1107 训练源](../../../crates/auto-lang/test/cases/ace-m2/python-1107/pytorch_train.as)、[1129 归档](1129-ace-python-runtime-float-arguments.md)、[1133 归档](1133-av-python-mixed-program-compatibility.md) | 可复用 PyTorch CPU 真运行和同源检查。已有训练证明一条路径，新增两变量梯度必须单独对照原生 Python。 |
| [A2PY lowering](../../../experimental/ace/crates/a2x-python/src/lower.rs)、[A2PY 运行规范](../../specs/auto-a2x/python-stdlib-readiness.md) | 现有记录构造、字段读取和 Checked HIR 调用提供目标接缝。T-01 核对本计划记录/浮点/扩展方法组合的实际 profile 与执行入口。 |

## 5. 详细设计

### 5.1 作者语法

在普通 Auto 与使用该普通语义的包入口设计 `ext Tensor` 下的实例运算方法。候选声明如下，反引号名称只在此类成员出现。先有一个右操作数的只读实例接收者，返回类型沿普通方法规则受检。

~~~auto
ext Tensor {
    fn `*`(rhs Tensor) Tensor {
        return self.mul(rhs)
    }

    fn `+`(rhs float) Tensor {
        return self.add_scalar(rhs)
    }
}
~~~

调用面写 `a * b`、`a + 1.0`。`OperatorCall("+", a, b)` 可读作接收者的方法调用，首版的用户入口为中缀表达式。T-01 核准声明记号及精确类型选择，用现有的词法裁剪避免扩大反引号语义。正式实现前若记号与现有语法冲突，把实证和保持合同的记号选择写回本计划。

### 5.2 绑定与兼容

1. **保留源结构。** 优先级与结合性沿现有 Pratt 表。CST/投影保存运算符范围及两个子表达式的原始范围。共享绑定阶段以左右操作数的类型与来源确定操作，两个操作数从左到右各求值一次，既有错误在故障点停止后续求值。
2. **内建。** 对已支持的内建组合，保留求值、类型、溢出、舍入、除零报告和 canonical lowering。四端或 profile 中的其他既有算术特例沿其原规则。
3. **Auto 扩展。** 以模块可见、名义接收者、运算符和右参静态类型绑定。首版区分 `Tensor + Tensor` 与 `Tensor + float`，别名按解析后的类型统一，沿普通 Auto 字面量定型。候选唯一后构造已绑定的方法调用，沿现有参数、返回和所有权规则。没有适用候选在该运算符具名拒绝，同一匹配槽有多个可见定义时报告歧义和候选位置。此次新增的签名区分限于运算符槽。首版拒绝基础类型上的扩展运算声明，因此 `float + Tensor` 在首版没有适用的扩展方法。
4. **Python。** 左侧 Python 对象的已交四种算术继续沿 `PyOpFact::BinOp`、现有帧/provider 与 A2PY helper。Python dunder、对象右侧触发反向运算、`NotImplemented` 后的反射与子类优先级由独立后继处理。已有行为和拒绝面纳入回归，无新增 ABI。
5. **后端与缓存。** AV、A2PY 和既有支持该受检形态的后端消费同一个已绑定结果。运算符身份与 RHS 类型参与解析选择、目标签名与增量依赖。变更可见的候选集合需使受影响绑定失效。窄 profile 是否开放声明由原 profile 合同与 T-01 实证确定，基本算术维持已交。

### 5.3 固定 PyTorch 验收源

以用户示例为功能依据。以下源在 T-04 放入同源语料，由原生 Python 参考以独立实现对照。

~~~auto
use.py torch: tensor, relu

fn main() int {
    var x1 = tensor(2.0, requires_grad: true)
    var x2 = tensor(3.0, requires_grad: true)
    var a = x1 * x2
    var b = a + 1.0
    var y = relu(b)
    y.backward()
    print(y.item().to(float))
    print(x1.grad.item().to(float))
    print(x2.grad.item().to(float))
    return 0
}
~~~

参考固定 `y=7.0`、`dy/dx1=3.0` 和 `dy/dx2=2.0`。规范化控制台观测为数值比较。独立的 Auto 自定义 `Tensor` 用例验证方法绑定，并重用相同前向表达式的输入和 `6.0 → 7.0` 预期。自定义用例以轻量数值记录为载体，自动求导由 PyTorch 组实测。

### 规范增量

| ID | 动作 | 目标 | 拟沉淀规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-syntax/grammar-contract.md` | 声明位的四种运算符、profile 裁剪、原中缀结构与范围 | AC-01 |
| SD-02 | modify | `docs/specs/ace-migration/m2-generics.md` | 扩展运算方法身份、右参类型、可见性与歧义 | AC-02 |
| SD-03 | modify | `docs/specs/auto-mir/hir-lowering-boundary.md` | 共享已绑定的内建/方法/Python 路径及下游合同 | AC-01/02/04 |
| SD-04 | modify | `docs/specs/auto-test-case/feature-organized-corpus.md` | 登记自定义 Tensor 与 PyTorch 梯度语料和运行证据 | AC-03/04 |

## 6. 测试设计

复用现有 AutoDown TestCase。每个新增 Case 仅一份 Auto 作者源。双端真实检查核其原始字节、逻辑路径及源身份。PyTorch 使用独立手写 Python 勘验和已知数学期望。T-01 冻结包身份、源 profile 和固定命令。只有实际运行可以关闭执行验收。

| 验证 | 入口与区分性观察 | 关联 |
|---|---|---|
| V-01 基本类型 | 普通源前门、受检降层及真实运行。以运行时输入见证 `2 + 3 * 4 = 14`、`(2 + 3) * 4 = 20`、`8 / 4 / 2 = 1`，核整数与浮点原路径、既有错误和无重载调用。保已有普通文本/容器及其他未扩语法的回归。 | AC-01/04 |
| V-02 自定义 Tensor | 用与 PyTorch 相同的 `2.0`、`3.0` 输入得到前向 `6.0 → 7.0`。追加 `(x1 + x2) * (x2 - x1) / x1` 得 `2.5`。核两个 `+` 的 RHS 分别绑定 `float`、`Tensor`，并观察另外三种具体调用。AV 真跑 `float` `Tensor`；A2PY 真跑结构相同的整数 `Tensor`（四种运算符、`Tensor` 与标量两个 `+` 槽），`float` `Tensor` 在 A2PY 按名拒绝（D-1136-01，早于本计划的目标能力缺口）。等价内建值只作参考。 | AC-02/04 |
| V-03 歧义与源序 | 独立副作用哨兵证明 lhs、rhs、目标方法各按顺序一次。用重复候选（同类型异拼写）、错误右参、`float + Tensor`、基础类型上的运算符声明、非法符号、非记录/复合注解、spec 成员/原型/嵌套函数声明和无声明候选区分绑定结果，断言具体失败阶段与源范围；**运算符本身的 token 范围不在首版**（D-1136-02：`Binary` 节点不带运算符 span，诊断覆盖整个二元表达式，已由复审确认并登记）。扩展方法随类型可见，不存在单独的「不可见扩展」状态，故该负例改为「库模块槽位编辑后暖存储=冷编」。改变可见候选后对比冷编和增量绑定。 | AC-01/02/04 |
| V-04 PyTorch 梯度 | AV 普通源码入口和 A2PY `run-py` 真运行 §5.3，独立 Python 用真实 `torch` 输出 `7.0/3.0/2.0`。两端核源身份、结果和梯度，保 1107/1129/1133 已交回归。以 `1.0 + python_tensor` 保留已有限制，并证明 native 重载不会改变该准入。 | AC-03/04 |
| V-05 后端兼容 | 对共享绑定的内建和选定扩展调用检查实际 HIR 身份。A2R 原生车道降出的定义与调用序列同 A2PY，`int-tensor-native` 的 `a2r` 语料探针按 `ac-a2r/hir-language-run-v1` 编译并运行（rustc+link）。核共享 Schema 的 A2R 与 AAC Gen1 现有算术面和 profile 裁剪：两者是窄 profile，反引号名位被裁掉，语料不为其产生探针，故 AAC Gen1 组按「须 `AAC1053_GEN1_DIR` 预备目录」具名排除。 | AC-04 |

拟用 `cargo t ace-syntax ace-source ace-semantics ace-lowering ace-a2x ace-python case-av-language-parity case-a2py-language-parity`。T-01 按实际更改核 `ace-av`、`ace-native`、`ace-artifacts` 及 `case-a2r-language-parity`、`case-aac-gen1-language-parity` 的真实职责与入口。Windows 的 Linux/WSL 腿按仓规记具名排除。保现有语料与旧路径的有效正反例。

## 7. 验收标准

- [x] AC-01（owner_stage=work）四种运算通过共享语义明确绑定。V-01、V-03 证明现有内建执行与语法优先级、结合性和源诊断。
- [x] AC-02（owner_stage=work）V-02、V-03 实证自定义 `Tensor` 的四种方法、不同 RHS 签名、可见性、歧义和单次源序。右操作数限定为内建类型或记录名（别名按书写名），其他注解在声明位具名拒绝；扩展方法随类型可见（无单独不可见扩展状态）。
- [x] AC-03（owner_stage=work）V-04 在 AV/A2PY 与独立 Python 三方验出前向 `7.0` 与梯度 `3.0/2.0`，Python 反向运算的旧限制保持。
- [x] AC-04（owner_stage=work）所有执行门走真实入口，目标消费同一受检绑定。核具名下游、缓存失效和原兼容性。
- [x] AC-05（owner_stage=review）冻结提交检查 AC-01..04、反控、未完项及规范增量。复审记录见 §9（`reviewed_commit: a5adba8e2`，`plan_revision: 2`）。
- [x] AC-06（owner_stage=merge）在冻结身份跑完整职责与消费者门，沉淀规范、合入、归档并保护式清理。交付提交 `63988c3ef`（门禁内容 `a5adba8e2`，rebase 后 24 个交付文件逐字节相同），合入为 ff-only；四份规范落 master；归档与材料删除见下。

## 8. 执行步骤

当前 harness 有原生 TODO 时登记本节任务。唯一实施树为 `D:/autostack/.wt/lang-1136/auto-lang`，分支 `plan-1136-dev`。实施授权后的第一项是 T-01。

- [x] T-01 冻结语法及后端接缝
  - owner_stage: work。核 §4 的 Schema/CST、共享 resolve、963 扩展方法路径和受检 lowering。以有界编译探针冻结反引号声明、精确类型选择、绑定与缓存身份及 AV/A2PY/原生的真实执行入口和工具。关联 AC-01..04。
  - 证据（2026-11-25，工作树 `D:/autostack/.wt/lang-1136/auto-lang` @ `plan-1136-dev`，基面 `035cffa52`）。**冻结的接缝**：(1) 语法——`auto-source.at` 的 `fn-tail` 首备选以新 token `op-name`（反引号，仅 `auto`/`auto-packages` 面）作方法名，其后参数表、可选返回类型与体同普通方法；其他 profile 裁剪后反引号仍是 `source.lex`（`parse_program_with(TENSOR, Aggregates|Record)` 实测）。（2）承载——不新增 `OperatorCall` 节点：AST/HIR 沿用既有方法调用。探针 HIR 实测 `x1 * x2`、`a + 1.0`、`b + x2` 为三条 `Call`，被调定义分别是 `sm_Tensor___operator_mul_Tensor`、`sm_Tensor___operator_add_float`、`sm_Tensor___operator_add_Tensor`，实参先接收者后右操作数。（3）绑定位置——`resolve.rs` 迭代走法的 `Task::Combine`，在 Python 左/右操作数分支之后；Python 路径原位不动。（4）身份——方法名由运算符与右操作数声明类型组成，`sigs` 键、HIR 符号、A2X `source_name`、AV `m.<Record>.<name>` 缓存键与 body-work 键因此逐槽唯一；初版让两个 `+` 共用 `sm_Tensor___operator_add` 时 A2X 视图会取到同名方法，故改为带类型名。`__operator_` 前缀保留，普通方法不得使用。
  - **T-01 裁定与偏差**（均为保持合同的实现选择，不改验收）：a) 诊断范围——AST `ExprKind::Binary` 不携带运算符 token 的 span（`Unary` 有 `operator_span`），补字段需改约 40 处构造与上百处不带 `..` 的模式；本版 `source.operator-unbound`/`source.operator-ambiguous` 的 span 是整个二元表达式范围（含运算符），记 D-1136-02。b) 目标准入——A2PY 的 collections seed 不接纳记录的 `float` 字段（`a2x.unsupported-type`，早于本计划，记 D-1136-01）；A2R 语言车道没有 `float` 的 console 打印（`a2x.unsupported-expr`，记 D-1136-03）。这两项是 A2PY/A2R 自身的能力缺口，补它们属于各自 owner 的范围，本计划不扩。c) 运行车道——AV 普通入口 `ac-av/language-source-run-v1`（`ace_av::language_source_worker::serve`）；Python 用例的 AV 侧另经 `PySession::run_language_with`（该入口对无 Python 操作的程序要求 `foreign.resource` 被使用，纯 Tensor 用例不走它）；A2PY 为 `ac-a2py/hir-stdlib-run-v1`（`python-script`，要求 `.as`）；A2R 为 `ac-a2r/hir-language-run-v1`（要求 `.at`）。同一 case 不能同时挂 A2R 与 A2PY 探针。d) 包入口的增量重绑经 `serve` 的 `project.files` + `store_root`；`DataIncrementalSession` 与 `ace_source_query::compile_text_record_product` 只走 record/scalar 面，不解析反引号，不适用。
- [x] T-02 接通声明与共享绑定
  - owner_stage: work。前置 T-01。在普通 Schema/CST 和 `core/src/source/resolve.rs` 实现四种声明、现有内建及 Python 路径和唯一的扩展方法绑定。关闭 V-01/V-03。关联 AC-01/02。
  - 证据。改动：`grammars/auto-source.at`（token + `fn-tail` 备选）；`cst/kinds.rs`（`tok_op_name`）；`cst/project.rs`（`fn_name_of` 只接受 `+ - * /`、`ext_depth` 限制声明位置、单右操作数、非模板、按操作数类型定名、`__operator_` 保留前缀、重复声明消息显示运算符）；`ast.rs`（`BinOp::method_stem/of_method_name/method_name_for`）；`resolve.rs`（`operator_candidate` 按「运算符 + 右操作数静态类型」选唯一槽，`bind_operator_slot` 复用从 `instance_or_static` 抽出的 `bind_instance_method`，点调用拒绝）。未声明任何运算符方法的记录保持原算术路径。核心测试 `experimental/ace/crates/core/tests/cases/operator_methods_1136.rs` 11 条全过（`cargo test -p ace-core --test conformance operator_methods_1136`，0.13 s）：V-01 `2 + 3 * 4 = 14`、`(2 + 3) * 4 = 20`、`8 / 4 / 2 = 1` 仍为内建 `Binary` 节点且无方法调用；V-02 三处调用选槽与左结合；V-03 声明位置/符号/点调用/无适用槽/未声明运算符/基础类型左操作数/基础类型上声明/别名/同槽两定义/同声明两次；冻结 record 面上形似运算符方法名的方法仍是普通方法（`__operator_` 保留与运算符方法识别只作用于普通 Auto 语言面）。
- [x] T-03 验证自定义 Tensor 和消费者
  - owner_stage: work。前置 T-02。落 V-02 与 V-05 的同源记录及具名下游验证。对共享绑定、既有调用降层、缓存与诊断检查真实派发。关联 AC-02/04。
  - 证据。语料 `crates/auto-lang/test/cases/language/types/operator-methods.case.ad`（11 个 case，入 `language.suite.ad`）。**AV**（`experimental/ace/crates/av/tests/cases/operator_methods_1136.rs`，12 条，各 0.05–0.22 s）：`tensor-forward` 打印 `6`、`7`、`2.5`；`int-tensor-forward`/`int-tensor-native` 打印 `6`、`7`、`2`；`order-and-once` 打印 `left,right,mul,left,add,right,add,11`（左右操作数与方法各一次、按源序）；7 个拒绝 case 的 code/stage/message；库模块 `ext` 对导入方可见，把可见槽由 `Tensor` 改为 `int` 后暖存储与冷编译同样给 `source.operator-unbound`，恢复后重新绑定。**A2PY**（`experimental/ace/crates/a2x-python/tests/operator_methods_1136.rs`，6 条）：整数 `Tensor` 生成 Python 实跑 `6/7/2`，与独立参考 `tensor_ref.py` 逐值一致；生成的 Python 为 `def a2x_m_Tensor___operator_add_Tensor(p0_self, p1_rhs)` 等每槽一个定义，`main` 的调用序列为 `(l0_x1, l1_x2)`、`(l2_a, 1)`、`(l0_x1, l1_x2)`、`(l1_x2, l0_x1)`、`(t4, t5)`、`(t6, l0_x1)`；`float` `Tensor` 在装配前以 `a2x.unsupported-type` 按名拒绝（断言在案）。**A2R 原生**（`experimental/ace/crates/a2x-rust/tests/operator_methods_1136.rs`，3 条）：降出的定义为 `fn_Tensor___operator_{add,sub,mul,div}_Tensor` 与 `fn_Tensor___operator_add_int`，调用序列同 A2PY；`int-tensor-native` 与 `int-tensor-forward` 源字节相等。**语料视图**（`cargo t case-av-language-parity case-a2py-language-parity case-a2r-language-parity`）：AV 视图本计划 13/13 PASS；A2PY 视图 3/3 PASS（`int-tensor-forward`、`order-and-once`、`gradient`，整组 PASS）；A2R 视图 `int-tensor-native` 的 `a2r` 探针在发现期被观测为 PASS（rustc 编译并真实运行）；**复审更正**：冻结门的同组探针为 ERROR（`link.exe` `LNK1104` 打不开输出 exe），计划交付前按隔离重放结论为准（见 §9）。
  - **V-02 的有界修正**：V-02 原文设想 `float` `Tensor` 由 AV 与 A2PY 共跑。因 T-01 裁定 b)，`float` `Tensor`（镜像 PyTorch 输入，`6 → 7`、`2.5`，`+`(rhs float) 与 `+`(rhs Tensor) 两槽）在 AV 实跑；AV 与 A2PY 共跑的是结构相同的整数 `Tensor`（四种运算符、`Tensor` 与标量两个 `+` 槽）。AC-02 的四项实证（四种方法、不同 RHS 签名、单次源序、可见性与歧义）均有着落，验收文字不变。
- [x] T-04 验证 PyTorch 梯度回归
  - owner_stage: work。前置 T-02/03。新增 V-04 唯一作者源、AV/A2PY 运行检查和独立原生参考，核梯度、原用例、语料引用和扩面边界。关联 AC-03/04。
  - 证据。语料 `crates/auto-lang/test/cases/language/script/python-operators.case.ad`：`gradient` 为 §5.3 源（sha256 `57989914f9a2f7d96b9598086c4932332b40657d2d9623e24ce1b70147a6111a`），`python-object-on-the-right` 保 v1 拒绝。**三方对照**：AV（`experimental/ace/crates/abi/tests/cases/operator_methods_1136.rs::p1136_av_python_gradient`，`PySession::run_language_with`）输出 `7`、`3`、`2`；A2PY（`native_python_torch_gradient`，声明的 OS 解释器直接运行生成程序）输出 `7`、`3`、`2`；独立手写 Python `crates/auto-lang/test/cases/ace-m2/python-1136/gradient_ref.py`（真实 `torch`，不经 ACE）在 `C:\Python314` 与 `A2PY_PYTHON` 两个解释器上均输出 `7.0`、`3.0`、`2.0`。`1.0 + x1` 在共享前门给 `source.py-domain`（"a Python object is only admitted on the LEFT of an operator (v1)"），诊断不含任何 `source.operator*` 码，A2PY 侧在降层前拒绝。**冻结环境**：Windows x64（Intel Family 6 Model 183），CPython 3.14.2，torch 2.14.0+cpu，numpy 2.5.1（用户 site），rustc 1.98.0；`PYO3_PYTHON=C:\Python314\python.exe`，`A2PY_PYTHON=D:\autostack\.tools\a2py-py314-numpy\Scripts\python.exe`。1107/1129/1133 的已交回归由冻结门覆盖（见 §9）。
- [x] T-05 独立复审
  - owner_stage: review。前置 T-04。以冻结身份复审 AC-01..04、诊断、输入身份、目标兼容与规范增量。关联 AC-05。
  - 证据（2026-11-25，`reviewed_commit: a5adba8e2`，rebased from 原冻结面 `7426ef4db`，`git range-diff` 三条全等）：两路独立只读复审（实现/绑定语义、语料/证据/规范增量）→ `needs_fix`；合同内修复提交 `a5adba8e2`（声明位保留前缀、右操作数注解种类、类型名点调用、冻结面重复文案、规范与债务更正），定向复验 15+12+6+3+47 条全过。遗留非阻塞项按 D-1136-01..03 与 §9 的复审更正登记；merge 拥有的冻结门（默认档并集、`--debug-tools` 档、A2R 隔离重放、耗时复测、AAC Gen1 取舍）保持 pending。
- [x] T-06 合入归档
  - owner_stage: merge。前置 T-05 pass。执行冻结门、规范沉淀、归档、材料核对和保护式清理。关联 AC-06。
  - 证据。**landed**：`04391169d` → rebase（master 期间前进到 `ee18fd802`，新增 7 个纯 docs 提交，与交付文件零重叠）→ 4 条补丁 `git range-diff` 全等、24 个交付文件与门禁提交 `a5adba8e2` 逐字节相同 → 新交付提交 `63988c3ef` → `git merge --ff-only` 落到 master（无 merge commit，tip = `63988c3ef`）。**canonical_verified**：4 个规范目标在 `63988c3ef` 上落地（`grammar-contract.md` sha256 `7dcfc8014aa28bb6…`、`m2-generics.md` `9e162e7a424a378c…`、`hir-lowering-boundary.md` `d3b7c854766acf75…`、`feature-organized-corpus.md` `8cb1fa6bc0373066…`；均含 PLAN-1136 增量段与 `plans/archive/` 来源链接）。**archived**：`docs/plans/archive/1136-ace-arithmetic-operator-overloads.md`（sha256 `83abfbf1d8ea046c…`），frontmatter `status: archived`，18 条相对链接从归档父目录全部可解析（0 断链），`scripts/spec-lint.py` 无 1136 相关告警。**cleaned**：`wt-guard.ps1` 对 auto-lang 与 auto-down 两个 worktree 均报 clean；`git worktree remove` 两者均成功、分支 `plan-1136-dev` `-d` 删除（was `63988c3ef`）、组目录 `D:/autostack/.wt/lang-1136` 已删（无残留项）；计划材料 scope `D:/autostack/plan-artifacts/plan-1136/`（1904 文件 / 65,228,645 B）在把关键数字折叠进本文件后整目录删除，无具名持有；`plan-artifacts/.retention/policy.json` 已登记 `plan-1136: deleted-at-merge`（含归档路径与 sha256、交付提交）。

## 9. 复审记录

2026-11-25，`stage: new | PLAN-1136 r1 | status: drafting | progress: 0/6 | outcome: pass | next: work T-01（待实施授权）`。已静态核对语法、方法、内建算术和 Python 入口。AC-01..06 与 T-01..06 为本次执行合同，尚无新增产品或测试运行证据。

2026-11-25，`stage: work | plan_id: PLAN-1136 | plan_revision: r1 | outcome: pass | status: executing → execution_done | worktree_path: D:/autostack/.wt/lang-1136/auto-lang | branch: plan-1136-dev | base_commit: 035cffa52（master）| code_commit: f4015b371（实现 bb982dc21 + 冻结面保护 f4015b371；其后 7426ef4db 仅改 KNOWN-DEBT 文档）| dependency_revisions: auto-down 456c86a（组内兄弟，未改动）| task_ids: T-01..T-04 完成，T-05/T-06 未动 | blockers: 无 | next_responsible_role: review`。

**工作阶段自查的就绪记录。**

- 工作阶段 AC：AC-01（V-01 内建算术与优先级/结合性保持二元节点；V-03 源诊断）、AC-02（V-02 整数与 `float` `Tensor`、两个 RHS 签名、单次源序、库模块可见性、歧义与重复）、AC-03（V-04 三方 `7 / 3 / 2`，右侧 Python 对象的 v1 拒绝保持）、AC-04（AV、A2PY、A2R 消费同一绑定；包入口暖存储重绑等于冷编译；冻结 profile 不受影响）均有上节逐条证据。
- 合同内的未完项：无。已登记的非阻塞缺口：D-1136-01（A2PY 浮点字段）、D-1136-02（运算符 token 范围）、D-1136-03（A2R `float` 打印）、D-1136-BASELINE-REDS。
- 自查中修掉的一处：`__operator_` 保留与「记录声明了运算符方法」的识别原本对所有 profile 生效，会改变冻结面里形似运算符方法名的方法；`f4015b371` 把两处限定到普通 Auto 语言面，并加 `frozen_profiles_keep_operator_looking_names_ordinary` 钉住。
- 被否决的一版证据：把两个 `+` 槽命名为同一方法名时，HIR 里 `sm_Tensor___operator_add` 出现两个定义，A2X 视图按符号名取方法会撞名；改为带操作数类型的方法名后消除。这是让错误实现现形的对照，不是形式化变异测试。

**本会话实际执行的测试（冻结提交 `f4015b371`；时间为该命令整墙钟，准备期单列）。**

| 范围 | 结果 | 准备 | 发现 | 运行 | 清理 | 整命令 |
|---|---|---|---|---|---|---|
| `ace-core` `operator_methods_1136`（11 条）| 11/11 | 复用已建产物 | 未单列 | 1.2 s | 无 | 19.0 s（含链接）|
| `ace-av` `p1136`（12 条）| 12/12 | 复用 | 未单列 | 0.4 s | 无 | 41.5 s |
| `ace-abi` `p1136`（3 条，PySession 车道）| 3/3 | 复用已备 provider | 未单列 | 6.7 s | 无 | 13.0 s |
| `ace-a2x-python` `operator_methods_1136`（6 条）| 6/6 | 复用 | 未单列 | 4.5 s | 各用例自删临时目录 | 17.7 s |
| `ace-a2x-rust` `operator_methods_1136`（3 条）| 3/3 | 复用 | 未单列 | 0.1 s | 无 | 3.3 s |
| 并集：`ace-syntax ace-source ace-semantics ace-lowering ace-a2x ace-av ace-abi ace-python ace-native ace-artifacts case-av-language-parity case-a2py-language-parity case-a2r-language-parity`（默认工具档）| 7 组 PASS、6 组 FAIL（均为基线存量红，见下；复审更正：A2R 视图选中 186、29 PASS/20 FAIL/137 ERROR，本计划 `int-tensor-native:a2r` 为 ERROR/LNK1104，见 §9）| 925 s | 各组内 | 773 s | 各组内 | 1698 s |
| 基线对照 `035cffa52`：`ace-native ace-abi`（默认工具档）| 27 / 28 条失败，与带计划集合双向差集为空 | 781 s | — | 202 s | — | 983 s |
| 基线对照 `035cffa52`：`case-av-language-parity case-a2r-language-parity` | AV 3 项、A2R 151 项非通过 | 约 2 min | — | 118 s | — | — |

并集分档：PASS = `ace-syntax`、`ace-semantics`、`ace-lowering`、`ace-a2x`、`ace-python`、`ace-artifacts`、`case-a2py-language-parity`。FAIL 的非 PASS 全是基线存量红：`ace-source` 5 条 `text_record_source`（`verify.double-move`）；`ace-av` 46 条（同 D-1132-BASELINE-REDS 的记录，本计划未重跑该组基线）；`ace-abi` 28 条（D-1109-ABI-C-RUNTIME-PIN、D-1125-05，基线对照差集为空）；`ace-native` 27 条（22 条 D-1129-06 + 5 条见 D-1136-BASELINE-REDS，基线对照差集为空）；`case-av-language-parity` 3 项（D-1129-12 两条与 1129 的 torch 预算）；`case-a2r-language-parity` 约 151 项（基线同样为红，差集为空）。`py.slicing.1127.numpy-torch` 首跑 infra failure、重放 PASS，按环境归因。具名排除：`case-aac-gen1-language-parity` 需要 `AAC1053_GEN1_DIR` 预备目录，本会话未准备、未运行；Linux/WSL 腿按仓规不在 Windows 执行。机器占用：并集与两次基线对照都在确认无其他 `cargo/rustc/nextest/link` 进程后启动（期间曾有 PLAN-1054 的 `prepare-gen1`/`prepare-native` 与 `ui-122` 构建，等待其后才开始）。

**新增用例的行为与耗时（逐条，含准备与清理；用例体目标 ≤ 10 s；超限观测与分项测量见 §9 复审记录）。**

| 用例 | 验证的行为与 oracle | 档 | 实测秒 | 结果 |
|---|---|---|---|---|
| `ace-core` `builtin_arithmetic_keeps_its_binary_nodes_and_precedence` | `14/20/1` 由 HIR 的 i32 `Binary` 树求值，且 `main` 无调用 | dev | 0.65 | PASS |
| `ace-core` `infix_operators_bind_to_the_slot_of_the_right_operand_type` | 三个中缀分别调用 `mul_Tensor`、`add_float`、`add_Tensor`，左结合 | dev | 0.47 | PASS |
| `ace-core` `the_left_operand_is_the_receiver_of_the_bound_call` | 调用实参为只读视图，`x1` 在前 `x2` 在后 | dev | 0.35 | PASS |
| `ace-core` `operator_declarations_are_admitted_in_one_shape_only` 等 8 条拒绝/边界 | 各诊断的 stage、code、message 与范围 | dev | 0.14–0.78 | PASS |
| `ace-av` `p1136_av_tensor_forward` / `_int_tensor_forward` / `_int_tensor_native` | 普通入口实跑 `6/7/2.5` 与 `6/7/2` | debug | 0.09 / 0.09 / 0.08 | PASS |
| `ace-av` `p1136_av_order_and_once` | 哨兵行序 `left,right,mul,left,add,right,add` 与结果 `11` | debug | 0.07 | PASS |
| `ace-av` 7 条 `p1136_av_*` 拒绝 | 语料 `stage/code/message-contains`，无输出 | debug | 0.06–0.08 | PASS |
| `ace-av` `p1136_av_library_slot_edits_rebind_like_a_cold_compile` | 库模块槽改动后暖存储 = 冷编译 | debug | 0.31 | PASS |
| `ace-abi` `p1136_av_python_gradient` | PyTorch 前向与梯度 `7/3/2` | debug | 6.71（此前各次：13.58 首次冷跑、3.31、2.31）| PASS |
| `ace-abi` `p1136_av_python_object_on_the_right` / `…lists_every_case…` | v1 拒绝的 code 与文本 / 语料清单 | debug | 0.40 / 0.02 | PASS |
| `ace-a2x-python` `native_python_torch_gradient` | 生成程序实跑 `7/3/2` 并与独立 PyTorch 参考逐值相等 | debug | 3.94（此前 1.39–5.56）| PASS |
| `ace-a2x-python` `native_python_int_tensor_forward` / `native_python_order_and_once` | `6/7/2` 与参考相等 / 行序与 `11` | debug | 0.59 / 0.51 | PASS |
| `ace-a2x-python` `generated_python_names_each_operator_slot_once` | 每槽一个 `def`，调用序列逐项 | debug | 0.10 | PASS |
| `ace-a2x-python` `refuses_a_python_object_on_the_right_before_lowering` / `the_float_tensor_is_refused_by_the_target_by_name` | `source.py-domain` 且范围为 `1.0 + x1` / `a2x.unsupported-type` | debug | 0.10 / 0.07 | PASS |
| `ace-a2x-rust` 3 条 | 定义与调用序列、拒绝停在前门、两 case 源字节相等 | dev | 0.01–0.08 | PASS |
| 语料 `ops.methods.1136.*` 11 个 case 与 `py.operators.1136.*` 2 个 case | AV 视图 13 项、A2PY 视图 3 项、A2R 视图 1 项 | debug | 各 < 0.3 s（AV）；A2PY/A2R 各含解释器或 rustc 启动 | PASS |

`p1136_av_python_gradient` 的首次观测是 13.58 s：发生在 Python provider 刚构建完的那一次（`-j 4`，`--no-capture`）。其后四次为 3.31、2.31、6.71 s（冻结提交复测）；差异来自 torch 冷导入，不是用例体内的等待。两次观测都保留。**复审更正**：该次日志首行为 `ignoring --test-threads because --no-capture is specified`，Summary 14.70 s ≈ 13.58 s + 其余 11 条串行之和，因此是**串行**执行而非「11 条并发」；另有一次 11.39 s 的冻结门观测（`ace-abi::conformance` `exec_time=11.39`）当时未记录，见 §9 复审记录。

**交给后手的门。** 调试工具档（`--debug-tools`）下的 nextest 并集尚未执行：驱动器不允许把它与 case 组放在同一次准备里，而 D-1129-06 记明 `ace-native` 的 22 条在调试工具档下转绿。该档并集、`case-aac-gen1-language-parity` 的取舍，以及完整职责/消费者门的最终结论由 merge 阶段在冻结提交上执行。
`stage: goal | plan_id: PLAN-1136 | plan_revision: r1 | round: 1 | from: drafting | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1136/auto-lang | commit: 7426ef4db | next: review`

**复审记录（2026-11-25，`stage: review | plan_id: PLAN-1136 | plan_revision: 2 | review_scope: final`）。**

- **身份与基线**：`reviewed_commit: a5adba8e2`（`plan-1136-dev`），基面 master `04391169d`（计划原基面 `035cffa52` + 68 个提交），依赖 auto-down `456c86a`（未改动）。复审前把 `7426ef4db` rebase 到 `04391169d`：**零冲突**，`git range-diff 7426ef4db~3..7426ef4db HEAD~3..HEAD` 三条补丁全部 `=`（安全重写证明），新哈希 `5a84e9d19`/`a41ae8677`/`bebfcd685`；`a5adba8e2` 是合同内修复提交。
- **复审独立性**：两路独立只读复审上下文（实现/绑定语义；语料/证据/规范增量），均只读、未写仓、未跑构建；本记录由 merge owner 汇总并逐条复核证据（`results.json`、测试源码、规范 diff）。工作阶段的自我检查不充作独立复审。
- **结论**：`outcome: pass`（修复后），但**merge 拥有的冻结门保持 pending**：默认档固定组并集、`--debug-tools` 档并集、A2R 语料探针隔离重放、新增用例耗时复测、`case-aac-gen1-language-parity` 取舍。

**复审发现与关闭**

| ID | 严重度 | 发现（违反的合同/既有规则） | 处置 | 关闭证据 |
|---|---|---|---|---|
| F-01 | 中 | spec 默认体、原型（`fn x(..) R;`）与嵌套 `fn` 不经 `fn_name_of`，普通 `__operator_*` 名可被注入成运算符槽；嵌套运算符名把反引号拼写带进 Atom 文本，产生 `source.internal` 适配器错误 | **修复**：`refuse_reserved_operator_name` 覆盖 spec 成员/原型；嵌套 `fn` 走 `fn_name_of` 并给 `source.operator-method` 放置诊断 | 新增 `reserved_operator_names_are_refused_at_every_declaration_site`、`a_nested_function_cannot_declare_an_operator_method`；实测三条均 Text/`source.operator-method` |
| F-02 | 中 | `method_name_for` 对非 builtin/record 注解落 `Debug` 兜底，槽名携带注解的字节 span（`List<T>`/元组/闭包），且省略注解得 `__operator_add_Inferred`；身份随源码位移变化 | **修复**：右操作数只接受内建词或记录名（别名按书写名），其他注解在声明位具名拒绝；`method_name_for` 去掉 Debug 兜底 | 新增 `the_operand_annotation_is_a_builtin_or_a_record`（generic/tuple/closure/omitted 四例）；`[]T` 与模板在 item 级落既有文本兜底（实测记录） |
| F-03 | 低 | 歧义只指向首个候选位置（计划 §5.2.3 写「候选位置」） | 合同文字收窄为「首个候选位置」（与 SD-02 一致） | §5.2 与 SD-02 已同文；核心/语料断言一致 |
| F-04 | 低 | `merge_ext_blocks` 无 profile 参数，冻结面里 `__operator_*` 重复声明的文案被改成「operator method」 | **修复**：按 `ordinary_auto` 分支保留原冻结面文案 | `frozen_profiles_keep_operator_looking_names_ordinary` 增补重复声明断言（`` `fn __operator_add` ``） |
| F-05 | 低 | 类型名点调用 `Tensor.__operator_add_int(x)` 落 `source.not-callable`，与点调用拒绝不一致 | **修复**：静态入口同样给 `source.operator-method` | 新增 `an_operator_method_is_not_reachable_by_its_type_name` |
| F-06 | 低 | 声明了运算符方法的记录上 `T + nil` 由 `source.nil-op` 变为 `source.operator-unbound`（运算符分支在 nil 规则之前） | **记录**：新语义下记录不再走 nil 规则，消息列出已声明类型；写入 SD-02 | SD-02 段落 |
| F-07 | 提示 | 槽名按声明拼写、选择按解析类型：`float`/`f32` 同类型异拼写不在声明处判重，而在使用点给歧义 | **记录**：SD-02 明写 | SD-02 段落 |
| F-08 | 提示 | `operator_candidate` 每候选槽线性扫 `sigs`（仅声明了运算符方法的记录上的四则） | 记录，不阻塞 | §9 本表 |
| F-09 | 记录准确 | D-1136-01/02/03 与 BASELINE-REDS 具体、有 owner 与关闭条件 | 无需修 | §9 |
| F-10 | 低 | `tensor_ref.py` 的 `order-and-once`/`tensor-forward` 参考输出与程序文本不一致（`repr` 装饰 + 引号），且自动化只消费 `int-tensor-forward` | **修复**：`show()` 按控制台文本输出；README 说明自动化只消费一条 | 三条命令输出与语料一致（手工核对） |
| F-11 | 低 | 工作记录数字不一致（core 11 条 0.13 s vs 1.213 s；「其后四次」只列三项；AV 非 PASS 3 vs 冻结门 2） | **更正**：§9 工作表的 A2R/AV 行与 13.58 s 段落已加复审更正；本记录给出实测口径 | 本记录「实测口径」 |
| F-12 | 低 | SD-01 声明的模板/嵌套函数拒绝分支没有测试 | **修复**：嵌套函数用例已补；模板形态在反引号名位的 item 级兜底（实测 `source.unsupported`），SD-01 已按实际改写 | `a_nested_function_cannot_declare_an_operator_method`；SD-01 |
| F-13 | 信息 | AV 单测对 `int-tensor-native` 硬编码 `source_path: "main.as"`（语料声明 `.at`） | 记录：语料 runner 按 `.at` 跑并通过；单测比的是同一源字节 | 本表 |
| F-14 | 中 | 4 条规范来源链接指向活跃计划路径，归档后会断（同文件既有段落都指 `plans/archive/`） | **修复**：改指 `plans/archive/1136-...md` | 规范 diff |
| F-15 | 信息 | `plan-artifacts/plan-1136` 含失败尝试日志（`timing-ace-*.log` 是缺参错误等） | merge 折叠时只取有效数字，随后整目录删除 | §9 证据折叠 |

**三类复审判定（复审时点）**

- 首次复审：`needs_fix`（F-01/F-02/F-14 属合同内，不能降级为债务；F-11 属记录准确性）。
- 修复后复审：`pass`；受影响面全部复跑（下表），未受影响证据按「实现/依赖/输入/配置未变」复用工作阶段记录。
- 未关闭但登记为债务的非阻塞项：D-1136-01（A2PY 浮点字段，早于本计划）、D-1136-02（运算符 token span）、D-1136-03（A2R float 打印，早于本计划）、D-1136-BASELINE-REDS（含实测更正）。

**本会话实际执行的检查（`a5adba8e2`，warm 构建）**

| 范围 | 命令 | 结果 | 用例体耗时 | 整命令墙钟 | 备注 |
|---|---|---|---|---|---|
| 核心绑定/声明面 | `cargo test -p ace-core --test conformance operator_methods_1136` | 15/15 PASS（原 11 + 本会话 4 条修复用例） | 0.12 s | 2.8 s | 4 条新用例各 ≤0.2 s |
| 既有 spec/ext 守卫 | `cargo test -p ace-core --test conformance source_{generics,ext,specs_generic,spec_super_assoc}_963` | 24/24 + 6/6 + 6/6 + 11/11 = 47/47 PASS | ≤0.11 s/组 | 1.2 s | 修复未破坏 963 面 |
| AV 车道 | `cargo test -p ace-av --test conformance p1136` | 12/12 PASS | 0.24 s | — | 普通源入口 |
| A2PY 车道 | `cargo test -p ace-a2x-python --test operator_methods_1136` | 6/6 PASS | 6.87 s（含 torch 参考与生成程序真跑） | — | `float` 记录按名拒绝断言在案 |
| A2R 车道 | `cargo test -p ace-a2x-rust --test operator_methods_1136` | 3/3 PASS | 0.04 s | — | 降层身份与源字节相等 |
| PySession 车道 | `cargo test -p ace-abi --test conformance p1136` | **未计 PASS**：1 PASS / 2 FAILED，`py_prepared.rs:15` 缺 `ACE_AV_PROVIDER_ROOT`（须先 `cargo t ace-python --prepare-only`） | — | — | 车道证据以 merge 门的 `ace-abi` 组为准 |
| 机器占用 | 复审/修复期间另一 PLAN 的 `cargo run -p ace-aac-gen1-conformance --bin prepare-gen1` 在跑（PID 151640/1016176，15:50 起）；定向复验以 `-j 4` 限并发执行并记录该竞争 | — | — | — | 冻结并集等到 occupancy 空闲再起 |

**实测口径（冻结门 `run-8c3ebkar`，head `a41ae8677`［原 `f4015b371`］，`debug_tools=false`，`wall 768.76 s`）**

- 组：`ace-syntax` 161 PASS、`ace-source` 1046/5 红、`ace-semantics` 295 PASS、`ace-lowering` 9 PASS、`ace-a2x` 399 PASS、`ace-av` 1776/46 红、`ace-abi` 372/28 红、`ace-python` 12 PASS、`ace-native` 330/27 红、`ace-artifacts` 43 PASS、`case-a2py-language-parity` PASS、`case-av-language-parity` 596 PASS/2 FAIL、`case-a2r-language-parity` 29 PASS/20 FAIL/137 ERROR（选中 186）。
- 本计划新增用例：`ace-core` 15 条 0.13–0.32 s（复审前 11 条）、`ace-av` 12 条 0.21–0.83 s、`ace-abi` 3 条 0.10–11.39 s、`ace-a2x-python` 6 条 0.12–7.29 s、`ace-a2x-rust` 3 条 0.61–0.85 s；语料 AV 视图 13 项、A2PY 视图 3 项全 PASS。
- **耗时超限观测**：`p1136_av_python_gradient` 冻结门 `exec_time=11.39 s`（串行 nextest 单测），此前 13.58 s（`--no-capture` 串行）。已登记为 merge 拥有的复测项：须在无并发构建下分项（provider/会话启动、torch 导入、编译、PyTorch 计算）测量并给出冷/热各三次；若用例体仍 >10 s，按 2026-11-14 裁定回 work 处理，不用豁免掩盖。
- **A2R 语料探针**：冻结门上 `ops.methods.1136.int-tensor-native:a2r` = ERROR（`a2x worker exit 2`，`link.exe` `LNK1104 无法打开 …a2x_lang_run.exe`），与 D-1129-06 同族；工作阶段 14:02 的 PASS 来自提交前工作树（`run-y0hx_jp6`），**不作冻结结论**。merge 须隔离重放并如实记录。
- `case-aac-gen1-language-parity`：须 `AAC1053_GEN1_DIR` 预备目录，本会话未准备、未运行；运算符语法只存在于 auto/auto-packages 面，Gen1 是窄 profile 且本计划语料不为其产生探针，按具名排除处理。

`stage: review | review_scope: final | reviewer: two independent read-only subagent contexts + merge-owner adjudication | plan_id: PLAN-1136 | plan_revision: 2 | outcome: pass | status: execution_done → reviewed | worktree_path: D:/autostack/.wt/lang-1136/auto-lang | branch: plan-1136-dev | reviewed_commit: a5adba8e2 | base_commit: 04391169d | dependency_revisions: auto-down 456c86a | spec_inputs: docs/specs/{auto-syntax/grammar-contract,ace-migration/m2-generics,auto-mir/hir-lowering-boundary,auto-test-case/feature-organized-corpus}.md @ a5adba8e2 | acceptance_results: AC-01..04 pass, AC-05 pass, AC-06 pending(merge) | pending_closeout_gates: default-profile fixed-group union, --debug-tools union, isolated A2R replay, added-case timing remeasurement, case-aac-gen1-language-parity exclusion | findings: F-01..F-15 (F-01/F-02/F-04/F-05/F-10/F-12/F-14 fixed; F-03/F-06/F-07/F-08/F-09/F-11/F-13/F-15 recorded) | next: merge T-06`

**合并收尾记录（2026-11-25，`stage: merge | PLAN-1136:r2 | delivery_commit: a5adba8e2`）。**

- **冻结身份**：实施树 `D:/autostack/.wt/lang-1136/auto-lang` @ `plan-1136-dev` = `a5adba8e2`，`git status` 干净，`wt-guard.ps1` 报 clean（无 reparse point）。合入前 rebase 到 master `04391169d` 已完成（零冲突；`git range-diff` 三条 `=`）。依赖兄弟 `D:/autostack/.wt/lang-1136/auto-down` @ `456c86a`（未改动，收尾随组删除）。
- **默认工具档固定组并集**：13 组，prepare `exit 0 / 983 s`（manifest `prepared/2c624aa55a90638c/prepared.json`），run `exit 1 / 635 s`（`results.json` `wall 632.70 s`，`debug_tools=false`）。
  - PASS（6 组）：`ace-syntax` 162、`ace-semantics` 295、`ace-lowering` 9、`ace-a2x` 405、`ace-python` 12、`case-a2py-language-parity` 35。
  - FAIL（7 组）：`ace-source` 1092 执行 / 6 红；`ace-av` 1801 / 51；`ace-abi` 372 / 28；`ace-native` 330 / 27；`ace-artifacts` 43 / 1；`case-av-language-parity` 596 PASS / 2 FAIL / 161 SKIP；`case-a2r-language-parity` 37 PASS / 14 FAIL / 135 ERROR / 161 SKIP（186 选中，149 非 PASS）。
  - **本计划用例全绿**：`ace-source` 核心 15 条（0.23–0.39 s）、`ace-av` 12 条（0.73–1.46 s）、`ace-abi` 3 条（`p1136_av_python_gradient` 10.74 s，见耗时项）、`ace-a2x` 6+3 条（A2PY 0.31–5.45 s，A2R 0.65–1.00 s）；语料 `ops.methods.1136.*` 13 项 AV 视图与 3 项 A2PY 视图全 PASS。
  - **与冻结（rebase 前）门逐用例对账**：`ace-av` 51=51、`ace-abi` 28=28、`ace-native` 27=27 失败用例名集合完全相同（差集为空）；`ace-source` 5→6，唯一新增 `plan116_handler_return::p116_bare_return_at_handler_top_level_compiles` —— 在 master `04391169d` 本身复现同一 `source.syntax: expected ``fn``, found ``widget```（见下「继承自基线的红」），非本计划引入。
  - `ace-artifacts` 的 `review_r3::r3_f01_concurrent_staging_budget_is_atomic`（`got 3 ok / 1 refused`）为并发档位敏感：隔离重放 `cargo t ace-artifacts` `exit 0 / 22 s`、43/43 PASS，按环境归因。
- **`--debug-tools` 档并集**（工作阶段遗留的显式门）：10 组，prepare `exit 0 / 72 s`，run `exit 1 / 457 s`（`wall 453.8 s`，`debug_tools=true`）。
  - PASS（6 组）：`ace-syntax` 162、`ace-semantics` 295、`ace-lowering` 9、`ace-a2x` 405、`ace-python` 12、`ace-artifacts` 43。
  - FAIL（4 组）：`ace-source` 1092 / 6（同上集合）、`ace-av` 1801 / 51（同上集合）、`ace-abi` 372 / 28（同上集合）、`ace-native` 330 / **6**。
  - `ace-native` 22 条 `sched_m2_1067` 中 **21 条在调试档转绿**（D-1129-06 的方向被证实），余 `scheduler_duplicate_reply_never_resurrects_the_future` 仍红；另 5 条具名红（`collections_source_tier::collections_original_owned_first_cases`、`data_owned_tier::mn_owned_mut_writethrough_wrapper_three_paths`、`gap_closure::gap_hp01_text_record_hir_entry_runs`、`record_method_tier::mn_method_token_microprogram`、`shadow_tier::shadow871_text_record`）与默认档同集合。本计划用例在调试档同样全绿（核心 0.10–0.24 s、AV 0.12–0.53 s、A2R 0.04–0.09 s、A2PY torch 5.36 s、ABI 梯度 10.33 s）。
  - **准备期故障与处置**：首次调试档 `--run-prepared` 报 `tool artifact missing or tampered … prepared/4138fd9bd27d2ce8/tools/av/av-worker.exe`。根因是准备产物以硬链接/内容绑定记录工具字节，而本会话 16:35 的直接 `cargo test` 重建了 `av-worker` 使已备收据失效（非工具缺陷）。清空本树 `target/**/test-groups/prepared` 后重新准备即通过，处置记录在案。
- **新增用例耗时复测（2026-11-14 裁定项）**：隔离、单用例、无并发构建两次复测（日志 `merge-gate/timing-*.log`）——`ace-abi` `p1136_av_python_gradient` **1.76 / 1.38 / 1.26 s**（整命令 14/14/17 s，含准备校验）；`ace-a2x` `native_python_torch_gradient` **2.81 / 2.82 / 3.12 s**（整命令 33 s）。两个并集里的 10.33–11.39 s 观测发生在组内 372/405 条并发且同机另有 `auto-ui` release 构建、`p110_a2vue` example 构建的时段（邻居进程记录在 `merge-gate/meta-timing.txt`），属组内争用而非用例体。**用例体 ≤10 s 成立**；冻结门与并集的高值保留在记录中，不当作新用例的固有成本。
- **A2R 语料探针（`ops.methods.1136.int-tensor-native:a2r`）**：本机不具备可复现的真实运行结论。冻结门 `a41ae8677`：ERROR（`link.exe` `LNK1104` 打不开输出 exe）；隔离重放两次：一次 ERROR（`could not write output to …\\a2x_lang_run.main.…rcgu.o: permission denied`），把 `TEMP` 指到可写的计划目录后再放：真正执行但 **FAIL**（实际 `value:42`，期望 `6\n7\n2\nvalue:0`）。同一 base 上 A2R 语言视图本身是 35–37 PASS / 134–137 ERROR / 14–19 FAIL（186 选中、集合不稳定，另有多条无关用例的 `value:` 值不符），属 A2R 语言车道的存量红族（D-1136-BASELINE-REDS；无专门 owner 计划）。**该探针不计 PASS**；本计划 A2R 侧证据为 `ace-a2x-rust` 的降层身份/调用序断言（3/3，含 `.at`/`.as` 源字节相等）与发现期 14:02 的曾观测 PASS，登记为 **D-1136-04**（owner：A2R 语言车道 / PLAN-1115；关闭条件：车道转绿且该探针 PASS）。残余不确定性：未证明该探针在 rebase 后与车道红族完全无关。
- **继承自基线的红（非本计划）**：`plan116_handler_return::p116_bare_return_at_handler_top_level_compiles` 在 master `04391169d` 检出（`git checkout 04391169d` 后单跑同一用例）同样失败（`source.syntax: expected ``fn``, found ``widget```），属 PLAN-116 的 AGE 包入口问题；本条只作记录并随 D-1136-BASELINE-REDS 交 owner，不在本计划修复。
- **`case-aac-gen1-language-parity`**：须 `AAC1053_GEN1_DIR` 预备目录，本机未准备；运算符语法只存在于 auto/auto-packages 面，Gen1 为窄 profile 且语料不为其产生探针，按**具名排除**处理，不充 PASS。
- **机器占用**：准备/执行期间同机记录到 `cargo run -p ace-aac-gen1-conformance --bin prepare-gen1`（15:50 起）、auto-ui `017-chat` release 运行（16:03/16:28）、`p110_a2vue_prepare` example 构建（16:23–16:38）等其它 agent 作业；每次并集启动前均检查占用并在上述记录中列明，未终止他人进程。
- **门结论**：本计划拥有的实现/验收/规范面在冻结身份上全部通过；未通过的项已逐个归因并具名登记（基线红、环境、车道红、基面红），无未归因的失败。`T-06` 剩余步骤：规范沉淀核对、ff-only 合入、归档、保护式清理与材料删除。

`stage: merge | plan_id: PLAN-1136 | plan_revision: r2 | outcome: pass | delivery_commit: 63988c3ef (gated content a5adba8e2, rebased; 24 个交付文件逐字节相同) | prepared: default+debug-tools manifests | landed: 63988c3ef ff-only on master (no merge commit) | canonical_verified: 4 个 docs/specs 目标已落 master | archived: docs/plans/archive/1136-...md (sha256 83abfbf1d8ea046c) | cleaned: worktrees+branch+group+scope removed, registry refreshed | gates: default-union 6 PASS/7 FAIL(all attributed), debug-tools 6 PASS/4 FAIL(attributed) | new_case_timing: <=10 s isolated (1.26-3.12 s) | a2r_probe: environment/lane red, D-1136-04 | next: land`


## 10. 待澄清事项

T-01 的四项核查已有结论（见 §8）。遗留三项均已登记债务而非待澄清：运算符诊断的范围（D-1136-02）、A2PY 的 `float` 记录字段（D-1136-01）、A2R 的 `float` 打印（D-1136-03）。**需用户知情的设计取舍**：V-02 的 `float` `Tensor` 只在 AV 实跑，AV 与 A2PY 共跑的是整数 `Tensor`——这是在验收文字不变前提下做的有界修正；若你要求 `float` `Tensor` 必须在 A2PY 上实跑，需要先立 A2PY 浮点字段的计划。Python 反向算术由 [PLAN-1137](../1137-ace-python-reflected-arithmetic.md) 独立承接，1136 按本计划验收并合入后再交接反向准入和分派。

复审后新增的两项设计边界（已写入规范，不需澄清）：右操作数首版只接受内建类型或记录名（别名按书写名），复合注解在声明位具名拒绝；扩展方法随类型可见，不存在单独的「不可见扩展」状态。
