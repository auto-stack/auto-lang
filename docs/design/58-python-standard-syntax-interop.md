# Design 58：ACE Python 互操作与标准 Auto 语法

> 2026-11-25 · target-state r11。本版优先让日常 Auto 代码通过 ACE AV＋PyO3 直接调用 Python 库，缩短从修改到验证的时间。A2PY 保留同源运行和兼容验证入口，现行交付见 [Python 生态规范](../specs/auto-a2x/python-ecosystem-integration.md)。未来张量框架与同源原生发布见 §10–11。共享算术绑定与 Python 反向运算分别由 [PLAN-1136](../plans/1136-ace-arithmetic-operator-overloads.md) 和 [PLAN-1137](../plans/1137-ace-python-reflected-arithmetic.md) 承担，见 §12。

## 1. 目标与当前事实

Auto程序直接写`use.py`、`model(x)`、`optimizer.step()`、`prediction.shape`、`prediction[0]`和`loss.to(float)`，应用作者不用手写`py_call/py_getattr/py_float`。同一份标准Auto源码应由ACE统一前门检查，经AV或新A2PY真实运行，以CPU PyTorch训练作为首个完整工程验收。

- [1026](../plans/archive/1026-python-interop-standard-auto-syntax.md)已交AV→CPython的标准语法切片和CPU训练，公开产品入口为`ace_abi::py_session::PySession`。具体支持与限制见[AV Python规范](../specs/auto-av/python-interop.md)。
- [1042](../plans/archive/1042-ace-a2py-stdlib-readiness.md)及[977](../plans/archive/977-ace-m2-other-targets.md)已交新`ace-a2x-python`后端及其有界扩面。[978](../plans/archive/978-ace-m2-build.md)已含AV/A2PY工程目标、分层缓存和SDK消费。参见[A2PY基础规范](../specs/auto-a2x/python-stdlib-readiness.md)、[M2构建规范](../specs/ace-migration/m2-build.md)。
- [1107](../plans/archive/1107-ace-python-av-a2py-integration.md) 已交同源 PyTorch CPU 训练。[1110](../plans/archive/1110-ace-a2py-python-exception-mapping.md) 对齐异常观测，[1126](../plans/archive/1126-ace-python-numpy-json-parity.md) 验收 NumPy 与 Python `json`，[1127](../plans/archive/1127-ace-python-object-slice-syntax.md) 交付 Python 对象冒号切片。覆盖矩阵以各计划实证为准。

## 2. 统一路线与交付边界

| 能力 | 已交基础 | 新增职责 |
|---|---|---|
| AV调用Python | 1026的PySession、967 shim/资源账、PyO3适配器 | 复用现有链；通用脚本/Python协议差额归1094，本计划消费所需正式切片 |
| 新ACE A2PY | 1042/977的Checked HIR→共享A2X→PythonTargetProvider/helper/真实OS Python | 1107补Python库互操作投影与运行，生成程序直接使用其Python解释器 |
| Python工程/SDK | 978已有`av/native/a2r/a2c/a2py`五目标工程层 | 1107在原m2-build接通AV/A2PY的`use.py`工程、依赖、缓存和分发验收；保留其余目标 |
| 其他目标调用Python | 各自原有合同 | 仍按原owner与实际义务承接，不能用本例代签 |

Python新增功能不再安排到旧AutoVM、旧`PythonTrans`上实现后再迁移；既有入口与退役义务按原计划处理。AV＋A2PY是两条共享语义的消费链，不把A2PY实现成AV包装器，也不把所有978功能改成只服务Python。

## 3. 架构与信任边界

```mermaid
flowchart TD
    S[Auto源码与use.py] --> F[ACE统一前门与共享绑定]
    F --> H[共享受检Python操作与Checked HIR]
    H --> M[唯一共享HIR到MIR lowering]
    M --> V[AV受检执行与宿主准入]
    V --> C[967生成的C ABI shim]
    C --> R[Rust适配器内部PyO3]
    R --> P[嵌入式CPython与Python库]
    H --> X[共享A2X语义视图]
    X --> T[现有PythonTargetProvider与helper]
    T --> O[声明的OS Python直接调用Python库]
```

### 3.1 共享语义与目标消费

复用Schema/CST、绑定、类型/效果、Checked HIR及共享A2X，不建第二parser/typechecker或旧AST转译前门。1026 v1目前在`core/src/source/py.rs`做`use.py`结构预处理，并用受限`py_locals`识别Python域；这是已交切片事实，不能外推为任意i32都是句柄。1107须暴露/消费有来源的受检Python操作身份，不按内部函数名或torch变量名猜测，不把类型推导失败自动降为Python/Any。

`use.py module: items`建立明确导入来源；调用、绑定方法、属性、整数索引、命名/嵌套实参、Tensor运算与显式转换按共同语义投影。receiver与实参按源序各执行一次；别名、传参返回、分支循环消费通用值流规则。成员存在性、可调用性和动态属性在Python运行时按协议判断，不要求静态扫描全PyTorch或`inspect.signature`，Python失败不回退Auto臂。

新增共享投影/target helper有实际契约变化时，由对应owner版本化；不重释既有ABI/AXPY/bytecode身份，也不为新能力无理由升全部wire轴。1094的AV-only阶段出口保持，本计划只接手自己已实际验证的A2PY检查。

### 3.2 AV：现有Rust适配器与PyO3

实际链为AV foreign stub→967自动生成的C ABI shim→非泛型Rust入口→`ace-abi::rustside::py_bridge`内部PyO3→CPython。产品入口`PySession`已存在于`experimental/ace/crates/abi/src/py_session.rs`；此前候选独立`python-runtime`包不是当前实施路径。AV不直接解释PyO3泛型API，应用不必另写`use.rs`、`extern`或私有manifest。

跨边界只传967明确的标量/文本/帧/opaque引用及结构化错误，不暴露Rust `String/Vec/Result`、trait对象、私有Dyn布局或`Py/Bound/Python` token。Rust panic及Python异常不能跨C unwind。共享HIR/MIR、`av-core`及中立foreign契约不依赖PyO3；适配器不反依赖AV执行器。967原F0有限标量并非完整Python接口，当前已交Python帧以AV Python规范为准。

普通无Python程序保留无需装配CPython的路径；CPython/PyO3及真实Py对象只进入显式Python构建/运行闭包。包依赖图仍须实际核验，Plan依赖图无环不能代替构建图无环。

#### 3.2.1 ABI、构建身份与独立分发

沿[Design41](41-interface-metadata-and-foreign-abi.md)、[Design56](56-ace-m2-ffi-and-native-stdlib.md)及[967](../plans/archive/967-ace-m2-host.md)，Rust库、生成shim及其Rust依赖一起按兼容工具链构建；对外版本化C ABI可独立于AV宿主的rustc分发。`extern "C"`规定调用约定，实际跨界的结构/枚举必须使用声明的C兼容布局；不是把全部内部Rust类型简单标成`repr(C)`。

BuildIdentity精确记录源码、编译器、配置、target、生成器等构建输入；RuntimeCompatibility核目标平台、ABI域、接口版本/语义、布局、资源和实际runtime依赖；ProviderSelection另核工件pin、授权与选择。源码构建更换rustc需重新构建受影响Rust库＋shim，不能复用旧构建缓存；只升级宿主rustc不自动使一个C ABI兼容的已发布provider失效。反之，不同target、破坏性接口变化、缺失运行依赖或失配pin必须拒绝。

稳定C ABI不保证任意CPython ABI、free-threaded配置、torch/native库版本互换。解释器/session/provider代次及原资源pin仍有效，ABI兼容的新adapter不能接管旧Py对象。动态包正常调用无需Rust源码/rustc/Cargo，但需要声明的运行依赖；静态库仍需重新链接，任意`rlib`/Rust ABI `dylib`不因此获得稳定分发保证。

### 3.3 A2PY：直接运行Python协议

使用现有`experimental/ace/crates/a2x-python`的`PythonTargetProvider`、lower/print/runtime/ports及目标中立store。生成物在声明的Python解释器中执行导入、调用、属性、索引和对象协议，保留Auto数值、错误和显式资源语义。

Python库互操作不需要Python→Rust/PyO3→第二个嵌入式CPython；普通Python对象直接由当前解释器持引用。现有`foreign_bridge.rs`的`ctypes`/C shim是C/Rust外库路径，继续复用，但它不是`use.py torch`已运行的证据。生成端须保留受检操作来源与准入，不按源文本替换torch业务。

### 3.4 数据、对象身份与Meta

两条路径有不同的宿主表示，但共同保持对象identity、别名、可变属性和计算图。AV调用有参数校验、标量封送及引用开销；不是每次调用复制Tensor载荷。

| 数据 | AV→Python | 生成Python程序 |
|---|---|---|
| 精确标量/文本 | 按已支持值域、位宽、编码和预算转换，可能复制/分配 | 按Auto语义helper转换；不能直接套Python无限整数/除法语义 |
| Auto容器输入 | 明确支持域与结构化物化；反复传入可能重复转换 | 明确值快照/共享规则，不能把Auto容器隐式变成不同别名语义 |
| Tensor/model/optimizer/Python容器 | 受管opaque引用，适配器取原Py对象；不自动clone/tolist/numpy或搬storage | 当前解释器的真实Python对象引用，无需新增Rust句柄表 |
| `.to(float)`/显示/shape | 显式读取小值/文本/元数据；不改变Tensor dtype或截断计算图 | 同一语言意义，经Python协议/必要helper完成 |

例如`x`在Python侧由arange/reshape/除法产生，60轮`model(x)`复用它，`backward/step`在PyTorch内部执行；`.to(float)`只提取标量。最初从Auto数组构造Tensor仍可能复制，Python运算自身也可能分配。不承诺通用NumPy/DLPack零复制共享内存；该能力另需关闭pin、dtype/stride、可变/逃逸及设备协议。

AV沿967的唯一资源授权/owner/generation/pin账本，适配器私有payload持真实Py对象，不再造平行授权账本。token不等于裸地址，token相等不能代替Python `is`。校验并pin后再执行Python/析构，不在全局账本锁内进入用户代码。A2PY沿原helper/finally确定性释放Auto owned资源，不以Python GC替代显式资源清理；释放自有Python引用不承诺销毁仍被Python持有的对象。

| Meta职责 | 权威与边界 |
|---|---|
| 静态类型/操作/效果/ownership | 共享受检事实与967描述符；不是全PyTorch成员镜像 |
| AV资源身份/代次/解释器/存活/pin | 967账本；type_name/shape不能恢复权限 |
| Python成员/callable/类型显示/错误 | 对应解释器按需调用协议；getattr可能有副作用/异常且只执行一次 |
| Tensor shape/dtype/device/stride | 显式动态观测，不用陈旧缓存直接解引用storage |

普通opaque调用不必先查TensorMeta。缓存保存声明、内容和依赖身份，不保存活对象地址/引用或旧授权；恢复重验，活对象freeze仍拒绝，不引入pickle。异常/用户span消费共同错误模型，公共print沿既有console；没有Python专用输出旁路。

### 3.5 环境与资源支持矩阵

AV既有基线是Windows x64、普通GIL CPython3.14、PyO3 0.29.3、CPU torch2.14；其具体ASCII显示、浮点及帧上限见AV规范。它们是v1支持限制，不要求A2PY故意复制这些限制。1107实施入口须冻结共同必验、目标独有、待上游与环境条件，列明额度及越界类别；本计划必验不能降为NA。

仍以受信任进程内Python/CPU同步训练为本工程边界。AV session释放自有引用，不每次Py_Finalize再初始化；不承诺长native调用可在进程内抢占或回滚Python副作用。Torch内部allocator不冒称已被AV精确计量。跨线程回调、async、GPU、多租户模块隔离及native崩溃隔离不由本例代签。Windows不跑Linux/WSL腿，交专用Linux环境核验。

### 3.6 Python 对象的冒号切片

[PLAN-1126](../plans/archive/1126-ace-python-numpy-json-parity.md) 已在 AV 和 A2PY 验证 `row[slice(0, 3, 2)]`。现有 Auto `s[start..end]` 已支持普通文本等适用接收者，CST 将它投影为 `.slice(...)`，省略起点时传 0。`base[key]` 沿当前类型选择索引协议。

[PLAN-1127](../plans/archive/1127-ace-python-object-slice-syntax.md) 在同一后缀语法交付 `row[0:3:2]`、`row[:3]`、`row[2:]`、`row[:]` 和 `row[::-1]`。共享前门保留独立的可选槽位与原始范围，对已绑定为 Python 对象的接收者准入。接收者与存在的槽位按源码顺序各求值一次。两端从 `GetItem` 的三个槽位创建 Python 内建 `slice` 键，省略槽位传 `None`。AV 结果沿 PySession 持有，A2PY 使用原生引用。原有点点语法和普通索引保持已有合同。已交单轴读切片，可与普通索引链式组合。

NumPy 和 CPU PyTorch 用一份 Auto 正例在两端实跑，与独立手写 Python 逐项对照。NumPy 已验负步长倒序，PyTorch 的负步长与两库的零步长在冻结版本触发 `ValueError`。沿 [PLAN-1110](../plans/archive/1110-ace-a2py-python-exception-mapping.md) 观测原类、捕获结果或失败退出，以及从本次接收表达式开头到右方括号的原 Auto 字节范围。内层操作先失败时取内层位置。[Python 生态规范](../specs/auto-a2x/python-ecosystem-integration.md)

## 4. 职责、接口与依赖闭合

| owner | 已有/承接职责 | 1107边界 |
|---|---|---|
| [964](../plans/archive/964-ace-m2-dynamic.md)、[965](../plans/archive/965-ace-m2-control-effects.md) | 通用值流、可调用值、控制/错误与清理 | 消费通用事实，不重建Dyn/闭包/异常执行器 |
| [967](../plans/archive/967-ace-m2-host.md) | 统一FFI/ABI、provider、授权、资源生命周期、生成shim | 复用现有Python适配器；不建Python专用Rust importer/Meta/账本 |
| [1026](../plans/archive/1026-python-interop-standard-auto-syntax.md) | AV Python操作、PySession、训练历史基线 | 保留冻结记录，不把归档示例改成新验收 |
| [1094](../plans/archive/1094-av-parity-script-and-python-protocols.md) | AV-only脚本/对象协议及标准源面补齐 | 正式最小切片→1107；不令1094等A2PY/SDK后才交AV |
| [1042](../plans/archive/1042-ace-a2py-stdlib-readiness.md)、[977](../plans/archive/977-ace-m2-other-targets.md) | 现有新A2PY目标、helper/store/运行与有界扩面 | 在原后端增Python生态消费，不重做后端 |
| [978](../plans/archive/978-ace-m2-build.md) | 工程、分层身份/缓存、装配、可重定位SDK | 在原工程层增加Python实际依赖/运行闭环，不复制loader/store |
| [947](../plans/archive/947-ace-stdlib-console-and-resource-host-contract.md)、[972](../plans/archive/972-ace-m2-stdlib-core.md) | 公共输出与标准库 | 消费原接口，不接管完整IO/格式化库 |

依赖是已交底座＋1094所需正式切片→1107→产品/发布认证，不增加上游对1107的反等。Plan依赖表记录owner，不机械等待1094整包归档；具体符号、语义、错误/资源/清理和适用验收必须有正式合入身份。1094共同源病例仍保留逐check阶段选择，1107只在接手并真跑A2PY后打开对应检查。

1107的IF-AV/IF-PY-SEM/IF-A2PY/IF-BUILD/IF-CASE分别关闭源面与PySession、共享受检身份、目标投影、工程消费、同源作者与check选择。接口不足交原owner，不偷补通用设施，也不用元数据DAG无环代替真实数据流/包依赖核验。

## 5. 同源PyTorch验收

[1107 §5.1](../plans/archive/1107-ace-python-av-a2py-integration.md#51-首个同源工程)冻结原始标准源码：Linear＋MSELoss＋SGD、seed=0、CPU、60步，保留`SGD(model.parameters(), lr: 0.1)`、`while`、普通`fn main()`及标准浮点形式。AV/A2PY不可各有一份语法改写版，缺源面正式消费1094修复。

三方真实运行（AV、新A2PY、独立手写Python）比较60个有限loss、首步梯度、最终参数/预测与shape，loss下降且<1、shape=[4,1]；同环境/dtype并计Auto浮点舍入，`rtol=1e-5, atol=1e-6`，不承诺跨torch版本随机初始化相等。1026已交只是基线，不代本轮双端验收。

还须验证一次求值/kwargs/嵌套实参/绑定/值流、非法近邻、异常/位置、对象identity/别名、显式标量后计算图、动态property/shape、失败后仍可用及最终owner/finally清理。深拷贝错误控制必须红，不靠桥自报copy_bytes=0或数值相等证明共享。AV资源权限与A2PY原生对象分别有真实观测，不共用一个虚假PASS。

真实路径沿公共源→受检语义→目标→运行→978工程/SDK；emit/快照/typed fixture或旧链相等均不替代执行。固定职责组已有`ace-python`、`ace-a2x`、`ace-m2-build`，共享改动补真实消费者组。准确命令、支持环境和新增case由未来任务落实，本轮不创建测试资产或运行功能探针。

## 6. 978工程、缓存与分发

复用原`ace-m2-build`与`ac-build`，分别装配AV的PySession/provider/嵌入解释器和A2PY生成文件/helper/声明的OS Python。纯Python库的A2PY包无需强制携带AV、PyO3或Rust工具链；其C/Rust外库仍带实际需要的967 C ABI provider。CPython/torch/native依赖须声明，不能用“无需编译器”推成“无需运行依赖”。

保持BuildIdentity、RuntimeCompatibility、ProviderSelection分账，以及精确pin、CURRENT原子保旧、lease与恢复重验。源/helper/语义/目标生产者变化按实际读取失效；Auto body变化不重编未变Rust宿主/provider。解释器与包解析身份必须区分构建读取和运行条件，ABI兼容不等于可错命中缓存。纯emit不执行torch，解释器版本探针和真正训练运行计数分列。

必须经既有工程与`ac-build run --sdk`真实消费，验证冷/暖/编辑/依赖变化、撤权恢复、移至异根且无开发树/Rust构建工具仍能按声明运行；缺文件/helper/解释器/torch/DLL、错ABI/pin须具名失败。run缺环境不充PASS；旧978其他目标原适用回归保留。

## 7. 难度与修订历史

当前已不是从零接Python：AV适配器、新A2PY及978工程层都有基础。主要难点在共享受检Python身份、完整源面、两目标的值/资源/错误一致性，以及依赖与缓存/SDK闭环，属于中等偏大的集成工作。直接导入和调用容易；不靠名称猜测、不破坏Auto语义且能独立分发需要完整验收。1107先做有界接口/可行性核验，缺口归原owner，再实施和独立复审。

- r1（2026-11-13）：旧AutoVM/a2py标准语法收口初稿，未实施。
- r2（2026-11-13）：改为ACE先交AV训练，明确964/967/965/输出职责；当时新A2PY另行规划。
- r3（2026-11-13）：补shim→Rust→PyO3、逐类封送/opaque引用、资源/Meta及独立反例。
- r4（2026-11-13）：补Rust库＋shim联合构建、C ABI独立分发及构建/运行身份分离。
- r5（2026-11-14）：对齐1042/977当时基础与扩面排程，仍保持1026的AV-only切片。
- r6（2026-11-19）：按用户最新方向统一ACE AV＋A2PY，引用已归档1026/1042/977/978实际基础；1107承接生态与工程差额，1094 AV-only不反向阻塞。此次仅文档，未来按真实交付沉淀Specs，不改历史验收或宣称功能已通过。
- r7（2026-11-23）：同步 1107/1110/1126/1127 的已交状态。新增 1129 的运行时浮点计划、后继次序与可选 C ABI 优化设计。
- r8（2026-11-24）：登记 Auto 原生张量与训练方向，确定 LibTorch 为首个执行后端、ACE 负责张量图编译，并同步 1129 归档。
- r9（2026-11-24）：确立本版直接调用 Python 的开发优先级，将原生张量框架与同源原生发布列为两条未来路线。
- r10（2026-11-25）：登记 ACE 共享算术绑定、Auto 扩展操作符和 PyTorch 梯度回归。Python 反向运算留独立后继。
- r11（2026-11-25）：登记 PLAN-1137 的双侧操作数、CPython 反向分派及同源验收，与 1136 单向交接。

## 8. Python 后继路线

本版先把 ACE AV＋PyO3 的直接调用用于日常开发，按实际代码的缺口补齐调用、错误诊断与运行环境。对 PyTorch，已交 AV/A2PY 用例继续作为兼容基线与原生训练的独立参考。§9 的热路径试点和 §10–11 的原生路线安排在后续版本，按各自的需求与验收推进。

| 状态或顺序 | 工作项 | 进入条件与验收 |
|---|---|---|
| 已交 | [1129 运行时浮点实参](../plans/archive/1129-ace-python-runtime-float-arguments.md) | 承接 1127。AV 与 A2PY 支持 `SGD(..., lr: rate)` 等运行时浮点实参，以已归档验收与现行规范为准。 |
| 1 | AV 通用 Python 桥接量测与优化 | 用已交同源用例取得端到端分账。若实参打包或边界次数是瓶颈，独立评估减少打包、`vectorcall` 或现有批量 API。以 A2PY 作为原生 Python 运行对照。 |
| 2 | 显式 CPU 缓冲区借用 | 量测若显示数组复制或逐元素跨界有实际成本，另立 NumPy CPU 只读借用计划，首批限定连续布局和具体 dtype。先验 owner、长度、shape、stride、对齐、只读和异常释放，再评估非连续或 PyTorch DLPack。 |
| 3 | 已知库的原生快路径试点 | 以现有桥接为基线。访问真实存储的试点消费缓冲区合同。选择一个公共原生入口、一个受限输入合同和一个真实工作负载。优先选公共接口和语义可验证的 NumPy 候选，并与优化后的桥接比较。 |

语义扩面按实际调用需求选择。多维逗号切片、Python 对象迭代与 Auto 容器互转各自需要独立的值和错误合同。AV 可先优化内部执行。A2PY 直接调用其解释器中的库，可按自己的基线验证优化。性能项沿独立验收推进。

## 9. 已知 Python 库的 C ABI 快路径

此节适用于运行时仍从 `use.py` 调用的程序，可按瓶颈逐项验证原生快路径。§11 的发布配置将覆盖整个待发布程序的执行与数据路径。§10 的 Auto 张量 API 可以使用独立的 LibTorch provider，定义自己的受检算子、句柄和训练语义。

### 9.1 能省下的成本

AV 的 `py_call` 当前从帧解包参数、解析 Python 句柄，并为通用调用构造 `PyTuple/PyDict`。对小算子和密集调用，装箱、属性查找、解释器调用、句柄与边界成本占比可能较高。直接进入公共原生入口可以省其中一部分。大量时间已花在 NumPy/PyTorch 内部计算的调用，例如大矩阵乘，是否加速主要看被省开销的占比和新增的检查或复制。A2PY 已在同一 Python 解释器中执行生成代码，比较时用其自身基线。[AV provider](../../experimental/ace/crates/foreign-contract/py/py_bridge_provider.rs) · [CPython 调用协议](https://docs.python.org/3.14/c-api/call.html)

| 入口类型 | 能复用的公共接口 | 实际边界 |
|---|---|---|
| 通用调用 | CPython `vectorcall` 可以避免调用方预建 tuple/dict 的部分成本。 | 仍执行同一个 Python callable。原型先核当前 PyO3/CPython 已使用的优化及不同调用形态的实际成本。 |
| NumPy 对象 | NumPy 公开 C API 提供部分数组操作，经 `PyArray_ImportNumPyAPI` 取得接口。 | 仍消费 CPython/NumPy 和真实对象。独立 C 数值库可经 ACE C FFI 调用，但须逐项证明 dtype、广播、布局、错误及结果归属等适用语义。 |
| PyTorch 张量 | 可评估 LibTorch 已声明稳定的 C++ API 子集，由实现该调用的原生库和 C ABI shim 共同构建。 | 稳定范围受上游接口限定。Python 张量的受支持身份转换/借用必须另证。Autograd、dispatch、hooks 或随机状态参与的调用留在原有路径，直到有等价性证据。 |

[NumPy C API](https://numpy.org/doc/stable/reference/c-api/array.html) · [PyTorch Stable C++ API](https://docs.pytorch.org/cppdocs/api/stable/) · [LibTorch 构建与分发](https://docs.pytorch.org/cppdocs/installing.html)

### 9.2 选择、失效与数据归属

- 首个试点由工程显式启用并声明单个受检调用映射。执行前核实际 callable 身份及已声明版本、对象精确类型、设备、dtype、shape/stride、参数和上下文。语义判断应覆盖该调用涉及的子类、NumPy 协议重载、PyTorch dispatch/autograd 与运行时替换。无法证明时在执行任何原生副作用前走普通 Python 调用。已经开始执行的路径保留自己的实际结果或错误，避免从异常回退再次执行。自动不声明选择需另有可靠的绑定和失效证明。
- 沿 967 生成接线与 C ABI，向 ACE 暴露版本化签名、明确的 owner/借用和错误合同。沿 978 分开记录构建输入、运行兼容和实际工件选择，绑定平台、CPython/包或原生库 ABI、具体接口、授权及代次。C ABI shim 隔离编译器边界，对外兼容仍取决于被包装库的真实 ABI 和运行依赖。运行期只缓存可重验身份，不把 Python 对象地址、内存指针或旧授权持久化。
- AV 的 Python 对象已能跨调用用句柄持有。只有当数据本身要跨界读写时才引入显式借用。CPU NumPy 可评估 `Py_buffer`，生命周期必须覆盖调用并在成功或失败时释放 exporter 引用。PyTorch 后续可单独评估 DLPack 的设备、stream、所有权、deleter、只读和别名语义。能力不匹配时按显式接口要求选择合法复制或拒绝，原生代码不得从不稳定的 Python 私有对象布局解引用数据。[CPython 缓冲区协议](https://docs.python.org/3.14/c-api/buffer.html) · [PyTorch DLPack](https://docs.pytorch.org/docs/stable/dlpack.html)

### 9.3 量测与取舍

先定输入和环境，测短小调用、实际批量调用及 1107 CPU 训练基线，至少同时报告热路径单次延迟和端到端总时间。冷启动、import、预热、切换/回退检查与 steady-state 单列。记录真实 FFI 次数、已观测打包与复制量、dtype/布局、库和线程配置。常规桥接、改良桥接、可选原生路径及独立 Python 各有实际运行记录。可选原生试点的对照需要确认实际命中了该路径，并覆盖替换 callable、子类、布局或版本失配时的原路径选择。

只有可重复的工作负载收益和语义等价同时成立，才扩大快路径支持面。若主要成本来自 Python/原生包的实际计算，优先增大每次调用的工作量或调用库已经提供的批量接口。收益与等价均须由实施阶段实测，当前为目标设计。

## 10. Auto 原生张量与训练框架

长期目标是让模型、训练和推理程序用 Auto 编写，并在无 Python 环境中构建、运行和分发。首个执行后端复用独立 LibTorch 的成熟算子和自动求导。Auto 定义框架的公开语义，ACE 逐步接管张量图编译。Candle 和 Burn 可作为框架 API 与后端组织的参考，首期性能基线直接使用相同构建的 LibTorch。[LibTorch C++ 前端](https://docs.pytorch.org/cppdocs/frontend.html) · [Candle 后端](https://github.com/huggingface/candle/blob/main/candle-book/src/guide/installation.md) · [Burn 后端](https://burn.dev/docs/burn/index.html)

| 层 | 初期职责 | 扩展方向 |
|---|---|---|
| Auto 框架 | 定义 `Tensor`、算子语义、模型、参数、优化器和训练循环。在 Auto 中实现首批模型与 SGD。 | 用真实模型推进模型库、混合精度、分布式训练和推理部署，逐项定义兼容面。 |
| LibTorch 执行后端 | 复用张量存储、设备分派、成熟算子和反向自动求导。ACE 经 967 的版本化 C ABI 调用 C++ shim。张量留在其设备，通过受检不透明句柄持有。 | 保留重算子的成熟实现。其他后端消费同一 Auto 张量合同，可按工作负载逐步接入。 |
| ACE 张量编译 | 从 Auto 的受检语义提取显式张量区域，建立包含操作、dtype、shape、stride、设备、别名和效果的图。 | 对可证明合法的子图做融合和特化，先接少量 Triton 生成的 kernel，再评估无 Python 的运行时编译。 |

### 10.1 执行与 ABI 边界

C++ shim 按选定 LibTorch 构建、平台与工具链编译，在一个 provider 内持有和释放张量，接收受检 dtype、shape 等元数据。张量句柄与 Python 对象句柄各自按所属会话管理。复制、设备迁移和主机标量提取通过明确操作发生，C ABI 只传句柄与约定数据。shim 将 C++ 异常转成 ACE 可识别的错误，沿 967 的资源和权限规则处理释放、失配和关闭。

采用 [PLAN-967](../plans/archive/967-ace-m2-host.md) 的 FFI/ABI 及 [PLAN-978](../plans/archive/978-ace-m2-build.md) 的装配和缓存规则，区分 shim 构建身份、运行时 LibTorch 兼容与 provider 工件选择。公共稳定 C++ API 覆盖的操作按上游保证处理，其余 C++ 调用由 shim 绑定所用 LibTorch 构建。ACE 对外 C ABI 的版本与底层 LibTorch C++ ABI 兼容范围各自核验。[Torch Stable C++ API](https://docs.pytorch.org/cppdocs/api/stable/) · [LibTorch 独立分发](https://docs.pytorch.org/cppdocs/installing.html)

### 10.2 建议交付顺序

1. **CPU 训练闭环。** 以 ACE AV 在干净环境构建并运行 Auto 版 `Linear + MSE + SGD` 为首个候选。使用独立 LibTorch 分发，训练进程运行所需的算子和自动求导均走原生后端。以固定输入和初始参数分别核对前向结果、首步梯度、逐步 loss、最终参数与预测。独立 Python/PyTorch 参考在验收环境运行，产物同时在没有 Python 解释器和 PyTorch Python 包的环境验证。保留原始用例作为同输入对照。
2. **张量图与融合。** 从有限、显式的推理区域开始，先验证 `relu(x * scale + bias)` 的单个 GPU 融合 kernel。第一步可在构建期使用固定版本的 Triton 工具链，运行时仅加载产物。形状、步幅、设备和别名假设失配时，执行前选择 LibTorch 逐算子路径。已发射的 kernel 沿其实际状态完成或报告错误。训练图的反向路径另验梯度、保存值和设备流规则，首版继续由 LibTorch 承担自动求导。
3. **无 Python 的动态编译。** 由 ACE 负责图提取、融合、特化、缓存和失配分派。使用带版本约束的 GPU 工具链接口，逐步接通运行时编译。构建期 Triton 生成、预编译产物的无 Python 运行、运行时无 Python 编译分别给证据。PyTorch 的 `torch.compile` 依赖 Python 侧图捕获和编译栈，LibTorch 复用的是执行能力。已有 AOTInductor 可作为产物部署的参考。[PyTorch 编译栈](https://docs.pytorch.org/docs/stable/torch.compiler.html) · [AOTInductor](https://docs.pytorch.org/docs/main/user_guide/torch_compiler/torch.compiler_aot_inductor.html)

CPU 闭环同时报告 Python/PyTorch eager、C++ LibTorch、Auto＋LibTorch 三条相同负载的结果，固定库构建、数据、精度和线程数，分开测宿主调度与库内计算。融合阶段再加入 `torch.compile`，记录首次编译和预热后耗时、实际算子或 kernel 启动数、中间存储分配和数据搬运。大型算子沿用相同内核时，收益主要取决于宿主调度占比。性能目标以实测为准。

以上是未来方向，具体实施合同另行立项。§8–9 的 Python 兼容性与优化可独立推进，原生训练和张量编译沿自己的交付顺序。

## 11. 同源开发与原生发布

目标是让作者维护一份 Auto 源码。日常开发以较短的周转时间调用真实 Python 库，发布时以受检操作映射切到可独立部署的原生库。首个发布试点可复用 §10 的 LibTorch provider 和训练用例。这条路线也适用于其他具有独立原生接口的库。

| 配置 | 执行路径 |
|---|---|
| 开发 | ACE AV 通过已有 PyO3/CPython 环境直接运行 Auto 的调用，使用 Python 库的实现和现有的异常、源码位置观测。 |
| 原生发布 | ACE 以 AOT 编译 Auto 控制流与胶水代码。每个已验证的库操作通过 967 的版本化 C ABI 接到匹配的 C/C++ provider。后续评估 JIT，为依赖实际 shape、stride 或设备的热点做特化。 |

### 11.1 操作映射与发布准入

两种配置消费同一份受检源语义。映射用明确的操作身份和适用范围绑定 Python 调用与原生入口，记录参数、默认行为、dtype、广播、视图与别名、设备、错误、效果和涉及的梯度语义。首批从 Auto 张量 API 已定义的操作开始，例如 `relu(matmul(x, w) + bias)`。库函数或方法的动态替换、子类重载和 Python 回调需要相应的等价证据。严格原生发布对没有适用映射或依赖 Python 的可达操作，在构建时报告原 Auto 调用位置。

发布产物沿 978 核对源和映射版本、shim 构建身份、原生库运行兼容与实际 provider 选择。AOT 先形成可复现部署基线。后续 JIT 的特化条件在执行前核对，失配时选择同语义的原生通用路径或具名拒绝。声明保留 Python 的混合配置应在依赖清单中显式记账。

### 11.2 数据路径和性能

发布配置从输入、中间值到输出均采用原生表示时，可省掉 Auto↔Python 及 Python↔原生库的对象封送。以 LibTorch 为例，张量由原生 provider 创建并持有，ACE 跨 ABI 传句柄与必要元数据，数据留在原设备。库所需的 dtype 转换、复制、设备迁移或同步仍按算子语义发生。若一段使用 Python 回调或 NumPy 的 `ndarray` C API，该段仍依赖 Python。无 Python 发布使用可独立装配的原生实现。[LibTorch 独立分发](https://docs.pytorch.org/cppdocs/installing.html) · [NumPy C API 初始化](https://numpy.org/doc/stable/reference/c-api/array.html#including-and-importing-the-c-api)

首个候选为同一份 Auto `Linear + MSE + SGD` 在开发配置和原生发布配置真实运行。固定输入与初始参数，对照 Python/PyTorch 与手写 C++ LibTorch，核对梯度、逐步 loss 和最终参数。同时验证发布物在无 Python 环境构建和运行，核实际加载依赖、跨 FFI 次数、数据复制、设备同步以及冷启动和预热后耗时。在底层内核、布局与调度粒度相同的条件下，以接近手写 C++ 的性能为验证目标。

## 12. 共享前端的算术操作符绑定

[PLAN-1136](../plans/1136-ace-arithmetic-operator-overloads.md) 首版覆盖二元 `+ - * /`。解析保留中缀结构、现有优先级、结合性和原始操作符范围。共享语义层可将 `a + b` 视为 `OperatorCall("+", a, b)`，以两个已受检的操作数统一选择目标。左右操作数按源序各算一次，AV、A2PY 与适用原生目标沿同一个已绑定结果降层。

| 操作数 | 绑定 |
|---|---|
| 已支持的基本类型 | 复用当前内建算术与底层指令，保留数值和错误语义。 |
| Auto 自定义 Tensor | 候选声明采用 `ext Tensor` 下的反引号运算符方法。绑定使用可见的接收者、运算符和右参静态类型。`Tensor + Tensor` 与 `Tensor + float` 可匹配不同方法，缺失或歧义指向原操作符。 |
| 现有 Python 对象域 | 左侧 Python 对象沿已交的 `PyOpFact::BinOp`。PyTorch 梯度由实际 Python 计算。 |

同源验收包含两个场景。自定义 Auto `Tensor` 用例验证四种扩展方法和选择。PyTorch 用例以 `x1=2.0`、`x2=3.0` 运行 `relu(x1 * x2 + 1.0)` 并调用 `backward()`，在 AV、A2PY 与独立 Python 上核对 `y=7.0`、`dy/dx1=3.0`、`dy/dx2=2.0`。

§10 的框架可消费共享绑定结果。框架、LibTorch 与张量编译按各自路线交付。

### 12.1 Python 反向算术

[PLAN-1137](../plans/1137-ace-python-reflected-arithmetic.md) 在 1136 已交的共享入口上，扩展二元 `+ - * /` 的 Python 域，允许右侧是唯一的 Python 对象。受检事实保源码左右值与各自范围，左右各求值一次。AV 按原顺序调用 CPython 数值协议，A2PY 消费相同左右事实执行原生中缀表达式。由 Python 决定正向、反向、真实子类覆盖的优先级及 `NotImplemented` 回退，最终失败沿 1110 保留原类和 Auto 源码位置。[Python 数值方法](https://docs.python.org/3.14/reference/datamodel.html#emulating-numeric-types) · [CPython 数值协议](https://docs.python.org/3.14/c-api/number.html)

同源验收覆盖减法、除法两种方向及副作用顺序，用原生 Python 核结果与实际方法事件。1136 按自己的范围维持现有右侧拒例，先独立复审和合入。1137 在其正式合入后接手该拒例，关闭新能力、版本兼容和双端验收。
