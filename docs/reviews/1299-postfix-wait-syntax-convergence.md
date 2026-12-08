# PLAN-1299 独立复审

第三次终审通过后的 Windows 门禁增量也已通过独立复审，见 [r3 Windows 进程内修复复审](#r3-windows-进程内修复复审)。

## 第一次终审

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

## 第三次终审

2026-12-08，`plan_revision: 2`，`review_scope: final`，`outcome: pass`。独立复审绑定工作树的实际提交及 [PLAN-1299 r2](../plans/1299-postfix-wait-syntax-convergence.md) §5～§7。

| 仓库 | 基面 | 已复审提交 |
|---|---|---|
| AutoLang | `ecfc68199d` | `358d3f76777345ac86483ebf12519119ae795aee` |
| AutoUI | `5598b823` | `f0a472520b1f60dccfd56704853aec64860d6cd6` |
| AutoDown | `5b2dd60` | `94a2693bdc92edda54fa171d730c71b3b8d8afc2` |
| AutoWeb（只读依赖） | `9f2f1d47` | `9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d` |

- AC-01、AC-03。六个 AutoLang 补丁在刷新基面后逐一通过 `range-diff` 等价检查。独立复审用 R6 AAC 驱动编译并执行 19 个样本，覆盖三次修复涉及的同名绑定、普通字段、调用接收者与链式等待，全部返回 `I32(42)`，合计 9.1107 秒。另行执行三种在赋值中带括号的等待，同样返回 42。复核两项正式定向测试 2/2、新增测试单独运行 5.0633478 秒、语法缓存身份及 Auto 源生成回读。驱动 SHA256 `e89f41bf8d00d1913bedd08847ee9b83247ebdca89f6f0efa3378bb08f9715f0`，22 条原始收据 SHA256 `532a4df043cd29104382ada7bcd53230a1ba9a6f2a9d7d1db41f68a4878c16fa`。
- AC-02。复核 AV 单次挂起与唤醒计数、AV/A2R/A2PY 同源的 `before → other → after → 42`、Windows 原生执行及既有调度判据。新候选的 AAC 修复集中于识别源码接收者，继续使用既有等待降级。
- AC-04。核对 AutoUI 025、AutoDown 编辑器、Jade Garden 及正文和示例迁移。SD-01～SD-03 与规范当前状态变更一致。提交身份、现有编译警告归属、格式和调试输出均已核对。

终审无未解决发现。合并阶段继续验证冻结的职责组和 Case 并集、落地身份、归档和清理。

## r3 Windows 进程内修复复审

2026-12-08，`plan_revision: 3`，`review_scope: final`，`outcome: pass`。AutoLang `1b3ab7e3f94e8fee0f21ee374ad39505babb40a1`（基面 `c029075ae8`），AutoUI `f0a472520b1f60dccfd56704853aec64860d6cd6`、AutoDown `94a2693bdc92edda54fa171d730c71b3b8d8afc2`、AutoWeb `9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d`。四棵树干净。

- 独立重放真实 `mn_coll_sched_spawn` 的两个 Windows 终止探针。非法邮箱容量均输出 `sched: task mailbox capacity must be at least 1`。独立进程退出 70（0.2001242 秒），进程内宿主捕获 `0xC000001D` 并以 42 标记观测成功（0.115979 秒）。收据 SHA256 `ed6ff70c7e2cfcdf5a979dcddcdb59ded8b473acb3877b02b4b0f578b5366158`。
- 源码保留已注册错误记录的分支及原 `mn_coll_abort` 清理与日志路径。无记录时走同一终止分派。SD-02 规范增量与实测一致。
- 原六个语言补丁 `range-diff` 6/6 等价，AC-01～AC-04 与 SD-01～SD-03 的结论继续有效。冻结门禁须覆盖基面新增的 PLAN-1303 FFI 文件和后续合入内容。

## r3 基面冲突解决复审

2026-12-08，`review_scope: final`，`outcome: pass`。复审 AutoLang `f5d507d4b3cd5832577a4ddb80837f743d0d88fe`（基面 `c7490d0d9c`），AutoUI `481e27779975bbd0b202a4c7d69dafb8307a7b7b`，AutoDown `94a2693bdc92edda54fa171d730c71b3b8d8afc2`。原六个语言补丁及三个 AutoUI 补丁均等价，新增调度器补丁仅在删除项的上下文发生变化。PLAN-1305 追加段 2495 字节，SHA256 `535c05e0251183d7e0cccf7299e5be7dbe924630c1c70eb7067c67065992f1a8`，与基面一致。调度器实现和 SD-02 规范保持上轮已审内容。

重新构建后独立重放 Windows 探针 2/2。独立进程以 70 退出，耗时 0.0090211 秒。进程内宿主捕获 guest trap，以 42 标记观测成功，耗时 0.0042109 秒。两路原邮箱容量诊断一致。合并冻结门禁仍待执行。
## r3 Legacy 回归修复复审

2026-12-08，`review_scope: focused`，`outcome: pass`。独立复审 AutoLang `3a66b649ce68512a1c78439f61bab853e8d9268e` 对 `e9bcaf4aaddbaecec9a290b6bcd32745e1f5bc76` 的增量。

- 使用预建 legacy 执行产物重放 6/6（执行 1.09 秒，墙钟 1.1351 秒）。四条既有 A2R 金样恢复，TypeScript 保留普通字段访问，legacy VM 区分普通字段和 Future。实施者定向命令另有 17/17，金样无修改。
- 普通构造器回到原来的通用类型推断。普通字段元数据在词法作用域中记录，变量遮蔽时重置，常量别名保留已知字段，赋值保守保留可核实的交集。
- 八项 Linux 模块用例均验证 ELF 后端或 ELF shim，按用户裁定从 Windows 排除。其中调度器夹具已使用 `h.ask(41).wait`。本次未执行 Linux 组与合并并集。基面 `cst/project.rs` 的后续冲突不属于本条复审。
## r4 Windows Debug 链接修复复审

2026-12-08，`review_scope: focused`，`outcome: pass`。AutoLang `bbdfea496f21537c4377baa70374d1213dd6c596`，基面 `b3d0602733`。

- 独立重放两份 `/nodefaultlib` Debug PE，各 7/7。应用同目录优先、显式 override 直接和嵌套路径、legacy 回退、显式目录失败时关闭、未配置及无效 legacy 路径分别得到 121、122、123、124、92、1、92。证据 SHA256 `718bc4a864927a49fdfd5b559f9555d30c7fca34b084ee3313bdc337ed16e40`。原库负控在同一探针上只缺 `__chkstk`。有效容量、NUL 终止、ABI、错误码和缓存分支逐项核对一致，未发现新增编译警告或警告抑制。
- 独立复核重基冲突。保留 PLAN-156 对 AGE `type` 成员的识别和已有嵌套数据投影，也保留 PLAN-1299 的 `.wait` 迁移诊断。其余七个补丁在 `range-diff` 中逐项等价。完整冻结门禁仍由 merge 验证。
## r5 文法与重基差量复审

2026-12-08，`review_scope: focused`，`outcome: pass`。AutoLang `e03842ced0c7a4dd9dbe87525cb22d43aac42c36`，基面 `0a20f2d1027e538c49ecc2947a0d191b619be733`。

- 独立重新计算冻结源码的 18 个文法身份，16 项字面断言匹配。两份 AgeComponent 断言仍使用同一内容身份，保留 AgePackage、Aggregates 与 Scheduler 等其余检查。重新生成的 388997 字节与提交完全一致。官方生成器亦重放得到 SHA256 `66cd6ee5a437dcdba05d3dd1842ae84382d6ffcd698089d5ccdc8edc68e8b8f9`。仅 `auto`、`age-package`、`aac` 的内嵌程序变动，规范记录了 AGE 赋值可选分号和包面视图调用。
- 重基保留七个已审修复补丁，包含 r4 Windows Debug 链接修复。锁文件补丁 `7b42b05aaf` 的内容已由 `f0dcb0302a` 覆盖。预备调度、语言语法及文法定向命令 9/9。与等待语法无关的门禁失败保留独立记录，当前无合并结论。
