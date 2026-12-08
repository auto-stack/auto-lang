# PLAN-1299 独立复审

2026-12-08，r2，`review_scope: final`，`outcome: needs_fix`。独立审查由未参与实现的复审代理执行，并由主会话对旧版源码入口独立重放。复审期间三仓实施树均无未提交改动。

| 仓库 | 基面 | 已复审提交 |
|---|---|---|
| AutoLang | `93ff70dd0e` | `cc6dc2610c0bd42b8a7905a497b70adaf9a5f4b1` |
| AutoUI | `188c1589` | `de1387d6b1054c9186822bcd7317947979f8d3d9` |
| AutoDown | `5b2dd60` | `94a2693bdc92edda54fa171d730c71b3b8d8afc2` |

批准合同为 [PLAN-1299 r2](../plans/1299-postfix-wait-syntax-convergence.md) §5～§7，只读构建依赖 AutoWeb `9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d`。

## 合并阻断项

1. **AC-01，旧版 Auto 的动态字段读错值。** 在正常源码入口运行 `var obj = { wait: 7 }; print(obj.wait)`，以及 `let obj = { wait: 7 }; let alias = obj; print(alias.wait)`，均输出整个对象句柄。两条用例中仅改字段名为 `ready` 均输出 `7`。`let n = 42; print(n.wait)` 还静默输出 `42`，同值字面量则以具名错误拒绝。原因是 `wait_postfix` 将未识别的成员统一转成等待，绑定器只记了直接写入不可变绑定的对象字面量。
2. **AC-01、AC-03，AAC 丢失后缀链中间的等待。** `f.wait.to(int)` 和 `work().wait.to(int)` 在实际 AAC 驱动中报 `ERROR type.member` 且不生成 ABC。把等待先绑定到局部再转换的对照产出 ABC，执行结果为 `42`。`desugar_sched.at` 只看最后一个后缀。
3. **AC-01，AAC 跨函数误用同名 Future 的信息。** `type Box { wait int } fn ready() ~int { return 40 } fn field(b Box) int { return b.wait } fn main() int { let b = ready(); return b.wait + field(Box(2)) }` 生成的 ABC 运行报 `await requires an ask future`。仅把 `field` 的参数及引用改为 `x` 即得到 `42`。模块级裸名 `fvar_meta` 使另一个函数内的普通成员误入等待降级。

现有工作证据已覆盖 AC-02 的 AV 挂起与唤醒计数和多后端输出，以及 AC-04 的消费方迁移。这次非通过复审保留这些证据，修复后按变更触面重放。SD-01～SD-03 的文字方向和批准合同一致，实际发布随修复后复审及冻结门禁进行。计划暂存区的 `independent-review` 和 `independent-repros` 保存了本次按源码入口运行的输入及输出。

## Legacy 定向再审

- `8e0a7e821a` · `needs_fix`。独立确认最初的 VM 对象用例恢复，并发现三个后续问题。外部 AST 夹具尚缺少新增字段构造项，TypeScript 仍把可静态识别的可变对象属性生成成等待，动态分派还会把与旧 Future 句柄位型相同的整数当作 Future。
- `1b63a415dcb36e15c0afbfc40d07f2c82bb5a75a` · 定向通过。独立重跑 TypeScript 普通字段、VM 动态属性和整数撞值、外部 AST 冻结投影，三项均通过，端到端合计 0.1206 秒。动态分派只接收带 Future 标签的运行时值，0xC1 的原处理沿用。无类型参数的实际动态分派由 VM 用例覆盖，TypeScript 验证覆盖静态可识别字段。本次结论只针对 legacy 复审发现。

## 第二次终审

2026-12-08，`review_scope: final`，`outcome: needs_fix`。独立复审绑定已 rebase 的 AutoLang `f05865f594acf217fd19bd2b5dd31808186104df`、AutoUI `f0a472520b1f60dccfd56704853aec64860d6cd6` 和 AutoDown `94a2693bdc92edda54fa171d730c71b3b8d8afc2`。四个语言补丁经 `range-diff` 核对等价，固定 R5 AAC 产物的原反例及对照 6/6 均执行得 42，耗时 2.3689 秒。SD-01～SD-03 与批准合同一致。仍有两项 AC-01 阻断：

1. 普通类型参数 `work Box` 与模块的异步函数 `work` 同名，函数体的 `work.wait` 被当成 Future。仅改普通参数名即可返回 42。
2. 闭包参数 `b Box` 与外层 Future `b` 同名，闭包中的 `b.wait` 被当成外层等待。仅改闭包参数名即可返回 42。同名块局部的对照通过。

两个反例均产生 ABC 再报 `await requires an ask future`。上轮只检查了两个具名函数和普通块，未覆盖闭包专用参数产生式或同名异步函数与局部参数组合。下轮 oracle 必须覆盖两类相同拼写的不同绑定，并以实际 ABC 执行结果鉴别。函数返回类型查询限于真实调用的接收表达式，闭包参数与其他词法绑定同样登记。
