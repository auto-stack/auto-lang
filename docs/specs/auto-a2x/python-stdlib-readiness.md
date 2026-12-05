# auto-a2x-python 标准库后端与运行端口规约（PLAN-1042）

> **Status**: active（M2-A 标准库 Python 目标基础设施就绪） | 依据：[auto-a2x project](project.md)、[architecture](architecture.md)、PLAN-1042

本规约记录经 Checked HIR → 共享 `a2x-core` → `ace-a2x-python`（`TargetProvider`）→ 版本化运行 helper（`a2x_py_runtime.py`）→ 真实 OS Python 执行的标准库前置基础设施契约与显式边界。

## 1. 身份与分层契约

- **Crate 与隔离**：`experimental/ace/crates/a2x-python/`（包名 `ace-a2x-python`），只依赖 `ace-a2x-core` 与 `ace-core`；`ace-a2x-store` 保持目标中立，不静态依赖 `ace-a2x-python`（由 `boundaries` 机械断言）。
- **Provider 与生产者身份**：
  - `PY_BACKEND = "auto-a2x-python"`，`PY_STANDARD = "python3.11+"`
  - `PY_PRODUCER = "ace-a2x-python/modules/1"`（注册于 `semantics-contract::assembly::PYTHON_PRODUCER`）
- **Store 分层锚**：`AXPY1`（Scalar）、`AXPY2`（RecordText）、`AXPY3`（Collections），与 `AXR1..3`/`AXC1..3` 及 `AXS1..3` 完全隔离；支持 `RecordText` 与 `Collections` 的 `anchors_family` 及失败发布隔离（失格编排/校验失败不覆盖既有 `manifest.json` / store 状态）。
- **TestCase 与 Worker 通道**：
  - Emit recipes（spawn-zero，`execution_claimed == false`）：`ac-a2py/hir-scalar-emit-v1`、`ac-a2py/hir-record-text-emit-v1`、`ac-a2py/hir-collections-emit-v1`（worker op: `daily-emit-py`）。
  - Execution recipe（真实 OS Python，`spawned_python == 1`，`execution_claimed == true`，必携 `python_identity`）：`ac-a2py/hir-stdlib-run-v1`（worker op: `run-py`，以 `python -I -B a2x_main.py` 在隔离模式运行）。

## 2. 运行时值、文本、错误与显式资源契约

- **数值与控制流语义**：标量算术显式按 i32 范围检查与 C 截断除法/取余（`a2x_check_i32`、`a2x_c_trunc_div`、`a2x_c_trunc_rem`）；短路逻辑按惰性求值序降维；除零与溢出稳定触发 `A2xTrap`。
- **UTF-8 / 内嵌 NUL 与编码**：字符串/文本端口通过 `_decode_utf8_strict` 严格校验 UTF-8（非法字节稳定抛出 `A2xTrap("InvalidScalar", ...)`，禁止静默 lossy 替换）；bytes 与文本保真支持多字节与内嵌 `\x00`（如 `b"ab\x00cd"`、`"A中😀"`）。
- **确定性显式清理（零 GC 兜底）**：`A2xOwnedStr` 与 `A2xResourceHandle` 使用 `__slots__` 且禁止依赖 `__del__` 释放；生成的 `finally:` 块与句柄计数显式追踪分配/释放，重复关闭触发 `DoubleClose`，关闭后读取触发 `ResourceClosed`。
- **标准操作端口绑定**：`ports.rs` 与 `stdlib/contracts/operations.toml` 对齐，调用点经 `a2x_port_call` 校验端口版本、参数方向与依赖 digest，helper 严禁硬编码被测结果。

## 3. 准入否定控制与未交域边界

- **严禁旧栈兜底**：`use_legacy_python_trans`（`crates/auto-lang-core/src/trans/python.rs`）、`use_vm`（AutoVM 回退）、`emit_only` 冒充执行、或向 worker 注入 `expected` 预言均被 worker 与 `ac_a2py_hir` 适配器显式拒绝。
- **基础设施缺失不可变绿**：缺 OS Python、错误 `producer`、或篡改 `manifest.json` / 文件 sha256 一律返回可控错误。
- **显式未交域与后继接口**：
  - 完整 Python 语言与存量语料扩面归 `PLAN-977/PY`（复用本 `ace-a2x-python` 与 `AXPY1..3`，不复制后端）。
  - `#in` 源码与标准库装载归 `PLAN-1043`；Python→Auto 嵌入归 `PLAN-1026`；C/Rust FFI provider 归 `PLAN-967`。
  - Linux 宿主机真实 Python runner 取证依赖 Linux 执行环境（当前仅于 Windows `Python 3.14.2` 实机取证）。

## 父侧有界捕获与响应分域（PLAN-1034）

- 两个 Py 父入口（emit/run）接同一 opt-in 有界捕获（`run_bounded`）：stdin 请求、exec 70s/
  单一 cleanup 3s、stderr 1MiB；emit 响应元数据 cap 4MiB，run-py 原始响应 cap 20MiB。
- run-py 响应分域（解码前拒超量）：每流 `stdout_hex`/`stderr_hex` 文本 ≤2MiB 且解码后每流
  ≤1MiB（原始 bytes 是 oracle，lossy 显示文本不是）；去除四个流字段后的同一 JSON 编码 ≤4MiB
  （非流元数据）。hex 2MiB 门在算术上蕴含解码 1MiB 门，双门均为合同。
- 显式执行与身份保持：run recipe 保 `spawned_python==1`、`execution_claimed==true`、完整
  `python_identity`；emit 保 spawn0/`execution_claimed==false`；原 30s 执行腿与程序流
  PY_STREAM_CAP=1MiB 不变。
- 版本探针有界：`resolve_python` 走受管 capped runner，全部候选共享一次 30s 探测期限、每流
  1MiB；解释器内容 hash 流式计算（不整缓存 binary），读取失败具名 Infra，不以路径字符串 hash
  兜底。平台准入不变（非 Windows 受管 runner 拒绝即拒绝）。

## PLAN-1035 增量：作为共享分类事实的 consumer（2026-11-16）

- Python 目标只消费 core verifier 的 Collections/资源事实与参数模式事实；资源 record
  闭包分类修正（List-only record 归资源）经 `ace-a2x` 组（含 `ace-a2x-python`）回归
  验证，未改变本文件的准入、句柄/`finally` 显式清理与 `A2xOwnedStr`/
  `A2xResourceHandle` 契约，也未引入 GC/`__del__` 兜底或复制 ownership 分析。
- 证据锚：`ace-a2x` 固定组（含 `ace-a2x-python`）在 PLAN-1035 冻结提交上的全绿结果。

## 附：PLAN-1107 追加（受检 Python 互操作与原生运行）

> 本节追加到 `docs/specs/auto-a2x/python-stdlib-readiness.md`，不复制 A2PY 的语义。

1. **与 ctypes 后端的区别**：A2PY 是**语言级**生成目标——`use.py` 的 py 操作按共享
   `py_ops` 事实 lower 成原生 `import`/调用/属性/索引/运算/转换，生成物不含 `ctypes`、
   不含 PyO3、不引用旧 AutoVM/PythonTrans；运行时文件集只有 `generated.py`、
   `a2x_py_runtime.py`、`a2x_main.py` 与 manifest。`?` 控制的后端仍是 ctypes 桥（供
   foreign 声明），二者不互相替代。
2. **受检**：同一 `use.py` 源必须先在 `use.py` 前门通过受检（同一类型/所有权/控制流规则），
   py 操作事实由该次受检记录；未知成员/未声明模块在前门具名拒绝
   （`a2py_contract_rejects_unrelated_sources_through_the_same_front_door`）。
3. **运行**：生成的 runner 由声明的 OS 解释器执行（`-B`），观测通道为 `value:<i32>`
   运行标记（不属于程序 stdout）；未捕获 Python 异常 = 非零退出 + 异常类，绝不充 PASS
   （PLAN-1110 起另附结构化 `language_error` 观察，见下节）。
4. **不参与 AV 帧**：`__py_dlen`/`__py_chunk_*` 是 AV 帧文本 helper，A2PY 不发射
   （`ace_a2x_python::provider::is_py_lane_helper`），因此目标侧不存在帧构造节点。
5. **证据**：`py_lane_1107`（编译/视图）、`py_native_run_1107`（原生运行 + 独立 Python
   oracle）、`py_project_1107`（978 工程/SDK/失败面）、`py_ops_1107`（17 操作/声明一致性）。

## 附：PLAN-1110 追加（python-script 运行 profile 与异常观察合同）

> 本节追加到 `docs/specs/auto-a2x/python-stdlib-readiness.md`，异常语义细节见
> [python-ecosystem-integration.md](python-ecosystem-integration.md) §6。

1. **准入**：`ac-a2py/hir-stdlib-run-v1` 新增 profile `python-script`——worker 仅在
   `run-py` op、该 recipe 且逻辑源以 `.as` 结尾时受理，经
   `compile_language_source_with_foreign`（共享语言前门 + py 声明契约）编译；作者源语法
   必须为 `auto-script`，adapter 按 `entry_path` 定位入口文件（不再取首个文件）。
   emit-only / 非 run recipe / 非 `.as` 逻辑路径一律具名拒绝。
2. **源身份回验**：run-py 响应携带 `logical_path`（原样回显）与 `source_syntax`
   （`auto-script`）；父侧按作者源字节 SHA256 与响应 `source_sha256` 比对，任一不符判
   身份错误——位置断言只在身份核对通过后进行。
3. **异常观察通道**：profile 为 `python-script` 时，worker 在输出目录建临时观察目录并
   设 `ACE_A2PY_ERROR_OBSERVATION`；程序侧仅在实际发生 Python 异常时**独占创建**（`x`
   模式）写出 ≤4096 字节的 JSON（`name`/`kind`/`start`/`end`/`escaped`/`handled`），
   worker 读回后作为响应 `language_error` 字段返回；无异常则字段缺席。期望缺席而出现
   （`unexpected-exception`）或有期望而类型/类别/范围/escaped/handled 任一不符，均判
   FAIL。捕获判定：oracle `exit` 为 0 ⇔ `escaped=false` 且 `handled=1`；未捕获 ⇔
   `escaped=true` 且 `handled=0`，进程实际非零。
4. **固定组**：语料 A2PY 视图走 `case-a2py-language-parity` 固定组（runner `case`、
   check `a2py`、tools `case-parent` + `a2x-python-debug`——后者为 debug profile 的
   `a2x-worker` 显式准备通道，日常准备不用 release；见 `scripts/test-governance/`）。
   作者属性 `error-type`（A2PY python-script 专属）与 `error-kind`/`error-span` 组成
   `python-error` 期望，经 contract/author 双侧解码并计入 check 身份（改期望使旧 PASS
   失效）。

## 附：PLAN-1169 追加（language profile 的实跑能力与信封）

`ac-a2py/hir-language-run-v1`（profile `language`，入口 `fn main`）是 A2PY 对共享普通语言语料的
运行车道，收 `.at` 程序与带 `fn main` 的 `.as` 程序。截至 2026-12-04 实测并纳入
`case-a2py-language-parity` 的能力：

- **调度面**：`__sched_*` 内建降低到追加的 Python 调度运行时（`a2x-python/src/sched.rs`，A2R 调度
  运行时的对应物）：每任务链一个 OS 线程、有界 FIFO 邮箱与发送方背压、单消费者 ask/reply、惰性
  future、出口有序排空。任务按 spawn 序交接，每个 handler 运行到其下一个阻塞等待，后来的任务才
  观察（AV 的确定性逐任务顺序）。被 await 的 future 体内 trap 作为可捕获语言错误传到等待端；
  ask 的 handler 未回复即返回时，其 future 以 `task closed without replying` 结束。
- **生成器**：`~Iter<T>` 的迭代器记录是共享句柄——复制别名同一生成器帧，句柄自身 drop 不释放；
  `close` 在句柄副本上跑 finally 链并观察调用方的对象。
- **信封**：程序结果以 stdout 的 `value:<n>` 行报告、退出 0；可捕获语言错误为 `trap:<Name>` 行；
  Python 进程非零退出在父侧判为 `run/a2x.program-exit`，捕获的流进入 detail 供 `message-contains`
  断言原因；降低期拒绝为 `backend` 阶段的 `a2x.*` 码。
- **所有权**：移动后的根或其视图再读取是降低期的 `use-after-move` 拒绝（AV 的
  `mir.use-after-move` / `mir.mut-conflict`）；把动态对象存入自身或其可达处是运行期 `ObjectCycle`。
- **provider**：声明 Rust provider 的行，worker 把备好的 provider DLL 暂存到生成的 Python 文件集
  目录，由 ctypes 桥按绝对路径加载。C provider 在 A2X 各车道域外（`a2x.foreign-kind`）。
- **记录 seed**：`float/double` 等标量字段不再被具名拒绝，按原类型直通。
