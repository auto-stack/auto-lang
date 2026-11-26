# Python 互操作（av.python/1，AV 切片）

> 实验性 typed 执行能力；来源 PLAN-1026。实现分三层：ACE 共享前门/受检语义
> （`experimental/ace/crates/{core,source-query,lowering}` 的 py 面）、AV 执行与
> 宿主准入（`ace-av-core`）、可选 CPython 适配器（`ace-abi::rustside::py_bridge`，
> 967 B-01 构建闭包 + pinned PyO3，公开产品入口 `ace_abi::py_session::PySession`）。
> 普通（无 `use.py`）程序不构建/不加载 CPython。不改变旧 AutoVM、默认 CLI/UI/CTE，
> 也不代替 967 的四端义务或 M2 退役分母。

## 1. 身份与分层

本切片**不新增 ABC profile、wire 世代或 MIR/ABC 版本轴**：py 程序走既有 `Closures`
族（aggregates 单元 + foreign 调用），`FOREIGN_CALL`/`FOREIGN_CALL_CB` 的编解码族门
由 `ForeignScalar|Owned` 扩为 `ForeignScalar|Owned|Closures`（opcode、payload 布局与
wire 版本不变）。唯一变化的身份轴是 lowering 契约版本：`MIR_LOWERING_VERSION = "5"`
（见 [hir-lowering-boundary](../auto-mir/hir-lowering-boundary.md)）。

分层（单向依赖，禁止反向）：

```
Auto 源/use.py → 统一 Schema/CST → 共享受检 HIR（Python 外部对象与操作/效果）
  → 唯一共享 HIR→MIR lowering → AV foreign stub → 967 自动生成的 C 兼容 shim
  → Rust 适配器（非泛型公开入口）→ PyO3 → CPython C API
```

`av-core`、共享 HIR/MIR 与 `foreign-contract` **不依赖 PyO3/CPython**；适配器不依赖
AV 解释器或 964 的动态执行实现。适配器只持真实 `Py<PyAny>` 与解释器身份，不建第二套
资源/generation 账本（唯一账本是 967 的统一资源 owner）。

## 2. 源前门与标准语法

- `use.py <点路径>: <成员清单>`（多导入、成员按源序）在 **parse 与 resolve 之间**做一次
  纯文本/结构变换，仅作用于 aggregates py 通道（程序含 `use.py` 时启用）：注入冻结的
  运行时 helper（`__py_dlen`）并为每个成员前置一条 `var <member> = py_import(<静态帧>)`，
  **入口处按源序各执行一次**（R-01/V-03）。没有 `use.py` 的程序特征零改动。
- `py_locals` 域纪律：resolver 只对"初始化器是 `py_import` 外部调用的 i32 局部"应用
  py 操作糖；非 sanctioned 用途具名拒绝 `source.py-domain`（不把任意 i32 当句柄）。
- 标准 Auto 操作映射（应用作者**不写** `py_call/py_getattr/py_float` 等桥）：
  调用 `f(x, k: v)`／绑定方法 `m.f()`／属性 `m.f`／整数索引 `x[i]`／四则
  `+ - * /`／`.to(float|double|int|bool|str)`／`print(py)` 显示。
- 静态侧不枚举 PyTorch 成员：成员存在性与可调用性在运行期按 Python 对象协议判断；
  不按 torch 名/变量名特判，也不要求 `inspect.signature`。

## 3. 值模型与封送

| 类别 | 表示 | 规则 |
|---|---|---|
| Python 对象（module/类/实例/Tensor/参数/优化器/迭代器/shape 等） | AV 侧 i32 token（`Value::External` 形态，provider 私有 registry 持真实对象） | 不 clone/不 tolist/不读写 storage；同对象不同引用共享身份，原地修改可见；token 不等于裸地址，也不等于 Python `is` 的 oracle |
| 精确标量 → Auto | i32 / bool / char / owned Str / 浮点 | 显式 `.to(...)`；超宽/越界按已支持类型规则拒绝，不截断 |
| 浮点过界 | bits 对（两个 i32：`py_to_f64` 取高位、`py_f64_lo` 取低位），Auto 侧由 `__py_f64_bits` 逐字 u32 零扩展 + `±1.0` 乘法取负精确重建 | 非正规/非有限值在 provider 侧具名拒绝（类 23）；不引入新 ABI tag |
| 文本显示 | `py_stage_str`（ASCII ≤256B 冻结）→ `py_str_word` 逐字读回 | 超界明确拒绝，不静默截断 |
| console 输出 | 公共 `auto.console.print/eprint.{f64,f32,i32,bool,str,char}.v1` | 由 947/972 的公共输出面消费（见 [host-import-and-console](host-import-and-console.md)）；非 Python 专用通道 |

Tensor 保留计算图：`.to(float)` 只是显式标量提取，不提前把 Tensor 降为标量；多元素
转换明确失败且原对象仍可用。

## 4. 操作集（v1 冻结，17 个帧操作）

`p967.frame/1` 帧（8 位置实参 / 8 关键字 / 4096B 文本 / 64B 名字上限，`MAX_CALL_BYTES=65536`、
`MAX_RUN_BYTES=1048576` 沿 967 交付）：

| symbol | 形态 | 错误码/类 |
|---|---|---|
| `py.admission.v1` | fallible | `py.init:-100` |
| `py.import.v1` | fallible | `py.import:-101` |
| `py.getattr.v1` | fallible | `py.attr:-102` |
| `py.call.v1` | fallible | `py.call:-103` |
| `py.binop.v1`（v1：`add/sub/mul/truediv`） | fallible | `py.binop:-104` |
| `py.getitem.v1` | fallible | `py.index:-105` |
| `py.to_f64.v1` / `py.f64_lo.v1` | fallible / pure | `py.to-f64:-106` |
| `py.to_i32.v1` | fallible | `py.to-i32:-107` |
| `py.to_bool.v1` | fallible | `py.to-bool:-108` |
| `py.stage_str.v1` / `py.str_word.v1` | fallible / pure | `py.stage-str:-109` |
| `py.error_stage.v1` / `py.error_class.v1` | pure | — |
| `py.release.v1` | fallible | `py.release:-110` |
| `py.alive.v1` | pure | — |
| `py.session_close.v1` | fallible | `py.close:-111` |

异常→类映射（`py_error_class`）：0 none、1 import、2 attribute、3 type、4 index、
5 value、6 overflow、7 key、8 zero-div、9 runtime、10 other；桥自身类 20 domain
（坏帧/坏 op）、21 dead（未知/已释放 token）、22 text、23 float boundary。错误文本经
`py_stage_str` 暂存后读回，映射到 965 的语言错误/trap 体系（含源码位置），不产
0/-1/裸 ID。

## 5. 生命周期与准入

- 产品入口 `PySession`：每次 run 编译（aggregates foreign 入口）→ 受检 lowering →
  foreign ABC 准入 → console+foreign 合并执行；会话串行（单解释器、单 owner 线程，
  v1 支持边界）。`close()` **只释放本桥自有引用**，绝不 `Py_Finalize`（解释器是宿主
  基础设施，R-06）；重新 open 即新 generation。
- 适配器 cdylib 的构建产物缓存在 OS 临时目录，跨进程共享、加锁且幂等（热快路不重编译
  pinned PyO3）。
- 准入：provider/解释器身份在 Python 副作用前检查（缺 CPython/缺 provider 具名失败，
  不静默跳过）；console import 在非 profile-8 但**携带 foreign 调用**的模块内准入
  （见 `host-import-and-console.md`）；未声明 capability 一律拒绝。
- 缓存/可移植：code cache 只含声明与依赖身份，不存 PyObject/地址/活句柄/旧授权；
  活 Python 对象的 portable freeze 明确 Unsupported（不塞 pickle）。

## 6. 支持边界（v1 冻结）

单进程受信任 CPython（3.14.x，GIL 标准构建；free-threaded 与其他版本具名拒绝）、
Windows x64 冻结环境（CPython 3.14.2 / PyO3 0.29.3 / torch 2.14.0+cpu）、CPU、
串行训练会话。**非目标**：跨线程/回调中的 Python 抢占、async/await 中的 Python、
GPU/CUDA、任意 Python 包零配置、模型序列化/热迁移、全部 Python 协议、静态推断
任意动态反射、性能优化。

已知 v1 前端边界（不得当成已支持，也不得当成已证拒绝）：嵌套调用结果直接作位置实参
**未验证**（`py_is_object` 接受内联 py-op 结果、`py_frame_val` 可封送此类值，故要主张
拒绝须先补反例）；动态浮点关键字实参在 1026 的 v1 帧**已证拒绝**（`source.py-domain`）——
PLAN-1129 起经 `p967.frame/2` 交付，见下文《运行时浮点实参》。文本显示
ASCII ≤256B；非正规/非有限浮点不可过界（指 Python → Auto 的 `.to(float/double)` 提取，
PLAN-1129 未改这一出站合同）。

## 7. 证据与消费方

- 固定组 `cargo t ace-python`（`-p ace-abi --test conformance -E test(p1026)`，10 例：
  训练验收、语料双向身份、close/reopen、math/torch ABI 片段、F-1 位对重建、F-2 步进
  预算、V-09/10 身份与动态状态、通用 float console lane）。
- 语料与独立参考：`crates/auto-lang/test/cases/ace-m2/python-1026/`（`pytorch_train.as`
  + README + 五处表面偏差说明）；独立原生 Python 参考数值（first=`0.2370201051235199`、
  final=`0.1013089045882225`、pred0=`0.4728480279445648`、shape=`torch.Size([4, 1])`）。
- 消费的上游合同：964 IF-VAL（外部值/别名/清理钩子）、967 IF-CALL/IF-RES（带 tag 帧、
  generation/owner/pin/drop、失败清理）、965 错误与控制流、947/972 公共输出。
- 未交边界：新 A2PY 与其他后端的 Python 运行适配未实现（缺 provider 具名拒绝，不静默
  调用旧引擎）；AV 切片不等于 967 四端或 M2 退役全量通过。

来源：[PLAN-1026](../../plans/archive/1026-python-interop-standard-auto-syntax.md)。

## 附：PLAN-1107 追加（同源双后端与操作数单次求值）

> 本节追加到 `docs/specs/auto-av/python-interop.md`，不改写 1026 的 v1 冻结事实。

1. **同源**：`use.py` 前门同时服务 AV 切片与 A2PY 目标；py 操作在**操作发生处**记录为
   结构化事实（种类/成员/操作数角色/span），AV 用帧文本、A2PY 按事实 lowering，二者
   不各自重解析。声明单一来源是 `ace-foreign-contract::py_ops`（`p1107/py-language-contract/1`），
   abi 一致性测试把 AV provider 声明与中立契约钉住。
2. **操作数单次求值（实现约束）**：帧里的动态操作数经 `__py_chunk_i/_o/_b(n)` 一次求值
   生成 `"tag <len>\n<value>\n"`。旧实现把同一操作数写两次（`dlen(expr)` + `expr`），
   内联 py 调用因此被求值两次：token ≥ 10 时声明长度与 payload 不符（`payload not
   LF-terminated` / `expected the positional count line`），token < 10 时静默重复副作用。
   `p1107_v02_av_frame_operand_is_evaluated_once` 与 `..._inline_side_effect_is_evaluated_once`
   是该约束的回归。
3. **失败面**：未捕获 Python 异常 = `Trap{ForeignStatus}`，span 覆盖失败调用；运行不返回
   Success，stdout 不发布部分输出（`p1107_v04_…`）。
4. **本轮实际消费的源面**：`use.py` 多成员、`l.append/count/pop` 绑定方法、嵌套调用、
   关键字实参（如 `round(2.5, ndigits: 0)`）、循环/分支内的 py 值流与 `.to(int/bool/float/str)`。
   浮点实参在本轮限于字面量；动态浮点实参其后由 PLAN-1129 交付（见「运行时浮点实参」）。
   仍未交：容器/记录跨边界、属性派生值。
5. **AV 帧 helper 不再被源生成目标发射**：`__py_dlen`/`__py_chunk_*` 只服务 AV 帧文本，
   A2PY 与 978 组装按 `is_py_lane_helper` 过滤，避免为生成目标引入不可 lower 的帧构造。

## 附：PLAN-1094 追加（普通 AV 脚本面，不改写 v1/1107 冻结事实）

> 本节追加到 `docs/specs/auto-av/python-interop.md`，1026 的 v1 冻结事实与 1107 附录
> 保持原样；1094 交付的是**普通 AV 语言入口**（`ac-av/language-source-run-v1` 带
> `foreign: {kind, provider: "py"}`）的脚本/Python 对象协议，供 1110 A2PY 按同源
> 事实接续。

1. **普通入口接线**：带 `use.py` 的 auto-script/.as 源经 `compile_language_source_with_foreign`
   的 front_door（helper 注入＋hoisted `var <member> = py_import(frame)`）编译，随后
   `verify_foreign_closures` → ABC → `execute_console_foreign`（`bind_python_error_observers`
   附加）。多成员 `use.py builtins: int, str` 按源序形准入。无 `use.py` 的纯 Auto 源
   走既有普通链，**不加载 CPython**。
2. **py 对象分派**：`.len()` 在 py 对象上路由 `__len__`（numpy 首轴 6 等），纯 Auto
   str/List `.len()` 保持原生计数（6/4/7）——旧 obj_call 对 Auto 值的假阳性**不复制**。
3. **异常分类**：失败 py 操作按 provider class 映射 `LanguageErrorKind::Python(class)`
   （1..=10 语义类别），worker 渲染 `python.{class}`；未捕获 = 语言错误运行终态
   （`lang.error`＋原 `source_span`），**取代** 1107 附录 §3 的 `Trap{ForeignStatus}`
   仅适用于该冻结的 aggregates/A2PY 面——普通 AV 入口按本节。捕获时 handler 恰一次。
4. **文本通道升级**：`py_stage_str`/`py_str_word`/`py_error_stage` 从 v1 ASCII 字节
   升级为 codepoint-wise UTF-32-LE word（一 word 一 Unicode 标量；ASCII 输入数值
   等价），中文与内嵌 NUL 逐字节往返（`\u{0}` 规范拼写）。1026 测试 word oracle
   随通道升级同步（同 p981 grammar id 重冻结惯例）。
5. **缺解释器**：`prepare-av-providers` 写 `py-unavailable` 标记时父侧显式
   `Status::NotRun`（"never PASS"）；不因缺 CPython 把语言判红或充绿。
6. **with 语句**：`with <expr> as <name> { body }`（Python 上下文管理器）——
   `__enter__` 绑定、`__exit__` 每条出口（normal/return/break/continue/语言错误）
   恰一次、truthy `__exit__` 抑制错误、enter 失败不 exit。

来源：[PLAN-1094](../../plans/1094-av-parity-script-and-python-protocols.md)。

## 附：PLAN-1126 追加（NumPy 与 json 库实测，不改写 v1/1107/1094 冻结事实）

> 本节追加到 `docs/specs/auto-av/python-interop.md`，1026 的 v1 冻结事实与 1107/1094 附录
> 保持原样。1126 没有新增受检操作、provider op 或索引值类别；以下是把 NumPy 2.5.1 与
> 标准库 `json` 经普通 AV 入口真实运行后实测到的**支持边界**。

1. **索引值类别（既有 `py.getitem.v1`）**：`obj[k]` 的 `k` 可以是 int、文本字面量，或产生
   Python 对象的表达式（如 `row[slice(0, 3, 2)]`，`slice` 经 `use.py builtins: slice` 导入）。
   provider 侧一律 `obj.get_item(key)`，不按键类型分派。
2. **属性派生对象**：`a.shape` 的结果是普通 Python 对象（AV 侧 token），可以继续索引或调用
   （`shape[0].to(int)`、`a.sum()`）。属性结果不进入 Auto 值域，容器/记录仍不跨边界。
3. **标量与文本提取**：`.to(int)` 对 NumPy 整数标量、`.to(float)` 对 NumPy 浮点标量、
   `.to(bool)` 对 Python `bool`、`.to(str)` 对含非 ASCII 的 `str` 成立；
   `json.dumps(..., ensure_ascii: false)` 的 UTF-8 文本经 codepoint 文本通道逐字往返
   （上限仍是 256 codepoint）。
4. **异常类别**：provider 的 `record_py_err` 按类型 qualname 精确匹配——
   `json.JSONDecodeError` 不在类表内，归 10（other），不按 `ValueError` 子类归 5。未捕获时是
   `lang.error` 终态，不发布部分输出，`source_span` 是失败调用表达式的原源字节范围。缺
   NumPy 时 `py_import` 抛 `ModuleNotFoundError`（类 1），同样不跳过。
5. **证据**：`crates/auto-lang/test/cases/language/20_script/python-libraries.case.ad` 的 3 条 AV
   检查，由 `case-av-language-parity` 运行（Windows x64 / CPython 3.14.2 / NumPy 2.5.1）。

来源：[PLAN-1126](../../plans/archive/1126-ace-python-numpy-json-parity.md)。

## 普通 Auto 的冒号切片（PLAN-1127）

Python 对象的 `row[start:stop]`、`row[start:stop:step]` 以及省略槽位的
形式共享受检 `GetItem`。接收者和存在的槽位按源码顺序各求值一次。
省略槽为 Python `None`，CPython 的内建 `slice` 类型直接构造键。
结果仍是 Python 对象，可继续索引、调用和显式提取。视图和拷贝由接收对象的
Python 索引协议决定。显式 `row[slice(...)]` 继续使用对象键入口。

在原 `p967.frame/1` 上，冒号键以零位置参数及 `start/stop/step` 三个
有名槽位传给 `py.getitem.v1`。缺位置键的旧 provider 会拒绝此帧。切片键仅在
一次 CPython 取项调用期间持有临时引用，结果沿 PySession registry 管理。
Python 对象绑定重赋值须保持对象来源，裸标量、普通复合赋值和可写 Auto 单元格
捕获触发 `source.py-domain`。provider 准备缓存按 provider 与生成 shim
内容标识。Python ABI 日常测试要求已准备且身份匹配的描述符和 DLL。

索引失败保留原异常类和半开 UTF-8 字节范围，覆盖接收者开头（含括号）
至本次右方括号。接收者或槽位先失败时保留其内层失败范围。
来源见 [PLAN-1127](../../plans/archive/1127-ace-python-object-slice-syntax.md)。

## 运行时浮点实参（PLAN-1129）

Auto → Python 的浮点实参不再限于字面量。`float`（f32）与 `double`（f64）值可以来自
参数、运行时计算、变量重赋值、函数返回或 `.to(float/double)` 的提取结果，用在受检调用的
位置槽与具名槽；索引键与二元运算的操作数走同一编码。Python → Auto 的 `.to(float/double)`
出站合同不变（非正规/非有限值仍在 provider 侧具名拒绝）。

**线路**。带用户值的帧（`py_call`、`py_getitem`；`py_binop` 自 PLAN-1137 起改用
`p967.frame/3`，见下文《反向算术与双端分派》）使用 `p967.frame/2`，它是
`/1` 的超集，布局相同：

- `d <len>\n<w2> <w1> <w0>\n` 是 f64，`f` 同形而是 f32；位型按 21/21/22 位自高位拆成三个
  无符号十进制字，每字有界且是最短形式（`0` 单独一位，或首位不是 `0`），故一个值只有一种
  编码。`f` 的 payload 还要求高 32 位为零（`w2 == 0` 且 `w1 < 1024`）：这是规范编码的一部分，
  超出即拒绝而不是截断成 f32。畸形 payload 是具名 `foreign.frame` 拒绝，派发前生效，接收者、
  位置与具名三个值槽一视同仁，原因字符串在两个实现里相同；拒绝消息带帧版本
  （`p967.frame/2 rejected: <原因>`）。AV 校验器与生成的 shim 解码器是同一字节集的双实现，
  `f` 的这条上界与前导零的拒绝在两处同时生效；两者各自对同一张样本表
  （`crates/auto-bindgen/src/frame_wire_samples.rs`）受测。长度与计数字段接受前导零和前导负号，
  那是 `/1` 布局的既有行为（D-1129-10），不在这句话的范围内。
- `/2` 帧中的 `t` 恒为文本。普通文本 `"F:1.25"` 不再被当作浮点（此前 AV 与 A2PY 在这一点
  上不一致）。
- `/1` 帧保留五种标签与 1026 的 `F:<decimal>` 字面量解码，供旧发射件使用。不带用户值的帧
  （导入帧、仅接收者的提取帧）仍为 `/1`。解码模式只由帧版本决定。

**发射**。浮点字面量在编译期即为静态 typed 文本，运行期零成本。其余浮点是对冻结 helper
`__py_chunk_d(v)`/`__py_chunk_f(v)` 的一次普通调用，因此操作数恰求值一次并保持源序；Auto
浮点实参的一元负号随操作数表达式一起求值，`-rate`、`-(-seed)`、关键字槽里的 `-two` 到达
Python 时已取反。
helper 以普通 Auto 算术读取位型；唯一无法用源码表达的一步——`-0.0` 的符号位——由
`__py_sign_bit(v)` 提供，lowering 内联发射，不新增 MIR 指令或 wire tag。解析器只在冻结 helper
`__py_chunk_f64` 的函数体内放行这个名字：用户在源码里调用它按未知被调方拒绝，两端一致（它与
1026 的两个重建 intrinsic 一样不属于用户可调用的语言面）。共享事实把每个
浮点操作数记为 `Float`；只有字面量才带字面量值，对局部变量的读取一律不带，这修掉了
重赋值后仍传初始化字面量的旧缺陷。

**值合同**。有限数（含次正规）与有符号零逐位保留；`+/-inf` 逐位保留；NaN 以 NaN 通过，
AV 传规范静默 NaN（`0x7FF8000000000000`、`0x7FC00000`），不主张 payload。

**能力与兼容**。`py_call`、`py_getitem` 的注解升为 `frame=p967.frame/2`，同时接受两个
版本（`py_binop` 当时同样升到 `/2`，PLAN-1137 起为 `/3`）。注解是 provider manifest 内容的一部分，因此接口身份随之变化：

| 场景 | 承载机制 | 结果 |
|---|---|---|
| 旧工件（`/1` 帧）配旧 provider | 代码未动 | 按原样运行 |
| `/1` 帧字节到达新 provider | 解码器同时接受两版，旧解码只按帧版本选择 | 值与原先相同 |
| 新工件配未声明 typed 帧的 provider | stub 表按接口身份查找 | 用户调用前具名 `foreign.signature` |
| 已准备的 provider 闭包过期 | 戳记核对 provider 摘要、shim 摘要、rustc 身份与 DLL SHA256 | 具名 `foreign.prepared` |
| SDK 运行兼容 | 逐符号签名哈希对带帧声明纳入帧版本 | `m2build.compat.symbol-signature` |

未带 `use.py` 的程序不注入浮点 helper，不产生 `/2` 帧。A2PY 不在此列：它的逐步 f32 舍入与
运行时身份变化不以 `use.py` 为条件，见 [A2X 规范](../auto-a2x/python-ecosystem-integration.md)。

**证据**。语料 `crates/auto-lang/test/cases/language/20_script/python-float-args.case.ad`（十四个
Case，含取负实参），参考见
[原生参考目录](../../../crates/auto-lang/test/cases/ace-m2/python-1129/README.md)；
`ace-abi` 的 `py_float_1129` 覆盖 typed 帧的精确值、非规范 payload（`f` 的高位、前导零）在三个
值槽的拒绝与兼容身份；`ace-av-core` 的 `frame_wire_1129_tests` 与 `auto-bindgen` 的
`frame_shim_prelude_tests` 把同一张样本表分别跑过校验器和解码器。

**已知边界**。普通语言入口的执行墙钟预算为 2 秒，含 torch 导入；训练类 Case 在机器有
其他构建时可能超预算，须在空闲环境隔离重放，不改预算。1026 产品入口与 978 的 Aggregates
语法不解析 `.to(str)`，也不解析同一实参列表中紧随文本字面量的浮点字面量，二者均早于本计划。

来源见 [PLAN-1129](../../plans/archive/1129-ace-python-runtime-float-arguments.md)。

### 带符号整数与混合程序（PLAN-1133）

- 位置和关键字实参都接受运行期 `int` 的完整 i32 范围。AV 以有符号十进制生成现有 `i` 帧，
  从实际 payload 的字节数填写长度。两端用 `repr(a - b)`、`repr(-n)`、最小值
  `-2147483648` 和 `round(2.5d, ndigits: -digits)` 验证。
- 对 Python 对象直接使用一元负号，在绑定阶段报告 `source.py-domain`，位置指向取负表达式。
  这覆盖绑定的对象、属性、Python 调用结果和取负链。可先显式提取再取负，如
  `-(o.real.to(double))`。
- `use.py` 可以与 Auto List 的 `map`、`filter`、`find`、`any` 和 `all` 同用。
  回调参数按 List 元素类型绑定，并遵从该方法的返回类型和短路规则。

共享正例和绑定拒绝见 [混合程序用例](../../../crates/auto-lang/test/cases/language/20_script/python-mixed.case.ad)。

## 反向算术与双端分派（PLAN-1137）

Python 对象在 `+ - * /` 的**任一侧**都受检准入（此前只在左侧，右侧单独出现是具名拒绝）。
两端消费同一份共享事实，由 CPython 数值协议选择方法。Auto 原生内建与 PLAN-1136 的扩展
运算方法保持各自准入：两侧都不是 Python 对象时，绑定与原先相同。

**准入与顺序**。任一操作数是 Python 对象时，整个运算进入 Python 域。另一侧沿现行封送范围
过界：`int`、`f32`/`f64`（含运行时值）、文本、字面量 `bool`、Python 对象；其余值类是具名
`source.py-domain`。左值和右值各带自己的源范围，按源序各求值一次，左值失败则右值不求值。
前端不交换操作数，也不把减法、除法改写成反向调用。Python 兼容的 `nil`/动态类型守卫先于
本准入；其余 Auto 运算改写（文本查找下标、内建运算符、1136 扩展方法）后于本准入，因此文本
左操作数保持为文本。`%`、比较与其他运算符对 Python 对象仍是具名 `source.py-domain`。

**线路**。`py_binop` 独用 `p967.frame/3`：值词表同 `/2`（`d`/`f` 是 typed 浮点，文本恒为
文本），但**没有接收者**——`r n 0`，然后 `p 2`（位置 0 是左值、位置 1 是右值），再
`k 1`（`op` 为 `add`/`sub`/`mul`/`truediv`）。帧头是新的线路版本：旧准入与旧 shim 解码器
不含它，按 `bad magic/version header` 具名拒绝（现行实现对 `/4` 的拒绝即此行为）；声明里
的未知注解是 `rust-import.frame`。AV 校验器与生成解码器仍对同一张样本表受测，`/3` 的
接受与拒绝样本在表内。

**分派**。provider 把两槽按原顺序交给 CPython 数值协议（`PyNumber_Add`、`PyNumber_Subtract`、
`PyNumber_Multiply`、`PyNumber_TrueDivide`），每次调用等价于原生中缀表达式 `lhs op rhs`。
解释器决定运行 `__add__` 还是 `__radd__`；右操作数是左操作数类型的真实子类且覆盖了反向
方法时，先试其反向实现；`NotImplemented` 由解释器内部消费并落到下一候选，同类型的两个实例
之间不反射；候选穷尽时抛出真实的 `TypeError`。方法自身抛出的异常原样传播，不触发反射。
Auto 标量在左侧没有 Python 正向方法，解释器直接调右对象的反向方法。操作数引用由本次调用
持有并释放（非对象值是调用内的临时对象，对象是登记项的新强引用），都不占 token；只有结果
被登记。

**错误**。未捕获时是语言错误终态（`lang.error`，分类 `python.<class>`：`TypeError`=3、
`ValueError`=5），范围是实际失败表达式的半开 UTF-8 字节区间；嵌套的左表达式先失败时报告
内层那个。已捕获时处理器运行一次。与 PLAN-1110 的合同一致，两端对同一份源码报告同一分类
和同一范围。

**能力与兼容**。

| 场景 | 承载机制 | 结果 |
|---|---|---|
| 旧工件（左对象 `/1`、`/2` 帧）配新 provider | `py_binop` 按帧版本分支，`/1`、`/2` 保留原 dunder 直调 | 与原先相同，含把 `NotImplemented` 当结果持有 |
| 新工件（`/3` 帧）配未声明该帧的 provider | 帧注解是接口身份，stub 表按身份查找 | 用户调用前具名 `foreign.signature`，不到达 Python |
| `/3` 帧带接收者、位置参数不是两个、操作字越界 | provider 域拒绝（类 20） | 具名失败，不登记任何值，会话可续用 |
| `/3` 帧的操作数 token 已失效 | 登记项查找失败 | 具名失败（类 9，`py.dead-object`） |
| 中立契约 | 内容版本 `p1107-py-ops-v3` | 缓存与准入身份随之换代 |

**夹具导入**。分派矩阵需要带事件记录的确定性类（`ace-m2/python-1137/pyops_1137.py`）。
AV 的内嵌解释器是宿主基础设施，可能已被更早的会话初始化，所以 lane 测试不依赖启动环境
变量，而是在同一会话上先运行一条 `use.py sys: path` 程序把夹具目录追加到 `sys.path`。

**证据**。语料 `crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad`
（十九个 Case），参考见
[夹具与参考目录](../../../crates/auto-lang/test/cases/ace-m2/python-1137/README.md)。
`ace-abi` 的 `py_binop_1137` 经普通语言入口覆盖 torch 双侧与运行时左值、分派矩阵、已捕获与
未捕获错误的类别与范围、接口身份、旧帧保留与畸形 `/3` 帧；`ace-av-core` 的
`version_three_admits_the_two_slot_protocol_frame` 与 `auto-bindgen` 的
`version_three_decodes_the_two_slots_and_keeps_the_version` 把 `/3` 样本跑过校验器和解码器。
PLAN-1136 保留的右侧拒例（`1.0 + x1`）以同一份源码转为反向成功见证（输出 `3`）。

**已知边界**。语料运行器的 torch 例受 2 秒墙钟预算约束（同 PLAN-1129 的 `torch-lr-computed`）。

来源见 [PLAN-1137](../../plans/archive/1137-ace-python-reflected-arithmetic.md)。
