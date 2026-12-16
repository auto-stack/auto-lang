# Q1 测试优化交付记录

2026-12-16 · Windows x64 · 无编号专项 · [复审](../reviews/q1-tests.md) · [后续复核条件](../design/strategy/q0-test-optimization-roadmap.md#q1-closeout)

## 结论

Q1 到此收尾。最终版 `cargo t ace` 热测 **756.815 秒**，6721 项通过、32 项原条件排除，距 300 秒目标仍差 **456.815 秒**。暂停以压低整套时间为唯一目的的改造。保持 60 秒日常预算、完整职责组和原有故障检查。ACE 标准库与后端维护者继续跟踪聚合差额，固定组维护者保留比较与告警。开始纯 Auto 工具链工作或定位到可复现的新退化时，按[指南](../guides/q0-test-cost.md)重新测量。

交付内容包括准备物身份校验、进程与 I/O 归因、文件路径与哈希归因、AV / A2X / ABI 分阶段计量、已验证的内容复用、子进程收尾及独占用例调度。普通测试继续逐项运行。定向合批和画像都需要显式开启。

## 最终版普通四组热测

2026-12-16 20:23:13，`641b5fecce` 在完整功能门之后复用同一份已验证的 10 组准备清单。运行 `python -B scripts/test-budget.py ace --state warm --out "$P/close-warm"`，实际选择只有下表四组。驱动 755.183 秒，整命令 **756.815 秒**。Cargo 退出 0，预算脚本正确记录 `OVER` 并退出 1。未执行 0，四组子项核验有效。

| 组 | 通过 | 排除 | 发现 s | 执行 s | 组墙钟 s |
|---|---:|---:|---:|---:|---:|
| ace-workspace | 6332 | 21 | 50.733 | 619.419 | 672.316 |
| ace-adapters | 129 | 6 | 1.497 | 8.421 | 9.929 |
| ace-batch | 12 | 0 | 1.074 | 11.683 | 12.770 |
| ace-facade | 248 | 5 | 30.467 | 29.186 | 59.845 |

workspace 运行 Job 记录 20714 个进程、2512.250 CPU 秒、92.158 GiB 逻辑读取。运行时间受编译器、机器负载、已准备的工具与输入变化影响，一次结果不能推断长期上限。收据 SHA256 为 `0515215d6c4d0e5dda62a13264973000e3f7594c0bbf433d0a35c691a9a90ed1`，预算记录 SHA256 为 `d6eafde20111d89d2512365566efe33950c8b35062aead4c93c1a3d0eff01f07`。

## 开发期普通四组热测

开发版本 `2fa4cb2987` 在 6 槽下运行 `python -B scripts/test-budget.py ace --state warm --out <新目录>`，另计准备 1205.627 秒。

| 样本 | 通过 / 失败 / 排除 | 整命令秒 | Cargo / 预算退出码 | 说明 |
|---|---|---:|---|---|
| 首轮 | 6687 / 0 / 32 | 1121.429 | 0 / 1 | 超出 300 秒目标 821.429 秒。后半段与其他构建重叠 |
| 复测 | 6686 / 1 / 32 | 1267.287 | 1 / 1 | IPC 首败。之后适配器组重放 129/129 通过 |

两份 results.json 的 SHA256 分别为 `fe18d7888b7a34b0fcb8bec36b6923395a291bee9dacd11d4d8849cba271cb93` 和 `219bde43f9eec57ace4aef216e43ef0a7f84f641359c07647edc673bf44dcbb7`。不同轮次的负载与时间波动见[阶段实测](../guides/q0-test-cost.md#q1-stage-results)。这些历史数据不能代表修复后的四组整命令成绩。

## 主线合入验证

基线 `490d13dc95`，Windows x64，`NEXTEST_TEST_THREADS=6`，OMP、MKL、OpenBLAS 各 1 线程，构建并发 1，普通准备物，关闭画像。先核查其他树租约、测试进程和负载，连续 6 次空闲才开跑。有其他仓的定向编译和测试活动，未保证机器独占。

```powershell
cargo t ace ace-a2x auto-cache auto-tool-execution auto-test-cases infra-fixed infra-ace-cost-report --prepare-only --timings
cargo t ace ace-a2x auto-cache auto-tool-execution auto-test-cases infra-fixed infra-ace-cost-report --out "$P/close" --timings
```

首轮 `c89605ef40` 准备 5921.778 秒，执行整命令 1334.483 秒，退出 1。7784 次执行中 7782 通过、2 失败，47 项按原条件排除。四个 ACE 组没有移除历史 ID，workspace 增加 33 项。首轮收据 SHA256 为 `608ffd61c9108a63da91848268f18308622f0dfad5e0bf3d647b94efadc51ddd`。

- `ace-adapters` 的 `hang_hits_exec_deadline_as_error` 预期 1 条 PID、实际 0 条。原归档整组重放 128/129 通过，仍在第一项失败。保留 [D-1141-01](../plans/KNOWN-DEBT-AND-RISKS.md)。
- `ace-facade` 的 `p1194_v04_extended_map_shapes_cold_builds_and_runs` 单项重放再次报 E0308。借用记录传值修复与 IPC 调度修复分别见 `5c8144155b`、`cfb0901877`。

第二轮 `cfb0901877` 准备 508.386 秒，执行整命令 1179.696 秒，退出 1。7782 通过、2 失败、47 排除。前一轮两项失败均已通过，IPC 位于第 18 项，0.259 秒。新失败为暂存配额并发发布和超时前保留输出。两项单独重放通过，新增反例检出了实际配额竞态，修复及验证见[补充复审](../reviews/q1-tests.md)。收据 SHA256 为 `f090700a8c9db24b618496c25fd42bc8c46196691fac1d1fcfca614ea93a7b21`。

### 最终功能门

`641b5fecce` 的普通工具准备 1153.863 秒。20:05:53 起跑，驱动 966.389 秒，整命令 **968.335 秒**，退出 0。10/10 组全部通过。按各组调用累计 7785 次通过、47 次原条件排除，组间有交集。四个 ACE 组与先前的 `stage-warm` 逐项比较，原 ID 未删除，新增 34 项，排除清单相同，未执行 0，子项核验有效。

| 组 | 通过 | 排除 | 发现或准备 s | 执行 s | 组墙钟 s |
|---|---:|---:|---:|---:|---:|
| ace-workspace | 6332 | 21 | 50.722 | 651.321 | 703.933 |
| ace-adapters | 129 | 6 | 0.953 | 8.100 | 9.065 |
| ace-batch | 12 | 0 | 1.080 | 10.976 | 12.067 |
| ace-facade | 248 | 5 | 30.508 | 30.369 | 61.054 |
| ace-a2x | 712 | 15 | 19.861 | 87.211 | 108.584 |
| auto-cache | 64 | 0 | 1.414 | 1.596 | 3.020 |
| auto-tool-execution | 54 | 0 | 0.839 | 8.834 | 9.687 |
| auto-test-cases | 41 | 0 | 1.445 | 4.881 | 6.338 |
| infra-fixed | 130 | 0 | 0.317 | 37.060 | 37.387 |
| infra-ace-cost-report | 63 | 0 | 0.284 | 14.258 | 14.552 |

本轮 IPC 0.231 秒、p1194 V04 0.862 秒、原并发配额 1.217 秒、输出超时 0.524 秒、新增配额反例 0.172 秒。启动与清理开销计入整命令，未单独测得的部分不填零。调度、集合、类型三份运行库的身份文件摘要及写入时间在运行前后相同。归档日志定位到的 298 个 Rust 警告位置均不在 Q1 改动行。results.json 的 SHA256 为 `a077b84ed26e341b51a05cabad6b105c2c2ead0f4d048ab01269e11c4f1552ff`。

本次未重跑 daily、全仓 `cargo t all`、正式压力或 Linux/WSL。上次周期回归见 [1360](../plans/archive/1360-m3-a2r-borrows-and-moves.md)。Q1 是无编号专项，未新建或消耗计划号。PLAN-827 用例重写的历史清单已按原文件还原，不纳入变更。原始材料归入 `D:/autostack/plan-artifacts/q1-tests`，无具名持有。清理记录和报告摘要由材料登记表的 `auto-lang/q1-tests` 项保存。
