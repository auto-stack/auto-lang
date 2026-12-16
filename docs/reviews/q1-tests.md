# Q1 测试优化复审

2026-12-16 · 无编号专项 · final · pass（代码与覆盖）

| 核对项 | 结果 |
|---|---|
| 交付范围 | [Design 81](../design/81-q0-test-cost-and-daily.md)、[专项路线](../design/strategy/q0-test-optimization-roadmap.md#q1-closeout)与本次收尾裁定。保持测试覆盖和 300 秒预算，允许差额继续跟踪。 |
| 分支与基线 | `codex/q1-tests`，专树 `C:/Users/zhaop/.codex/worktrees/q1-tests/auto-lang`。基线 `490d13dc95f4ed9a8e85669f67b48bf4b72c404d`，含 1361。 |
| reviewed_commit | `641b5feccec7530b72a147cbcb3904c21e222c2c`。前两轮检查版本为 `c89605ef40`、`cfb0901877`。 |
| 复审分工 | Codex 独立上下文 Arendt 只读核对代码与覆盖，主会话复现反例、核对原始收据、执行合入门。 |
| 文档影响 | 补充 [暂存预算](../specs/auto-ac/artifact-probe.md)、[A2R 借用记录传值](../specs/auto-a2r/ordinary-language-and-stdlib.md)，更新 [ACE 常规预算](../specs/auto-test-case/ace-regular-test-budget.md)的聚合计时口径、[指南](../guides/q0-test-cost.md)、Design 81 状态、专项及 v0.6 路线。无新规范组件、语言语义或产品协议变更。 |

## 验证范围

- 进程与文件计量按需开启，默认执行保留 nextest 逐项隔离。内容摘要复用要求受限共享句柄、卷与文件身份、路径和算法一致。没有可靠身份时继续读内容。C 对象命中仍编译主程序、链接并执行。
- AV 同例内只复用整批校验通过的目标无关语义。新增 `parity_reuses_only_admitted_semantics_and_preserves_target_bytes` 检查文件、清单、片段数及目标命中拒绝。A2X 标量链仍执行 debug/release，ABI 双产物都在才写记录，缺一项需重建。
- 1361 的 A2R 异步捕获改动与 Q1 的编译进程回收同时保留。合入门另选 `ace-a2x` 覆盖四组以外的 TypeScript 提供程序，选 `auto-test-cases` 覆盖桥接过滤器外的摘要等价性单测。两组与其他组的重复项不计作新增覆盖。
- 平台、ignore、正式压力、超时、样本、子进程终态核验均保持。历史四组首轮通过、复测 IPC 首败及单组重放分列于[阶段实测](../guides/q0-test-cost.md#q1-stage-results)。D-1141-01 保留。没有以放宽限额、删例或改组来满足预算。

## 发现与复核

首次独立检查要求修复 F1、F2。两项反例在 `fbeb5fa1b4` 均能检出问题。

| 发现 | 修复与验证 |
|---|---|
| F1 · 执行阶段写入 `RUSTC`，可能改变集合、调度、类型运行库的准备键 | 仅注入默认 `AC741_RUST_LLD`。覆盖无显式设置、显式工具、缺件、普通和 debug 环境。原生库内容校验保留。 |
| F2 · 超集准备把未请求的组写进本轮记录 | 普通运行保留请求组，显式清单重放按实际计划记组。以四组加 `ace-artifacts` 的准备清单重放四组选择，核对计划、绑定及收据。 |

`c89605ef40` 修复后，RustPathsTests、PreparedRunGate 与成本报告单测共 82/82 通过，38.756 秒。准备、Job、文件、进程与阶段报告单测 34/34 通过，14.982 秒。Q1 改动行经 rustfmt 比对，Python 语法及 Git 空白检查通过。完整职责组、运行库身份及遗留限制见[交付报告](../reports/q1-tests.md)。

## 合入验证后的补充复审

首轮合入门未通过。两项均在原归档重放复现。修复没有调整测试输入、断言和超时。

- `5c8144155b` 修复 `p1194_v04_extended_map_shapes_cold_builds_and_runs`。基线 `490d13dc95` 的 `lower_coll.rs` 与初验文件一致。1360 对资源移动的检查跳过了借用记录的复制，合成的 `Map.set` 在 `list_set` 和 `list_push` 两处传入 `&ToolMeta`，rustc 报 E0308。现用既有记录复制函数构造拥有值，同时对资源移动标记来源失效。保留真正拥有的记录、列表、数组及字符串原有移动语义。
- `cargo check --offline --locked -p ace-a2x-rust` 通过，25.01 秒。定向 nextest 编译 3 分 39 秒，执行 3.473 秒。原 p1194 V04 真实编译与运行 0.764 秒，断言 `exec:5|1|1|2|42|0|1|fast|1`。原移后再读双拼写拒绝 0.061 秒，重赋值、分支与标量记录对照 3.469 秒。3/3 通过，筛掉的 300 项未计入。
- `cfb0901877` 还原 IPC 截止用例的原调度优先级。Q1 早期两轮此项排第 18，提到首项后既有成功样本也有三次连续零 PID。对照 TOML 的独占集合和资源占用不变，仍要求 200 ms 截止、清理成功、恰好一条 PID。保留 D-1141-01，不能据单次通过判定抖动已根治。
- 更新表列的三处既有规范，无新增组件。A2R 修复沿用 1360 的 GOAL-001 和 GOAL-003。该专项不占用计划编号。

### 暂存配额与短截止

`cfb0901877` 的前两项修复在整组通过。工作区另外两项首败单独重放均通过，仍需区分计时抖动与配额竞态。

- `review_r3::r3_f01_concurrent_staging_budget_is_atomic` 原期望 4 次写入全部成功，实得 3 次成功和 1 次拒绝。单次发布将暂存文件复制进 CAS，原逻辑在事务提交与清理前释放预算锁。下一笔可能把尚未清理的 3 MiB 加进自身约 6 MiB 的双份预留，超过 8 MiB。新增反例先持有 DB 连接，等待 CAS 文件出现，再检查能否在仍有暂存字节时取得预算锁。修复前 0.056 秒触发该反例。
- `641b5fecce` 将单项成功路径的预算锁保留至暂存清理，锁获取顺序不变。批量移入 CAS 的路径保持原样。保留 8 MiB 上限、失败与崩溃残留核算、原并发及真实磁盘峰值断言。代价是单项发布的下一个预留需要等待前一笔提交和清理。
- `subproc::adapter_controls::timeout_retains_the_original_partial_stdout_contract` 首败拿到空输出。单独重放 0.522 秒通过，未证实唯一根因。该用例改为占用本轮全部槽，仍验证 500 ms 超时、1024 字节标准输出、空错误流及无退出码。
- `cargo check --offline --locked -p ace-artifacts --lib --test conformance` 通过，22.99 秒。nextest 选 `review_r3`、`review_r4`、`review_r5` 和 `subproc::adapter_controls`，14/14 通过，执行 4.244 秒。新增反例 1.584 秒，原并发用例 2.361 秒，输出用例 0.519 秒。反例通过块目录计数观察文件出现，极慢复制时也可能先观察到临时文件，需结合原并发和真实峰值用例判断。

## 历史样本对应关系

[指南](../guides/q0-test-cost.md)保留采样时的原始提交号。两次同步主线后，`git range-diff 252bb58bfb..92dcc559c4 490d13dc95..b11ef151c5` 的 31 项补丁逐项等价。下表仅用于在交付历史中定位代码。历史样本没有在新基线上重新计时。

| 采样提交 | 对应提交 | 采样提交 | 对应提交 |
|---|---|---|---|
| `07cf8eec0f` | `c08c0d530e` | `29d35212c4` | `24d03bdea6` |
| `2fa4cb2987` | `93100e49e3` | `3c910c06b6` | `77a5015584` |
| `4af57b55fc` | `bedc8aa141` | `5c47f6b0c6` | `3cd4e9b5c6` |
| `6164af82b1` | `28e0516b4a` | `7531a642ed` | `e966e53002` |
| `9bd367714a` | `b2fa88704a` | `a19bc874a1` | `b15347eb39` |
| `af48e7e3a0` | `63131491c3` | `ba7be90769` | `c72e6d26b7` |
| `c208e8296d` | `81107feccc` | `c2400dbec7` | `1d9ff7721c` |
| `c267659584` | `fec13b793f` | `cf19979e95` | `9d060c66c1` |
| `e17872a826` | `683373bbf7` | `ee8ee97ac8` | `a29fc62a66` |
| `f259927c9a` | `c67fc895cb` | `fd063d7d6e` | `23f121f09d` |
