---
plan_id: PLAN-1137
status: archived
feature_name: ACE Python 反向算术与双端分派
author: [codex]
created_at: 2026-11-25
updated_at: 2026-11-25
plan_revision: 1
depends_on: [PLAN-1136, PLAN-1110, PLAN-1129, PLAN-1133]
supersedes_spec_components:
  - docs/specs/auto-av/python-interop.md
  - docs/specs/auto-a2x/python-ecosystem-integration.md
  - docs/specs/auto-test-case/feature-organized-corpus.md
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-a2x, auto-test-case, ace-migration]
current_step: 6
total_steps: 6
---

# [PLAN-1137] ACE Python 反向算术与双端分派

## 0. 变更摘要

2026-11-25，用户要求为 ACE Python 对象的反向算术单独立项。扩展二元 `+ - * /` 对右侧 Python 对象的受检准入，并将正向、反向和 `NotImplemented` 仲裁交给真实 Python 数值协议。减法和除法验真实左右顺序与求值次数。同一份 Auto 源在 AV/A2PY 与独立手写 Python 对照。交接见 [Design 58 §12.1](../../design/58-python-standard-syntax-interop.md#121-python-反向算术)。

## 1. 目标

- 两侧至少有一个受检 Python 对象的现有四种二元算术，在已交可封送值域内保持 Python 原生分派。覆盖右侧 Python 对象、两侧不同类、同类型、真实子类反向优先，以及 `NotImplemented` 的回退与最终 `TypeError`。
- 源码左值和右值按源码顺序各求值一次。减法和除法保原数学方向、实际方法选择和异常位置。异常捕获与未捕获沿 1110 合同。
- Auto 原生内建和 1136 的扩展方法保持各自准入。新增行为限于 Python 运算域。比较、逻辑、`//`、`%`、`**`、`@`、复合赋值、扩大可传值类型及手写 dunder 调用合同各按原范围。

## 2. 架构方案

ACE 共享运算绑定 → 受检 Python 二元操作事实保留操作种类、左值和右值身份与源范围 → AV 按源序送两值到 CPython 数值协议，A2PY 发射原生中缀协议 → 结果沿现有 Python 对象引用和显式转换，失败沿 1110/AV 实际 Python 错误观测。运行时决策包含子类、覆盖与 `NotImplemented`，共享前端只负责识别 Python 运算域及编排参数。

## 3. 技术栈

ACE 共享 `resolve` / `PyOpFact`、967 Python FFI 路径、`p967.frame/2` 受检值、Rust/PyO3 与 CPython 数值 C API、A2PY 原生 helper、AutoDown TestCase。以现有 Windows x64、CPython 3.14.2、PyTorch CPU 和已声明解释器为验证起点，T-01 冻结实际版本与准备方式。

## 4. 需求分析与背景调查

计划稿阶段的授权是 auto-lang 的计划、设计及路线文档，稿面基线 `7d197e667ccb`。2026-11-25 用户以
`/goal 完成计划1137` 授权整条链（工作树内实施、独立复审、有界修复、合入），实施基线为主检出
`master@3cca8d352`（1136 已于 `5798a4c21` 归档）。计划材料目录 `D:/autostack/plan-artifacts/plan-1137/`。
从 [Specs 总览](../../specs/overview.md) 进入相关模块。

**冻结环境**：Windows x64，CPython 3.14.2，torch 2.14.0+cpu（用户 site），rustc 1.98.0；
`PYO3_PYTHON=C:\Python314\python.exe`，`A2PY_PYTHON=D:\autostack\.tools\a2py-py314-numpy\Scripts\python.exe`。

| 来源 | 已核对事实与职责 |
|---|---|
| [PLAN-1136](1136-ace-arithmetic-operator-overloads.md)、[Design 58 §12](../../design/58-python-standard-syntax-interop.md#12-共享前端的算术操作符绑定) | 1136 仍为草案，V-04 用右侧 Python 对象的当前具名拒绝保护其回归边界。1136 可独立交付。1137 自 1136 正式合入后接手这一项，新增右侧准入，保留 1136 的 PyTorch 梯度和 Auto 重载正例。方向单向，没有 1136 对 1137 的依赖。 |
| [共享 resolve](../../../experimental/ace/crates/core/src/source/resolve.rs)、[受检操作事实](../../../experimental/ace/crates/core/src/py_ops.rs) | 当前允许左侧 Python 对象，右侧单独为 Python 对象报 `source.py-domain`。`BinOp` 以 `Receiver` 和首个位置参数表达左右。发现右对象后，不能把它用作实际左值或先求值。 |
| [AV provider](../../../experimental/ace/crates/foreign-contract/py/py_bridge_provider.rs)、[中立声明](../../../experimental/ace/crates/foreign-contract/src/py_ops.rs)、[A2PY lowering](../../../experimental/ace/crates/a2x-python/src/lower.rs)、[A2PY helper](../../../experimental/ace/crates/a2x-python/src/runtime.rs) | AV `py.binop.v1` 对左句柄直接找 dunder，可能将 `NotImplemented` 当结果持有。A2PY 已使用原生中缀，但共享准入仍拒右侧单独 Python 对象。需要同时核共享事实和 AV 执行。 |
| [PLAN-1110](1110-ace-a2py-python-exception-mapping.md)、[PLAN-1129](1129-ace-python-runtime-float-arguments.md)、[PLAN-1133](1133-av-python-mixed-program-compatibility.md)、[M2 构建规范](../../specs/ace-migration/m2-build.md) | 1110 提供原异常类和原始位置观测，1129 提供有类型的浮点线路，1133 验收混合程序和值域。967/978 对接口能力、工件选取和缓存失效的基础规则由本计划消费。 |
| [Python 数据模型](https://docs.python.org/3.14/reference/datamodel.html#emulating-numeric-types)、[CPython 数值协议](https://docs.python.org/3.14/c-api/number.html) | 运算符调用可从正向转反向，右操作数的真实子类提供不同反向实现时可先试其实现。同类型不进行反射重试。CPython `PyNumber_*` 对应原生运算表达式。 |

## 5. 详细设计

### 5.1 共享准入与顺序

在 1136 的共享绑定接缝识别任一侧受检 Python 对象，依现有帧合同验证另一侧值。两侧均为非 Python 值时，保原内建、Auto 扩展或既有诊断。数值、文本、布尔及其他值沿当前 Python 封送范围入选，新增的判别条件为对象可在任一侧。运行时 `int/f32/f64` 必验，保持 1129 的实际舍入与类型身份。

保留 `lhs`、`rhs` 和各自表达式范围。执行从左到右各求值一次，左值失败则右值不启动。左右同时成功后才进入一次 Python 运算。即便右值是唯一对象，线路也必须保原左值先于右值。前端不得以变换减法、除法或交换参数来表达反向调用。结果继续作为 Python 对象，Auto 可显式提取标量。

### 5.2 AV、A2PY 和版本边界

- AV 使用 CPython 数值协议或经核验的 PyO3 封装，以原顺序给 `PyNumber_Add/Subtract/Multiply/TrueDivide`。由解释器处理 `__add__/__radd__` 等类型槽。若所有候选拒绝，由 Python 产生 `TypeError`。方法抛错直接沿实际错误路径，只有解释器认定的 `NotImplemented` 或缺方法才触发对应回退。
- A2PY 从受检事实发射相同的 `lhs op rhs`，保 `a2x_py_op` 位置和异常包装。候选事实显式标左右槽。AV 优先评估将两个值按原顺序作为位置槽、receiver 使用静态空占位的方案，已有 `p967.frame/2` 类型值可复用。T-01 冻结实际字段或等价表示，核对左右 ABI 角色及 A2PY 中的表达式身份。
- 新语义与旧左对象直调用存在可观察差异。T-01 固定显式版本或能力身份、工件组合和失配诊断，优先评估新增版本化运算入口并保留旧工件所用入口。不能将新帧或语义静默交给旧 provider。复用 967 的声明/生成和 978 的选择、缓存，核 `RuntimeCompatibility`、provider pin 及实际 helper/位置事实变更。
- 由当前会话持有和释放操作数、返回值及临时引用。`NotImplemented` 由 Python 内部消费，未实现的运算不得把它当作成功结果。失败按 1110 核原类、`python.N` 分类、原 Auto 逻辑路径和失败表达式半开 UTF-8 字节范围，嵌套操作先失败时保实际失败位置。

### 5.3 与 PLAN-1136 的交接

1136 的实现、复审、合入和原工件验收可独立完成。1137 的 T-01 从其正式合入基线开始。若 1136 把右侧拒绝保留为现行测试，1137 在确认原测试有效后将其转成同输入的反向成功见证，保留旧归档证据和 1136 的其他兼容断言。新能力验收由本计划承担。

### 规范增量

| ID | 动作 | 目标 | 拟沉淀规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/python-interop.md` | 双侧准入、真实数值协议、顺序、错误、AV 接口能力和旧工件范围 | AC-01/02/04 |
| SD-02 | modify | `docs/specs/auto-a2x/python-ecosystem-integration.md` | 共享操作事实、Python 分派矩阵、实际运行以及三方异常/范围 | AC-01..04 |
| SD-03 | modify | `docs/specs/auto-test-case/feature-organized-corpus.md` | 登记新同源语料、独立参考与运行环境 | AC-03/04 |

## 6. 测试设计

拟新增 `crates/auto-lang/test/cases/language/script/python-reflected-arithmetic.case.ad`。每个 Case 只有一份 Auto 作者源，AV 普通源码执行与 A2PY `run-py` 核同一源 SHA256、逻辑路径与实际执行。另用手写原生 Python 通过中缀运算独立对照固定值、方法事件和原类。派发用确定性 Python 辅助模块提供小型类及事件记录，双方与参考选同一份已声明模块。T-01 核 AV 装配可导入路径和 A2PY `-I -B` 下的依赖准备，模块缺失按具名准入/未执行记录。

| 验证 | 输入与区分力 | 可观察结果 | 关联 |
|---|---|---|---|
| V-01 实际 PyTorch 运算 | Auto 左 `8.0`、PyTorch 右 `tensor(2.0)`，同时验相反方向。再以运行时 `int`、`f32`、`f64` 值覆盖同一入口。 | `8.0 - t = 6.0`、`t - 8.0 = -6.0`、`8.0 / t = 4.0`、`t / 8.0 = 0.25`。加乘得 `10.0/16.0`。逐值与独立 Python 和固定预期对照。换序、把真除法改为整除或把值换成失效的临时句柄应失败。 | AC-01/03 |
| V-02 真实分派 | 不相关类型的正向成功、正向返回 `NotImplemented`、右真实子类覆盖反向且成功、子类反向先拒再落左正向。同类型仅定义正向拒绝和一个能成功的反向法。四种运算均覆盖，至少减法和除法逐项验优先级。 | 核实际方法事件顺序和带方向的返回值。左成功时无反向事件。左拒绝后右接手。子类覆盖先执行反向，拒绝后才执行左方法且无二次反射。相同类型不调用反向并由 Python 报 `TypeError`。 | AC-02/03 |
| V-03 异常及位置 | 两边都给 `NotImplemented`、方法实际抛 `ValueError`、嵌套左表达式先失败。Auto 捕获与未捕获分别使用同源 Case，另设 UTF-8 前缀位移。 | 拒绝回退穷尽时原 `TypeError` / `python.3`，方法实际失败为 `ValueError` / `python.5` 且无反射重试。各核捕获次数、续行标记或失败终态及 A2PY 非零、原路径与最内真实失败范围。位移后的旧位置必须使检查失败。 | AC-02/03 |
| V-04 单次求值 | Auto 数值函数输出左标记，右侧 Python 创建函数输出右标记，运算方法输出第三标记。再用两侧 Python 对象和左失败对照。减法、除法各验。 | 真运行观察严格为左→右→方法，各一次。左失败时无右和运算方法事件；保持实际失败类别与位置。纯数值和 Auto 自定义 `Tensor` 正例、1136 梯度 `7.0/3.0/2.0` 回归。 | AC-01/03/04 |
| V-05 兼容与负控 | 新工件消费对应 provider，旧工件按冻结兼容合同核对，调换 provider 能力、位置或源身份，检查准备/复用路径。 | 不匹配明确失败，新旧缓存按实际依赖失效，旧签名不意外接受新帧。调换左右或跳过现有语义会使三方验收失败。核对成功/失败后的可续用和资源释放。 | AC-04 |

实际入口使用 `case-av-language-parity` 与 `case-a2py-language-parity`。候选完整固定组为 `ace-source ace-semantics ace-lowering ace-python ace-abi ace-a2x ace-adapters case-av-language-parity case-a2py-language-parity`，T-01 按真实工程变更补 `ace-m2-build` 及必要消费者组。Windows 依仓规具名排除 Linux/WSL 腿。缺环境、未执行及发射成功都不满足真运行验收。

## 7. 验收标准

- [x] AC-01（owner_stage=work）V-01/V-04 证明任一侧 Python 对象受检准入，减除方向和左右一次求值真实保持。
- [x] AC-02（owner_stage=work）V-02/V-03 的原生分派顺序、`NotImplemented` 和真实异常类在 AV/A2PY 与原生 Python 一致。双端异常诊断分别核对同一份 Auto 源码的位置。
- [x] AC-03（owner_stage=work）同源成功与失败可复跑，固定期望、原生 Python 对照、运行身份和反控均可区分错误实现。
- [x] AC-04（owner_stage=work）V-04/V-05 验证 1136 的其余正例及原语义、资源、准确版本和缓存合同。1136 的阶段已可独立完成。
- [x] AC-05（owner_stage=review）独立核 AC-01..04、真实解释器的分派、接口选择和规范增量。
- [x] AC-06（owner_stage=merge）冻结职责与消费者门，沉淀规范、合入、归档及按仓规清理。

## 8. 执行步骤

有原生 TODO 时登记本节任务。实施工作树为 `D:/autostack/.wt/lang-1137/auto-lang`，分支 `plan-1137-dev`。第一项为获准实施且 1136 合入后的 T-01。

- [x] T-01 冻结协议与真实入口
  - owner_stage: work。前置 1136 正式合入。核 §4 的事实生产者、provider 与 A2PY 消费者。冻结两值线路、能力身份、已有 1136 拒例向新验收迁移方式、夹具导入和实跑命令。关联 AC-01..04。
  - 证据（**冻结结论**）。
    - **版本化入口**：不新增 provider 操作，`py_binop` 的帧注解由 `p967.frame/2` 升为新的线路版本
      `p967.frame/3`（中立契约 `PY_FRAME_V3`，内容版本 `p1107-py-ops-v3`）。`/3` 的值词表同 `/2`
      （`d`/`f` typed 浮点、文本恒为文本），但**没有接收者**：`r n 0`、`p 2`（位置 0 是左值、
      位置 1 是右值）、`k 1`（`op`）。两侧都可以是 Python 对象，所以帧不能指名接收者。
    - **能力身份与失配诊断**：帧注解是 provider manifest 内容、属于接口身份。按旧注解（`/2`）描述的
      provider 与现 provider 的 `content_version` 不同；持旧身份的 `py_binop` 声明派发 `/3` 帧时具名
      `foreign.signature`，`callee_count` 不变、不到达 Python（`p1137_v05_the_protocol_frame_is_part_of_the_interface_identity`）。
      帧头不在已准入版本内时，AV 准入与 shim 解码器具名 `bad magic/version header`——旧准入与旧
      解码器就是不含 `/3` 头的同一实现，现行实现对 `/4` 的同名拒绝即其行为
      （`an_unknown_wire_version_is_rejected_before_its_body`、`typed_tags_never_ride_a_version_one_frame`）；
      声明里的未知注解是 `rust-import.frame`（`v_int_1026_named_domain_rejections`）。
    - **旧工件入口保留**：现 provider 的 `py_binop` 按帧版本分支，`/1`、`/2` 帧保留原左对象 dunder
      直调（含把 `NotImplemented` 当结果持有），只有 `/3` 走数值协议
      （`p1137_v05_the_retired_frames_keep_the_dunder_entry_and_v3_is_the_protocol`：同一对操作数
      `True + 1.0`，`/1`、`/2` 帧得到 `NotImplemented`，`/3` 帧得到 `2.0`）。
    - **1136 拒例迁移**：`python-operators.case.ad` 的 `python-object-on-the-right` 作者源一字未改
      （`var r = 1.0 + x1`），探针由 resolve 阶段 `source.py-domain` 拒绝改为成功输出 `3`（AV 与
      A2PY 两条探针）。1136 的两个拒绝测试转为成功见证，其余断言（`gradient`、整数 `Tensor`、A2R
      同源、七个扩展方法拒绝）未动。独立参考 `python-1136/right_ref.py`。
    - **夹具导入**：AV 的内嵌解释器生命周期长于会话、可能已被更早的测试初始化，所以不依赖启动环境
      变量；lane 测试在同一会话上先运行一条 `use.py sys: path` 程序把夹具目录追加到 `sys.path`。
      A2PY 生成程序以 `-I -B` 运行，`PYTHONPATH` 不生效，lane 测试把 `pyops_1137.py` 复制到生成入口旁
      （运行时已把入口目录放进 `sys.path`）。
    - **语料运行器的边界（具名未执行）**：AV 运行器按「存在可运行的 AV 探针」选 case，而不是按标签；
      两个语料运行器都无法把夹具模块放进导入路径。因此 15 个分派用例的 `### Probe av` 带语料检查级
      `#ignore`，`case-av-language-parity` 把它们记为 **SKIP**（跳过文案由语料固定为 AV 阶段议题
      `AV-ONLY-1078-1096`，真实原因写在文件头与夹具 README）；检查与 oracle 保持声明。torch 两例
      由两条运行器运行。`error-type` 只属于 A2PY 探针：首版把它写进 AV 探针，使整套语料清单加载失败，
      由预构建的清单检查抓出并在 `cfa7422f2` 修正。
- [x] T-02 接通双侧事实和 CPython 分派
  - owner_stage: work。前置 T-01。共享绑定记录左右语义与各自范围。AV 用真实数值协议，A2PY 消费同一左右事实，保运行错误和原生值/调用兼容。关联 AC-01/02/04。
  - 证据。提交 `602b60f85`。
    - **共享绑定**（`core/src/source/resolve.rs`）：新增 `py_binop`，任一操作数是 Python 对象的
      `+ - * /` 都走它，帧为 `/3`，事实保持 1107 的角色——`Receiver` 是左操作数、`Positional(0)` 是
      右操作数，不论值类。只在右侧出现对象的分支放在 PLAN-1139 的 `nil`/动态类型守卫之后、其余 Auto
      运算改写（文本查找下标、内建运算符、1136 扩展方法）之前，所以文本左操作数保持为文本；两侧都
      不是对象时绑定与原先相同。其余运算符对 Python 对象仍是具名 `source.py-domain`，原「只在左侧
      受检」的拒例文案删除。操作数各由 `py_frame_val` 编码一次，左先于右；没有交换、没有把减法或
      除法改写成反向调用。
    - **线路**：中立契约（`foreign-contract/src/py_ops.rs`）、AV 校验器（`av-core/src/foreign_exec.rs`，
      `FRAME_HEADERS` 三个版本，typed 浮点的两处版本判断放宽到 `>= 2`）、生成 shim 解码器
      （`auto-bindgen/src/frame_shim_prelude.rs`）与共享样本表（`frame_wire_samples.rs`）同步接通
      `/3`，两个实现仍对同一张表受测。
    - **provider**（`foreign-contract/py/py_bridge_provider.rs`）：`/3` 帧交给 CPython 数值协议
      `PyNumber_Add/Subtract/Multiply/TrueDivide`，按原顺序、不反转；NULL 返回即有待处理异常，原样
      恢复（方法自身的异常或解释器最终的 `TypeError`）。操作数引用由本次调用持有并释放，均不占
      token，只有结果被登记。帧带接收者、位置参数不是两个、操作字越界是类 20 的域拒绝；失效 token
      是类 9；都不登记任何值，会话可续用。pyo3 0.29 没有 `types::number` 模块，改用 C API。
    - **A2PY**（`a2x-python/src/lower.rs` 未改）：目标从同一条事实发射
      `a2x_py_op(<start>, <end>, a2x_py_binop, "<op>", lhs, rhs)`，携带运算自身的源码字节范围；
      不发射 dunder 名，不解码 AV 线路文本（`the_fact_names_both_slots_and_the_lowering_is_the_native_infix`）。
- [x] T-03 交付同源样例和原生参考
  - owner_stage: work。前置 T-02。落 V-01..04 的作者源、独立 Python 参考及确定性类夹具，核实际行为与失败位置，验证原计划保留项。关联 AC-01/02/03。
  - 证据。
    - **语料** `crates/auto-lang/test/cases/language/script/python-reflected-arithmetic.case.ad`，十七个
      Case，已登记进 `language.suite.ad`。torch 两例（`torch-both-sides`、`torch-runtime-left-values`）
      带 `av-language-parity` 与两条探针；十五个分派用例的探针 oracle 是 lane 中立的。
    - **夹具** `ace-m2/python-1137/pyops_1137.py`：`Left`（只有正向）、`Right`（正向拒绝、反向成功）、
      `Sub(Right)`（覆盖全部反向方法）、`Same`（正向拒绝、反向可成功）、`Base`/`Kid(Base)`（子类反向
      覆盖但拒绝）、`Boom`（正向抛 `ValueError`）、`make`（创建即事件）。正向方法用一条算术规则从
      自身值作答，反向孪生方法用另一条，所以结果本身就指认了运行的方法。
    - **独立参考**（手写原生 Python，不读编译器输出）：`reflected_ref.py`（分派矩阵，每个 case 是
      同样的对象与同样顺序的中缀表达式）与 `torch_ref.py`。在声明的 A2PY 解释器上直接运行，逐行
      与两条 lane 的实测一致。
    - **三方对照**（同一份作者源，A2PY 侧以 SHA-256 钉住十七个源）：
      - V-01：`8.0 - t = 6`、`t - 8.0 = -6`、`8.0 / t = 4`、`t / 8.0 = 0.25`、`8.0 + t = 10`、
        `8.0 * t = 16`；运行时 `int`/`f32`/`f64` 左值 `6`、`4`、`16`。AV、A2PY、参考一致。
      - V-02：`Left(5) op Right(7)` 只有 `L.*` 事件；`Same(5) op Right(7)` 是 `E.*?` 后接 `R.r*`
        （207、-193、21、1.75）；`Right(5) op Sub(7)` 只有 `S.r*`（307、-293、35、0.875）；
        `Base(5) op Kid(7)` 是 `K.*?` 后接 `B.*`、没有第二次反射（15、-5、35、0.15625）；
        `Same(5) - Same(7)` 不反射，`TypeError`。四种运算符全覆盖。
      - V-03：`Same(5) - Left(7)` 回退穷尽 → `TypeError`/`python.3`；`Boom(5) - Left(7)` →
        `ValueError`/`python.5` 且无反射；嵌套左表达式先失败时报告内层 `Same(5) - Same(7)`。
        未捕获的范围两端相同：`93..98`、`99..104`、`97..114`；位移用例（非 ASCII 首行）
        `170..175`，位移前的范围使检查失败。已捕获的 `handled` 恒为 1。
      - V-04：`make("left",5) - make("right",7)` 与 `/` 的事件严格是
        `make:left make:right L.*`；左失败时没有 `make:right` 也没有外层运算事件。
      - 一处 oracle 修正：`runtime-left-values` 的事件是 `R.rsub R.rdiv R.rmul`——Auto 标量在左侧没有
        Python 正向方法，解释器直接调右对象的反向方法。这是 Python 的原生行为，参考与两端一致。
- [x] T-04 验证工件和受影响消费者
  - owner_stage: work。前置 T-02/03。关闭 V-05，补真实准备/模式失配和冷暖缓存，记录适用固定组及下游回归。关联 AC-04。
  - 证据。
    - **V-05**：接口身份、旧帧入口保留、畸形 `/3` 帧与失效 token、会话续用见 T-01/T-02 的三个
      `p1137_v05_*` 用例。缓存与准备：provider 源、shim 摘要与 rustc 身份进入已准备闭包的戳记，
      provider 源变更后旧闭包具名 `foreign.prepared`（机制由 1129 的
      `p1129_v04_a_stale_prepared_closure_is_rejected_by_name` 与
      `p1026_python_prepared_only_loader_requires_descriptor_1127` 覆盖，本次未改）；中立契约内容
      版本随注解换代（`p1107-py-ops-v3`）。未另造旧 provider 二进制做「`/3` 帧到达旧 provider」的
      实测，依据是身份查找先于派发（上条具名拒绝用例）与解码器对未知帧头的具名拒绝。
    - **变异对照**（每次施加后跑受影响 lane 测试，再还原并确认规范形态）：

      | 变异 | 结果 |
      |---|---|
      | M1 provider 把减法、真除法的两槽换序 | AV 4/11 红：分派矩阵、已捕获、未捕获、torch；其余 7 项保持绿 |
      | M2 `/3` 帧退回左对象 dunder 直调 | AV 6/11 红：另含 1136 的 `1.0 + x1` 见证与旧帧/新帧区分用例 |
      | M3 A2PY lowering 换序发射两个操作数 | A2PY 5/5 红 |

      未受变异影响的用例保持绿，说明红来自变异而非连带崩坏。首次施加 M1/M2 时配置文件名打错、
      测试未运行，修正后重跑得到上表。
    - **冻结并集**（`cfa7422f2`，十三组；预构建冷编译约 24 分钟，运行 9m20s）：

      | 固定组 | 结果 |
      |---|---|
      | `auto-bindgen` | PASS，18 执行 |
      | `ace-foreign-contract` | PASS，59 执行 |
      | `ace-av` | PASS，1812 执行 |
      | `ace-source` | PASS，1092 执行 |
      | `ace-semantics` / `ace-lowering` | PASS，295 / 9 执行 |
      | `ace-abi` | FAIL，380 执行、28 红＝已知基线 28 条（D-1109-ABI-C-RUNTIME-PIN 族 25、D-1125-05 的 3），与 PLAN-1136 归档记录逐条同名 |
      | `ace-python` | PASS，12 执行 |
      | `ace-a2x` | PASS，410 执行 |
      | `ace-adapters` | FAIL，97 执行、1 红＝`source_parent_oracle_failure_rejudges…`（PLAN-1110 归档已记 master 同红） |
      | `ace-m2-build` | PASS，50 执行 |
      | `case-a2py-language-parity` | PASS，38 执行（含本计划 torch 两例与 1136 迁移用例） |
      | `case-av-language-parity` | 见下 |

      本计划相对基线零新增红。首轮并集（登记语料之前）另有 `ace-av` 的
      `kv_zip_1064::v03…`（D-1037-02）与 `ace-abi` 的 `abi_worker_concurrent_gc_same_store`
      （隔离重放 PASS 4.73 s，全并集负载下的瞬时红，PLAN-1123 已记同类）两红，冻结轮均绿。
    - **`case-av-language-parity`**：`c99a07b3b` 上 595 PASS / 176 SKIP / 225 NOT_RUN（未选目标）。
      SKIP 含本计划 15 个分派用例（具名）。ERROR 5 条全部是 torch 导入超出 2 秒墙钟预算：
      `py.reflected.1137.torch-*` 两例、1136 的 `python-object-on-the-right`，以及既有的
      `py.float-args.1129.torch-lr-computed`、`py.slicing.1127.numpy-torch`。在 `cfa7422f2` 的并集里
      本计划两例是 PASS（3016、2903 ms），1136 那例是 ERROR；首轮并集里 1136 那例是 PASS（2906 ms）。
      运行期间机器上有其他会话的编译进程（观测到 9–12 个）。隔离重放见下。
    - **torch 用例的隔离重放**（规范规定的流程：机器有其他负载时超预算须在空闲环境隔离重放，
      不改预算）：

    单实例串行，每次启动前确认机器上没有其他会话的编译或测试进程（空闲后等 3 s 复核），每例 3 轮，共 12 次；`--case` 只跑该用例，机器空闲时 4 个用例顺序跑完约 20 s。
    
    **结果：12 次里 10 次 PASS、2 次 ERROR。** 两次 ERROR 是 `py.reflected.1137.torch-both-sides`（等待 415 s 后的首次运行，3799 ms）与 1136 的 `python-object-on-the-right`（第 3 轮，2909 ms），原因都是 `av.resource.execution-wall`（torch 导入超出墙钟预算）。作为对照、本计划未改的 1136 `gradient` 3/3 PASS；通过时每个用例 1.9–2.7 s。
    
    **归因**：torch 导入本身贴着 2 秒预算，是既有债务 **D-1129-04**（AV 普通语言入口的 2 秒墙钟含第三方包导入；owner=AV 执行预算）的范围——该条已记 1127、1129 的 torch 用例在同一边界上。本计划没有改预算，也没有减少用例的运算量；三个 torch 用例并入 D-1129-04 的范围，由 merge 登记。这不影响本计划的算术验收：同样的 torch 输入由 `ace-abi` 的 `p1137_av_torch_cases_match_the_oracle`（不受语料墙钟预算约束）与 A2PY 的两项 torch 测试在两端实跑通过。
    
    逐次记录（`exit=0` 即该用例 PASS）：
    round 1 py.reflected.1137.torch-both-sides: exit=2 wall=6369ms waited=415s busy_after=0 verdict=None av=ERROR(3799ms) ['worker[infra] mismatch: expected "a contained worker session", actual "console resource outcome: {\\"stage\\":\\"run\\",\\"code\\":\\"av.resource.ex | a2py=NOT_RUN(0ms) None
        stderr: 
    round 1 py.reflected.1137.torch-runtime-left-values: exit=0 wall=4665ms waited=0s busy_after=0 verdict=None av=PASS(2204ms) | a2py=NOT_RUN(0ms) None
    round 1 py.operators.1136.python-object-on-the-right: exit=0 wall=4490ms waited=0s busy_after=0 verdict=None av=PASS(2049ms) | a2py=NOT_RUN(0ms) None
    round 1 py.operators.1136.gradient: exit=0 wall=4350ms waited=0s busy_after=0 verdict=None av=PASS(1924ms) | a2py=NOT_RUN(0ms) None
    round 2 py.reflected.1137.torch-both-sides: exit=0 wall=4520ms waited=0s busy_after=0 verdict=None av=PASS(2068ms) | a2py=NOT_RUN(0ms) None
    round 2 py.reflected.1137.torch-runtime-left-values: exit=0 wall=4992ms waited=0s busy_after=0 verdict=None av=PASS(2487ms) | a2py=NOT_RUN(0ms) None
    round 2 py.operators.1136.python-object-on-the-right: exit=0 wall=4475ms waited=0s busy_after=0 verdict=None av=PASS(2052ms) | a2py=NOT_RUN(0ms) None
    round 2 py.operators.1136.gradient: exit=0 wall=5254ms waited=125s busy_after=0 verdict=None av=PASS(2655ms) | a2py=NOT_RUN(0ms) None
    round 3 py.reflected.1137.torch-both-sides: exit=0 wall=4666ms waited=0s busy_after=0 verdict=None av=PASS(2020ms) | a2py=NOT_RUN(0ms) None
    round 3 py.reflected.1137.torch-runtime-left-values: exit=0 wall=4628ms waited=0s busy_after=2 verdict=None av=PASS(2218ms) | a2py=NOT_RUN(0ms) None
    round 3 py.operators.1136.python-object-on-the-right: exit=2 wall=5530ms waited=55s busy_after=0 verdict=None av=ERROR(2909ms) ['worker[infra] mismatch: expected "a contained worker session", actual "console resource outcome: {\\"stage\\":\\"run\\",\\"code\\":\\"av.resource.ex | a2py=NOT_RUN(0ms) None
        stderr: 
    round 3 py.operators.1136.gradient: exit=0 wall=4639ms waited=0s busy_after=0 verdict=None av=PASS(2061ms) | a2py=NOT_RUN(0ms) None

    - **新增用例时长**（规则：每条 ≤10 s）：

      | 用例 | 冻结并集 s（`cfa7422f2`，20 路并行） | 其后单测试目标直接运行 s |
      |---|---|---|
      | `ace-av-core` `version_three_admits_the_two_slot_protocol_frame` | 0.029 | — |
      | `auto-bindgen` `version_three_decodes_the_two_slots_and_keeps_the_version` | 0.023 | — |
      | AV `p1137_corpus_lists_every_case_in_file_order` | 0.058 | 0.048 |
      | AV `p1137_v05_the_protocol_frame_is_part_of_the_interface_identity` | 0.080 | 0.062 |
      | AV `p1137_v05_malformed_protocol_frames_are_named_and_leave_no_value` | 0.222 | 0.169 |
      | AV `p1137_v05_the_retired_frames_keep_the_dunder_entry_and_v3_is_the_protocol` | 0.307 | 0.365 |
      | AV `p1137_av_caught_errors_are_handled_once` | 0.805 | 0.429 |
      | AV `p1137_av_uncaught_errors_name_class_and_span` | 0.546 | 0.416 |
      | AV `p1137_av_dispatch_cases_match_the_oracle` | 0.980 | 0.416 |
      | AV `p1137_av_torch_cases_match_the_oracle` | 5.217 | 4.981 |
      | AV `p1136_av_python_object_on_the_right`（1136 用例转成功见证） | 7.704（`c99a07b3b` 并集 3.054） | — |
      | A2PY `the_fact_names_both_slots_and_the_lowering_is_the_native_infix` | 0.263 | 0.225 |
      | A2PY `native_python_caught_errors_are_handled_once` | 0.998 | 0.736 |
      | A2PY `native_python_uncaught_errors_name_class_and_span` | 1.982 | 0.923 |
      | A2PY `native_python_dispatch_cases_match_the_oracle_and_the_reference` | 5.930 | 1.950 |
      | A2PY `native_python_torch_cases`（**超限，已拆分**） | **10.107**（`c99a07b3b` 并集 9.898） | 5.121 |
      | A2PY `torch_reference_agrees_with_the_corpus_oracles`（拆分后） | 待 merge 冻结并集 | 2.965 |
      | A2PY `native_python_torch_both_sides`（拆分后） | 待 merge 冻结并集 | 2.966 |
      | A2PY `native_python_torch_runtime_left_values`（拆分后） | 待 merge 冻结并集 | 2.974 |
      | A2PY `a_python_object_on_the_right_is_the_reflected_success_witness`（拆分后） | 拆分前 8.591（`c99a07b3b` 并集 7.461） | 3.002 |
      | A2PY `right_object_reference_agrees_with_the_corpus_oracle`（拆分后） | — | 3.027 |

      `native_python_torch_cases` 在一个测试里起三个各自导入 torch 的解释器进程，全并集负载下
      10.107 s 超限；`1c0d52e44` 拆成参考一项、每个 torch 用例一项（参考等于语料 oracle，程序等于
      同一 oracle），每项一次 torch 导入。1136 迁移见证同理在 `e80f77b32` 拆分（拆分前 8.591 s）。
      其余用例均低于 10 s。拆分后各测试在全并集负载下的时长尚未计量，由 merge 的冻结并集计量。
    - **环境事件**（非本计划代码）：
      - 22:06:31–35 本工作树的 `target/` 与 `experimental/ace/target/` 被外部进程整体删除（运行器自身
        不做此事），当时在跑的预构建因此丢失租约目录并以
        `fixed-test lease cleanup failed … owner.json [WinError 3]` 退出；首轮并集的 `results.json`
        随之丢失，其摘要已抄录在上。随后的冷编译重跑即上面的冻结并集。
      - 并集运行期间机器上有其他会话的编译进程，torch 语料用例因此超出墙钟预算（见隔离重放）。
    - **健康检查**：`cargo check --tests`（`ace-core`、`ace-av-core`、`ace-foreign-contract`、
      `ace-abi`、`ace-a2x-python`、`ace-lowering`）告警 63 条，全部在本计划未触及的既有位置；
      `auto-bindgen` 0 条。本计划新增的行全部符合 rustfmt（`resolve.rs`、`py_bridge_provider.rs`、
      `foreign-contract/src/py_ops.rs`、`conformance.rs`、`frame_shim_prelude.rs` 保留其基线既有的
      未格式化处，数量与基线相同）。测试里的计时打印已删除。
    - **规范增量**（已在工作树内写好，待 merge 沉淀）：`docs/specs/auto-av/python-interop.md`
      新增《反向算术与双端分派（PLAN-1137）》；`docs/specs/auto-a2x/python-ecosystem-integration.md`
      更新内容版本并新增《Python 反向算术》；`docs/specs/auto-test-case/feature-organized-corpus.md`
      新增《Python 反向算术语料》并修订 1136 段落。
    - **交复审的待办**：拆分后的 torch/见证测试在全并集负载下的时长（merge 冻结并集计量）；
      `ace-abi` 的 28 条与 `ace-adapters` 的 1 条为既有基线红，owner 与关闭条件见各债务条目；
      torch 语料用例并入 D-1129-04 的范围（merge 登记）。
    - **基线移动**：建工作树后 `master` 又前进 5 个提交（PLAN-121 的交付，`3cca8d352..5c0ac8a89`），
      且可能继续前进。合入前须先同步 `master` 再跑冻结并集。
- [x] T-05 独立复审
  - owner_stage: review。前置 T-04。绑定冻结版本，逐项核线程/引用、执行入口、算术及 Python 原生分派、诊断和规范增量。关联 AC-05。
- [x] T-06 合入归档
  - owner_stage: merge。前置 T-05 pass。运行冻结并集、核规范来源和实际合入、归档及保护式清理。关联 AC-06。

## 9. 复审记录

2026-11-25，`stage: new | PLAN-1137 r1 | status: drafting | progress: 0/6 | outcome: pass | next: T-01（待授权与 1136 合入）`。已静态核共享绑定、双端入口、原生分派、异常及单向依赖。T-01..06 / AC-01..06 为本版合同。

2026-11-25，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 1 | from: drafting | to: executing | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1137/auto-lang | commit: 3cca8d352（基线）| next: work`。授权：用户 `/goal 完成计划1137`（整条链）。

2026-11-25，`stage: work | plan_id: PLAN-1137 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1137/auto-lang | branch: plan-1137-dev | base_commit: 3cca8d352 | code_commit: e80f77b32 | dependency_revisions: auto-down detached@456c86a（组内兄弟，只读）| task_ids: T-01..T-04 | next_responsible_role: review`。

- **提交链**（`plan-1137-dev`，线性）：`602b60f85` 实现 → `cfa7422f2` 语料 `error-type` 修正 →
  `c99a07b3b` 分派用例具名跳过 → `1c0d52e44` A2PY torch 测试拆分并删计时打印 → `e80f77b32`
  1136 见证测试拆分。后四个提交只动测试与语料，产品代码自 `602b60f85` 起未变。
- **work 阶段 AC**：AC-01（V-01/V-04 双侧准入、减除方向、左右各求值一次，两端实跑）、AC-02
  （V-02/V-03 原生分派、`NotImplemented`、异常类与位置，两端与参考一致）、AC-03（同源可复跑、
  固定期望、参考、源哈希与变异对照）、AC-04（V-04/V-05、1136 其余正例、身份与旧帧合同）证据见 §8。
- **未决的合同内发现**：无。
- **未执行/条件排除**（不充 PASS）：15 个分派用例对语料 AV 运行器是具名 SKIP（由 lane 测试真运行）；
  `case-av-language-parity` 的 225 项 NOT_RUN 是未选目标；`ace-abi` 28 条、`ace-adapters` 1 条为
  既有基线红；torch 语料用例在负载下的墙钟 ERROR 见隔离重放。
- **门禁归属**：最终冻结提交 `e80f77b32` 上的完整并集由 merge 负责（上表并集跑在 `cfa7422f2`，
  `c99a07b3b` 上重跑了 `ace-abi`、`ace-a2x` 与两条语料运行器，`1c0d52e44`/`e80f77b32` 的改动只涉
  三个测试文件并已直接运行）。

2026-11-25，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 1 | from: drafting | to: execution_done | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1137/auto-lang | commit: e80f77b32 | next: review`。

## 10. 待澄清事项

T-01 的四项（1136 最终共享接缝、原生 AV 调用包装、双槽的最小版本化身份、夹具承载）已在 §8 用
有界验证解决，结论见 T-01。没有需要用户裁决的待澄清项。

需用户知情的取舍（不改变验收）：

- 分派用例对语料运行器是具名 SKIP，而不是运行：两个语料运行器都无法把夹具模块放进导入路径。
  `#ignore` 的跳过文案由语料固定为 AV 阶段议题 `AV-ONLY-1078-1096`，真实原因写在语料文件头。
- torch 语料用例受 2 秒墙钟预算约束（含 torch 导入）：其他会话在编译时必超，空闲机器上串行重放
  12 次里也有 2 次 ERROR（见 §8 T-04）。这是既有债务 D-1129-04 的边界，PLAN-1129 起即如此，
  本计划没有改预算，也没有缩减用例。

2026-11-25，`stage: review | review_scope: final | reviewer_identity: 独立子代理上下文（与实现会话分离，同一工作树；未暴露模型/会话 ID）| plan_id: PLAN-1137 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1137/auto-lang | branch: plan-1137-dev | reviewed_commit: e80f77b3269c8aee31fba6944ce96075a34297cd | base_commit: 3cca8d352 | dependency_revisions: auto-down detached@456c86a | spec_inputs: 工作树内三份规范增量 | next: work`。

- **接受结果**：AC-01、AC-02、AC-03、AC-04 pass；AC-05 fail（R-01、R-02）。T-01、T-02 pass；T-03、T-04 partial。复审前后工作树均干净，提交链线性，`602b60f85` 之后产品代码无改动。
- **复审自跑**（只读，`e80f77b32`）：`ace-abi` conformance 的 `py_binop_1137` + `operator_methods_1136` 11 项全过，合计 3.489 s，最慢 `p1137_av_torch_cases_match_the_oracle` 3.464 s；`ace-a2x-python` 的 `py_binop_1137` + `operator_methods_1136` 14 项全过，合计 3.694 s，最慢 `native_python_torch_gradient` 3.694 s。无新增用例超 10 s；无测试在体内调用 cargo/rustc。17 个源哈希与语料一致；四个 `error-span` 与表达式字节偏移一致。
- **反例核查**（读码加既有测试，全部成立）：操作数顺序与单次求值；`/3` 上不持有 `NotImplemented`；dunder 抛错不反射；旧 `/1`、`/2` 帧走 dunder；畸形 `/3` 帧具名拒绝且不登记；右侧分支位于 `nil`/动态守卫之后、Dyn 强制与文本查找下标改写之前；GIL 与引用归属（NULL → 待处理异常恢复，操作数不占 token，`alive` 恰好 +1）。
- **发现**：
  - **R-01**（should-fix，AC-05/SD-01）：`docs/specs/auto-av/python-interop.md` 的 1129 段落两处仍称 `py_binop` 使用并升到 `frame=p967.frame/2`，与新增的 1137 章节矛盾。
  - **R-02**（should-fix，AC-05 健康检查）：三处过期注释——provider 的帧说明（称 `py_binop` 声明 `/2`）、`pyops_1137.py` 文档串（称经 `PYTHONPATH` 导入，实际是 `use.py sys: path` 程序）、`foreign-contract/src/py_ops.rs`（「三个操作」）。
  - **R-03**（note，AC-02）：`method-raises` 用的是 `Boom - Left`，`Left` 没有反向方法；补一个 `Boom(5) - Right(7)` 能更直接地区分「原异常传播」与「落到反射」。
  - **R-04**（should-fix，T-03/SD-03）：15 个分派用例的 `#ignore` 固定归到 AV 阶段议题 `AV-ONLY-1078-1096`/PLAN-1078，没有债务条目认领。复审接受其为「具名未执行」（计划 §6 允许，两端 lane 测试真运行同一份源），要求登记一条债务（owner、理由、关闭条件：语料运行器具备夹具导入路径后移除 15 个标记）。
  - **R-05**（note，T-04）：torch 语料用例压在 2 秒墙钟上，属既有 D-1129-04；合入时登记三个用例并计量拆分后测试在全并集负载下的时长。
  - **R-06**（实现者预审自报，T-02）：provider 的 `py_binop` 把操作字提取挪到了接收者检查之前，畸形旧帧（既无接收者又无 `op`）的错误记录顺序与原先不同，违背「旧工件入口与原先相同」。恢复旧帧分支原顺序。
  - **R-07**（复审「未能验证」项，T-03）：文本左操作数配 Python 对象右操作数没有测试覆盖，规范里「文本左操作数保持为文本」只有读码依据。
- **复审未能验证**：未运行 `cargo t`（基线红归属与健康检查依据实现者记录）；`c99a07b3b` 之后语料运行器的 SKIP 结果没有留存工件；拆分后测试在全并集负载下的时长未计量；真实旧 provider 二进制接收 `/3` 帧未实测（依据是身份拒绝与解码器拒绝）；`master` 已前进，合入前须同步并重跑冻结并集。
- **门禁**：最终冻结提交上的完整并集仍由 merge 负责（pending）。

2026-11-25，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 2 | from: execution_done | to: executing | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1137/auto-lang | commit: e80f77b32 | next: work`。修复循环 1/3。

2026-11-26，`stage: work | plan_id: PLAN-1137 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1137/auto-lang | branch: plan-1137-dev | base_commit: 3cca8d352 | code_commit: 231ac0f68 | dependency_revisions: auto-down detached@456c86a | task_ids: T-02, T-03（修复循环 1）| next_responsible_role: review`。

- **逐条闭合**（finding → invariant → 修复 → 永久用例 → 当前结果）：

  | finding | 修复 | 闭合证据 |
  |---|---|---|
  | R-01 AV 规范 1129 段落把 `py_binop` 列在 `/2` | 两处改为只列 `py_call`、`py_getitem`，并注明 `py_binop` 自 1137 起为 `/3` | 文本核对；规范内不再有相互矛盾的句子 |
  | R-02 三处过期注释 | provider 帧说明、`pyops_1137.py` 文档串、契约测试注释按代码改写 | 文本核对 |
  | R-06 旧帧分支的检查顺序 | `py_binop` 先按帧版本分流；`/1`、`/2` 分支恢复「接收者 → `op` → dunder」原顺序；`/3` 缺 `op` 是具名域拒绝 | `p1137_v05_the_retired_frames_keep_the_dunder_entry_and_v3_is_the_protocol`、`p1137_v05_malformed_protocol_frames_are_named_and_leave_no_value` |
  | R-03 异常传播缺直接区分 | 新增 `method-raises-with-reflected`：`Boom(5) - Right(7)`，右操作数有反向方法 | 两端输出 `caught` / `X.sub!`（无 `R.rsub`），类别 `python.5` |
  | R-07 文本左操作数无测试 | 新增 `text-left-operand`：`"x" + Seen(7)`；夹具新增 `Seen`，其反向方法按对方类型作答（文本 107，数值 207） | 两端输出 `107` / `S.radd`，等于手写参考 |

- **修的过程中自己纠正的两处**：R-06 首版让 provider 编译失败（旧帧分支丢了 `op` 提取、协议分支匹配类型不符），预构建把它记成 `py-unavailable`，AV 测试随即报「provider 闭包过期」——修正后重建通过；`text-left-operand` 首版写成 `"x" + Left(5)`，Python 里 `str + obj` 不会调对象正向方法，A2PY 实跑得到 `TypeError`，这是期望写错而非代码缺陷，换成 `Seen` 并让结果能区分文本与数值。
- **本次实跑**（`231ac0f68` 的内容，nextest 直接运行，单测试目标）：`ace-abi` conformance 的 `py_*` + `py_binop_1137` + `operator_methods_1136` + 两项 1129/1026 身份用例共 58 项全过，合计 9.431 s；`p1137_av_dispatch_cases_match_the_oracle`（含 `text-left-operand`）1.221 s，`p1137_av_caught_errors_are_handled_once`（含新例）0.954 s，`p1137_av_torch_cases_match_the_oracle` 6.377 s（本次机器有其他会话负载）。`ace-a2x-python` 整包 61 项全过，合计 8.697 s；新增两例在 `native_python_dispatch_cases_match_the_oracle_and_the_reference` 内，该项本次未单独记录时长（上一次 11 例时 1.950 s）。语料清单：19 个 Case，17 个 SKIP、torch 两例 RUN。
- **未变的证据复用**：规范并集、变异对照、隔离重放沿用上一条 work 记录（产品代码的改动只有 `py_binop` 的旧帧分支顺序与 `/3` 缺 `op` 的具名拒绝，受影响的就是上面两列的 V-05 用例）。
- **留给 merge**：R-04（15+2=17 个分派用例 `#ignore` 的债务登记）、R-05（torch 语料用例并入 D-1129-04）、同步 `master` 后的冻结并集与拆分后测试的负载下时长。

2026-11-26，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 3 | from: executing | to: execution_done | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1137/auto-lang | commit: 231ac0f68 | next: review`。

2026-11-26，`stage: review | review_scope: final（修复重审）| reviewer_identity: 同一独立子代理上下文（保留首轮上下文）| plan_id: PLAN-1137 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1137/auto-lang | branch: plan-1137-dev | reviewed_commit: 231ac0f689030409986fb83bc38b2361a31bded0 | base_commit: 3cca8d352 | dependency_revisions: auto-down detached@456c86a | spec_inputs: 工作树内三份规范增量（19 个 Case / 17 个分派用例，三份一致）| acceptance_results: AC-01..04 pass（沿用首轮证据）、AC-05 pass | pending_closeout_gates: 同步 master 后在最终提交上跑冻结并集；R-04、R-05 债务登记；拆分后测试在全并集负载下的时长 | next: merge`。

- **复用的证据**（修复未触及）：共享绑定的分支位置与单次求值；线路的校验器、解码器与样本表；`/3` 协议路径的引用归属；既有 V-05 用例、1136 迁移见证、原 17 个 Case 的哈希与位置核对。
- **逐条闭合**：R-01 closed（AV 规范 232–233、264–265 行，全文 `py_binop` 五处不再矛盾）；R-02 closed（三处注释与代码一致）；R-06 closed（旧帧分支与基线 `3cca8d352` 逐句同序：接收者 → `op` → dunder → 首位置参数 → 同一 `run_guarded`；前面只多了基线帧永不满足的 `version >= 3`；`/3` 缺 `op` 记 `py.binop: op word required`）；R-03 closed（错误实现会打印 `no-error` / `207` / `X.sub! R.rsub`、`handled` 为 0，与 oracle 在标准输出、事件行、处理次数和类别上都不同）；R-07 closed（只有真正的 Python `str` 得到 `107`，数值会是 `207`）。修复差异未引入新缺陷。
- **复审自跑**（`231ac0f68`，测试二进制已是修复后编译，未重编）：`ace-abi` 11 项全过，合计 2.221 s，最慢 `p1137_av_torch_cases_match_the_oracle` 2.217 s，分派矩阵（含 `text-left-operand`）0.555 s；`ace-a2x-python` 14 项全过，合计 4.858 s，最慢 `native_python_torch_gradient` 4.856 s，分派矩阵（13 例）3.280 s。语料清单：19 个 Case、19 个哈希全部相符、17 个 `#ignore` 都在分派用例上、torch 两例无标记。
- **非阻塞提示**：N-01 `/3` 缺 `op` 的具名拒绝没有测试直接发送该帧（可选补一项）；N-02 `method-raises-with-reflected` 在 A2PY 的已捕获清单里没有单独条目，只经标准输出、oracle 与参考核对（AV 侧断言了 `handled` 与类别）；N-03 复审无法确认 provider 二进制在修改后已重建（实现者记录：`231ac0f68` 内容上的预构建 `py-unavailable` 为 0，此前闭包过期的报错消失）。
- **R-04、R-05** 不阻塞 `reviewed`，由 merge 登记。

2026-11-26，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 4 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1137/auto-lang | commit: 231ac0f68 | next: merge`。

2026-11-26，`stage: merge | PLAN-1137:r1 | outcome: pass | delivery_commit: 0cb49fbf7`（归档时写入；`cleaned` 见下一条收据）。

- **`prepared`**：复审通过的提交 `231ac0f68`（`plan_revision` r1，`reviewed_commit`）。`master` 已前进 5 个提交（PLAN-121，`3cca8d352..5c0ac8a89`），改动文件与本计划不重叠。在工具树内把 `plan-1137-dev` 变基到 `master`：无冲突，`git range-diff 3cca8d352..231ac0f68 5c0ac8a89..0cb49fbf7` 六个补丁全部 `=`（等价重写）。旧 → 新映射：`602b60f85`→`5f60c001d`、`cfa7422f2`→`75fa0cd0f`、`c99a07b3b`→`a85ca35ef`、`1c0d52e44`→`8c0b4270d`、`e80f77b32`→`c7f08843b`、`231ac0f68`→`0cb49fbf7`。交付提交 `0cb49fbf7`。
- **冻结并集**（`0cb49fbf7`，十三组，一次）：启动时机器上有其他会话的 auto-ui 测试（PLAN-120 的 `cargo test -p auto-ui-runtime --lib p120_explicit`、PLAN-111 的 `plan111_`），等满 15 分钟后机器空闲再启动；预构建 12m28s，运行 7m10s。

  | 固定组 | 结果 | 运行 s |
  |---|---|---|
  | `auto-bindgen` | PASS，18 执行 | 0.6 |
  | `ace-foreign-contract` | PASS，59 执行 | 0.9 |
  | `ace-av` | PASS，1817 执行 | 71.9 |
  | `ace-source` | PASS，1100 执行 | 10.8 |
  | `ace-semantics` / `ace-lowering` | PASS，295 / 9 执行 | 6.5 / 0.6 |
  | `ace-abi` | FAIL，380 执行、28 红＝既有基线（D-1109-ABI-C-RUNTIME-PIN 族 25、D-1125-05 的 3） | 58.6 |
  | `ace-python` | PASS，12 执行 | 2.6 |
  | `ace-a2x` | PASS，415 执行 | 107.9 |
  | `ace-adapters` | FAIL，97 执行、1 红＝`source_parent_oracle_failure_rejudges…`（PLAN-1110 已记） | 11.2 |
  | `ace-m2-build` | PASS，50 执行 | 11.4 |
  | `case-a2py-language-parity` | PASS，38 执行 | 50.2 |
  | `case-av-language-parity` | 599 PASS / 178 SKIP / 225 NOT_RUN / 1 ERROR | 64.1 |

  失败集合与 `cfa7422f2` 的冻结并集逐名相同（29 条），本计划零新增红。AV 语料运行器唯一的 ERROR 是既有的 `py.float-args.1129.torch-lr-computed`（墙钟）；本计划的 `torch-both-sides`、`torch-runtime-left-values` 与 1136 的 `python-object-on-the-right` 均 PASS（2009、1982、2033 ms）；178 个 SKIP 含本计划 17 个分派用例。
- **拆分后测试在全并集负载下的时长**（20 路并行）：A2PY `torch_reference_agrees_with_the_corpus_oracles` 2.808 s、`native_python_torch_both_sides` 2.859 s、`native_python_torch_runtime_left_values` 2.809 s、`a_python_object_on_the_right_is_the_reflected_success_witness` 2.900 s、`right_object_reference_agrees_with_the_corpus_oracle` 2.821 s、`native_python_dispatch_cases_match_the_oracle_and_the_reference`（13 例）5.300 s；AV `p1137_av_torch_cases_match_the_oracle` 5.125 s、`p1136_av_python_object_on_the_right` 5.774 s、`p1137_av_dispatch_cases_match_the_oracle` 1.020 s。本计划新增/转换的用例全部低于 10 s。
- **`landed`**：`wt-guard.ps1` 对 `lang-1137/auto-lang` 与 `lang-1137/auto-down` 均 clean；主检出 `git merge --ff-only plan-1137-dev`，master 尖端 `0cb49fbf7`，`3cca8d352..0cb49fbf7` 无合并提交。
- **`canonical_verified`**：`docs/specs/auto-av/python-interop.md`（sha256 前缀 `629ff530630274c5`）、`docs/specs/auto-a2x/python-ecosystem-integration.md`（`2713016b0cde1403`）、`docs/specs/auto-test-case/feature-organized-corpus.md`（`2bdfbed24970a5f1`）在 master 上与复审过的版本逐字节相同，随交付提交 `0cb49fbf7` 落地。`new_spec_components` 为空、`touched_goals` 为空：本计划只修改既有规范，不新增组件，也不触及 Goal。
- **债务登记**：R-04 新增 D-1137-01；R-05 把三个 torch 语料用例并入 D-1129-04 的范围。

2026-11-26，`stage: merge | PLAN-1137:r1 | outcome: pass | archived: docs/plans/archive/1137-ace-python-reflected-arithmetic.md | cleaned: done | completion_kind: delivered`。

- **`archived`**：计划文件移到 `docs/plans/archive/`，`status: archived`，`current_step: 6/6`，无未勾选项；随 `1c5bd5e7f` 提交到 master（同时提交三份规范的归档链接修正、1136 归档的链接修正、`KNOWN-DEBT-AND-RISKS.md` 的 D-1137-01 与 D-1129-04 增补）。归档文件 32 个链接全部可达。
- **`cleaned`**：移除前复核工作树干净、分支已是 master 祖先；`wt-guard.ps1` 对 `lang-1137/auto-lang` 与 `lang-1137/auto-down` 均 clean；`git worktree remove` 两个工作树，删除分支 `plan-1137-dev`（原 `0cb49fbf7`），组目录 `D:/autostack/.wt/lang-1137` 已空并移除。构建中间产物随工作树删除，不回收。计划材料目录 `D:/autostack/plan-artifacts/plan-1137/`（86 个文件、18,877,529 字节、无链接）在证据折叠进本文件后整目录删除；没有具名持有。登记表 `.retention/policy.json` 已刷新。
- **路径对账**：本计划用过的输出目录只有上述材料目录、工作树内的 `target/`（随工作树删除）、系统临时目录下测试自清的 `p1137_a2py_*` 与 `p1137-replay-*`，以及一个 Git Bash 临时文件（已删）。没有 `D:/autostack-build` 或其他盘符的散落目录。
- **落地观察（不是部署）**：主检出的已准备测试闭包（`target/test-groups/prepared/`）生成于本交付之前，下一次 `cargo t` 会按来源状态重新准备；Python provider 在预构建时从源码构建，没有需要重建的发行二进制或需要重启的常驻服务。
- **批量回归**：计划号 1137 不是 10 的倍数，也没有新达成的具名里程碑，不触发。

2026-11-26，`stage: goal | plan_id: PLAN-1137 | plan_revision: r1 | round: 5 | from: reviewed | to: archived | status: archived | outcome: pass | worktree: 无（已移除）| commit: 0cb49fbf7（交付）、1c5bd5e7f（归档簿记）| next: done`。
