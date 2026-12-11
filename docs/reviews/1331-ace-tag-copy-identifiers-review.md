# PLAN-1331 r2 复审

最终实现验收绑定 `f0e49e3331`（前一实现提交 `ff08c91a55`），基面 `380cab507b`。当前会话冻结实现后按验收逐项复跑，无另行指派的复审人。工作验收通过。冻结固定组合仍由 merge 执行。

| 验收 | 证据 |
| --- | --- |
| AC-01/AC-02 | 真实项目 API 编译、绑定、链接、执行。公共函数形参为 `tag`、可变局部为 `copy`、记录字段含两个拼法，返回 12。普通单源解析亦接受。 |
| AC-03 | 项目诊断原模块为 `app::main`，跨度精确切出 `tag`，要求使用 `enum`。单源额外检查 Auto、Aggregates 和 Scheduler 三面，得到同一迁移诊断。已有 AV 的 enum/union 载荷分支与 AGE 循环名测试通过。 |
| AC-04 | 复审反例先暴露游走器将合法列表声明标为无初始化。修复后，含合法 `var content []int = []` 和 `else if` 的完整函数准确报告 `let if` 的第二个词。保留实际使用的保留字错误码和消息。 |
| AC-05 | 两份语法源以同一编译器对 22 个 profile 逐项计算散列。恢复逻辑修复未改文法；AGE、其他保留字和聚合对照均通过。实现 diff 检查干净，编译警告属于未改行。 |

测试阶段首次语法组因保留 token 删除改变旧冻结值而红，核实基面与旧值、逐项重算后，ACE Core 语法/AGE 7/7，测试 2.267 秒。首版项目与 AV 并组 3/3，测试 0.411 秒。恢复修复后的项目/恢复三例 3/3，构建 13.40 秒、测试 0.243 秒，分项 0.090、0.090、0.152 秒。个别发现及清理阶段未独立观察。PLAN-1330 的组合 CLI 与真实出版模板确认两个名字通过，真实模板继续在约定的 A5 处报告。

规范增量 SD-01/02 对应 `docs/specs/ace-migration/m2-aggregates.md` 的拼法与语言表，不更改 Copy 的所有权含义。SD-03 仅纠正已有源码恢复诊断定位，现行诊断类别沿用。

## 固定门发现后的定向复审

2026-12-11。当前会话在独立复核既有断言、修复差异和实际运行结果后，确认 r2 的夹具迁移修复提交 `18c3e5776a`（父提交 `354b936f99`，基面 `079e7805db`）。检查适用的 AC-03 和消费者结果，复用原审查的其余验收证据。共同候选 `78c9e929b6` 的六份修复文件与受测提交逐字节一致。`git range-diff` 验证前五个提交在主线 `5eaec5cd1e` 上补丁等价。这一记录中的定向测试运行于 PLAN-1331 工作树。共同候选的完整固定门待复跑。

| `cargo nextest run --locked --offline -j 2` 的目标和过滤 | 通过 / 未选 | 构建 s | 执行 s | 命令总计 s |
| --- | ---: | ---: | ---: | ---: |
| `ace-av` 的 `conformance`，`tag_union_and_take_execute`、`v08_union_tag_branch_family`、`t01_bisect_faces` | 3 / 2210 | 448 | 0.284 | 472.117 |
| `ace-native` 的 `conformance`，`mn_aggregates_collections_lane_admits_and_emits` | 1 / 277 | 261 | 0.847 | 280.982 |
| `ace-a2x-python` 的 `legacy_a2py_parity_1297`，`p1297_a2py_c_005_tag_tag_case` | 1 / 58 | 115 | 0.285 | 122.864 |
| `auto-lang-ace-host` 的 `p984_embed`，`p1331_` | 3 / 4 | 73 | 1.190 | 101.648 |

- `tag_union_and_take_execute` 从固定门的 `source.legacy-tag-declaration` 转为通过，保留整数 42 和 `live_after == 0` 的断言。它与已通过的 v08 枚举/union 载荷见证分别耗时 0.077 s。
- `t01_bisect_faces` 的 B32 由同一测试二进制用 `--exact ... --nocapture` 重放，输出 `ok:42|out=""`，退出 0，整段 3.214 s。Native 继续检查 MIR、admit 和 COFF 发射。Python 仍要求非空 Python 片段，内嵌源码、`.at` 与 `.case.ad` 的 Auto 区块一致，既有 Python 预期文本无变更。
- 三个 `p1331_` 用例继续证明旧声明的原跨度和迁移提示、`tag`/`copy` 标识符在包入口执行、以及局部名恢复的保留字定位。日志位于 `D:/autostack/plan-artifacts/plan-1331/merge-tag-*.log`。发现和清理耗时未独立观测，构建列沿用 Cargo 日志精度。无新增用例。固定门结果及直接合入裁定见 [PLAN-1330](../plans/archive/1330-ace-multimodule-script-host.md)。
