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
