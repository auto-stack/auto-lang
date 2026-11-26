# PLAN-1136 — 算术运算符绑定的独立 Python 参考

`gradient_ref.py` 是 [python-operators.case.ad](../../language/20_script/python-operators.case.ad)
`390-gradient` 用例的独立手写 Python：与 Auto 源相同的输入（`x1=2.0`、`x2=3.0`）和相同的前向
表达式 `relu(x1 * x2 + 1.0)`，由真实 PyTorch 计算前向值与梯度，输出 `7.0`、`3.0`、`2.0`。
它不读取任何编译器输出。

```text
python -P -B gradient_ref.py
```

`-P` 不把脚本目录加入导入路径；这里不用 `-I`，因为 torch 装在用户 site，`-I` 会屏蔽它。

`tensor_ref.py` 是 [operator-methods.case.ad](../../language/08_types/operator-methods.case.ad)
整数与 `float` `Tensor` 用例的独立参考（纯算术；`float` 每步经 `struct` 舍入到 f32）：

```text
python -I -B tensor_ref.py 330-int-tensor-forward
python -I -B tensor_ref.py 350-order-and-once
python -I -B tensor_ref.py tensor-forward
```

三条命令的输出与对应 Auto 程序的控制台一致（`6/7/2`、哨兵行与 `11`、`6/7/2.5`）。
自动化只消费 `330-int-tensor-forward`（`ace-a2x-python` 的 `native_python_int_tensor_forward`
逐值对照）；另两条是同一参考的具名入口，供人工核对。

冻结环境（2026-11-25）：Windows x64，CPython 3.14.2，torch 2.14.0+cpu，numpy 2.5.1
（用户 site），rustc 1.98.0。AV 端 `PYO3_PYTHON=C:\Python314\python.exe`，A2PY 端用
`A2PY_PYTHON` 指向的 venv。两个解释器上 `gradient_ref.py` 输出一致。

AV、A2PY 与本参考对梯度的三方对照由 `experimental/ace/crates/a2x-python/tests/operator_methods_1136.rs`
（参考逐值对照）和 `experimental/ace/crates/abi/tests/cases/operator_methods_1136.rs`（AV 普通语言入口）
执行。
