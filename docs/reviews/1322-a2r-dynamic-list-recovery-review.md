# PLAN-1322 r2 · A2R 动态列表复审进度

2026-12-10 · `review_scope: phase` · 定向证据已核，完整固定组和最终签发待完成。

本次核对当前 worktree `C:/Users/zhaop/.codex/worktrees/lang-1322/auto-lang` 的 `plan-1322-dev@60dc09759a`。实现为 `a710dbc8fe`、`2bc9ad60ad`，普通入口断言 `e8ef67932d`。基线 AutoLang `1fd598bc56`，依赖 AutoUI `1b8235a4`、AutoDown `6cdc2630`、AutoWeb `60ff12fb`，真实 AutoEdit 使用 `b46d850`。本会话负责对旧实施分支与主线冲突作修整，修整后重新验证冻结候选。

| 合同 | 观察结果 |
|---|---|
| AC-01 | 语言前门 16/16，显式检查借用装箱和恢复类型。真实 merged 窗口输出 `中文🐦`，包含嵌套列表、别名和新增列表项的断言。错误元素与对象假列表分别得到回滚，生成运行时的两项释放与别名负控通过。 |
| AC-02 | AutoEdit 同窗口前门越过 HTTP 与列表转换，首错为 `auto.widget.console.clear.v1`。原始 1322 基面 `editor.set-text` 的结果保留在旧收据。新首错归 1323 宿主调用。 |

跟踪代码路径 `lower_coll.rs::dyn_list_recovery` 继续用原主线的标量恢复与常用列表入口。嵌套和对象才生成组合函数。`coll.rs::a2x_dyn_unpack_list_with` 从共享容器读取，错误时回收已转换前缀。`pack_expr_to_dyn` 删除多余的列表克隆，使用借用直接装箱，语义保留原列表及别名。未发现需要扩展默认发布支持面的改动。

新普通源用例单跑约 0.16s。两项生成运行时复验约各 0.01s，从显式准备好的二进制执行。完整日志的命令、时间、工具与输入摘要见 [计划 §9](../plans/1322-a2r-dynamic-list-recovery.md#9-复审记录)。旧 worktree `ace-a2x` 失败和其他在途计划的结果不能覆盖当前提交。须执行当前绑定的 `cargo t ace-a2x`，检查实际终态和适用条件，并据结果记录最终裁决。
