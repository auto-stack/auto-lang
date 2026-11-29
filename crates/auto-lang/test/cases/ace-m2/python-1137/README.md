# PLAN-1137 — Python 反向算术的确定性分派夹具与独立参考

本目录服务于 [python-reflected-arithmetic.case.ad](../../language/20_script/python-reflected-arithmetic.case.ad)。

## `pyops_1137.py` — 确定性分派模块

小型纯类与一个进程内事件表。两个 lane 与参考导入**同一份**模块，「哪个方法运行、按什么
顺序」在三处观察一致：

- **AV**：已准备的 `py` provider 的内嵌解释器。解释器是宿主基础设施，生命周期长于任何
  会话，可能已被更早的测试初始化，所以不依赖启动环境变量：lane 测试在同一会话上先跑一条
  `use.py sys: path` 程序，把本目录追加到 `sys.path`。
- **A2PY**：生成程序以 `-I -B` 运行，lane 测试把本文件复制到生成入口旁（运行时把入口目录
  放进 `sys.path`）。
- **参考**：`reflected_ref.py` 自行把本目录加入导入路径。

正向方法用一条算术规则从自身值作答，反向孪生方法用另一条规则，所以即使不看事件表，
打印出的结果也能指认产生它的方法。结果都是普通 Python 数值，两端都提取为 Auto 标量。

事件拼写：`L.*`、`B.*` 是成功的正向方法；`R.*?`、`E.*?`、`K.*?` 是返回 `NotImplemented`
的正向或子类反向方法；`R.r*`、`S.r*` 是成功的反向方法；`X.*!` 是抛出异常的方法；
`make:<tag>` 是 `make` 创建左/右操作数。
`Seen` 没有正向方法，反向方法按**对方操作数的类型**作答（`S.radd`）：文本左操作数得到
`107`，数值会是 `207`。

## `reflected_ref.py` — 分派矩阵的手写参考

每个 case 是对应 Auto 源**手写成普通 Python**：同样的对象、同样顺序的中缀表达式，由
CPython 自己的数值协议计算。不读取任何编译器输出，也不知道 Auto 的位置（位置由 lane
对照语料 oracle）。

```text
python -I -B reflected_ref.py <case-name>
```

数值行与 lane 逐值对照（Auto 打印 `105`，Python 打印 `105.0`），事件行逐字对照。

## `torch_ref.py` — torch 用例的参考

```text
python -P -B torch_ref.py
```

`-P` 不把脚本目录加入导入路径；不用 `-I` 是因为 torch 装在用户 site。

冻结环境（2026-11-25）：Windows x64，CPython 3.14.2，torch 2.14.0+cpu（用户 site），
rustc 1.98.0。AV 端 `PYO3_PYTHON=C:\Python314\python.exe`，A2PY 端用 `A2PY_PYTHON` 指向的
venv（`D:\autostack\.tools\a2py-py314-numpy\Scripts\python.exe`）。

## 语料运行器的范围

torch 两例带 `av-language-parity` 标签与 `### Probe a2py`，由 `case-av-language-parity` 与
`case-a2py-language-parity` 运行。分派用例依赖本模块：PLAN-1148 起每个分派用例在 `### Auto` 上
声明 `import-module: "ace-m2/python-1137/pyops_1137.py"`，AV 运行器读入这份文件、把它绑定进用例
的源码身份，并在该次运行自己的 provider 会话上把（准入字节的）所在目录放到模块搜索路径最前，
所以 `### Probe av` 不再带 `#ignore`，由 `case-av-language-parity` 直接执行。这些用例仍不带
`av-language-parity` 标签、没有 `### Probe a2py`：A2PY 侧继续由专项
`experimental/ace/crates/a2x-python/tests/py_binop_1137.rs` 把模块副本放到生成入口旁运行。
oracle 本身保持 lane 中立，由
`experimental/ace/crates/abi/tests/cases/py_binop_1137.rs`（AV）与上述 A2PY 专项在同一份作者
源上执行并与参考对照。
