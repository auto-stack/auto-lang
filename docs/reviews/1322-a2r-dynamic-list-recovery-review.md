# PLAN-1322 r2 · A2R 动态列表复审进度

2026-12-10 · `review_scope: final` · `outcome: needs_fix`。定向行为通过，完整固定组失败。

本次核对当前 worktree `C:/Users/zhaop/.codex/worktrees/lang-1322/auto-lang` 的 `plan-1322-dev@743883cc2d`。实现为 `a710dbc8fe`、`2bc9ad60ad`，普通入口断言 `e8ef67932d`。基线 AutoLang `1fd598bc56`，依赖 AutoUI `1b8235a4`、AutoDown `6cdc2630`、AutoWeb `60ff12fb`，真实 AutoEdit 使用 `b46d850`。本会话负责对旧实施分支与主线冲突作修整，修整后重新验证冻结候选。

| 合同 | 观察结果 |
|---|---|
| AC-01 | 语言前门 16/16，显式检查借用装箱和恢复类型。真实 merged 窗口输出 `中文🐦`，包含嵌套列表、别名和新增列表项的断言。错误元素与对象假列表分别得到回滚，生成运行时的两项释放与别名负控通过。 |
| AC-02 | AutoEdit 同窗口前门越过 HTTP 与列表转换，首错为 `auto.widget.console.clear.v1`。原始 1322 基面 `editor.set-text` 的结果保留在旧收据。新首错归 1323 宿主调用。 |

跟踪代码路径 `lower_coll.rs::dyn_list_recovery` 继续用原主线的标量恢复与常用列表入口。嵌套和对象才生成组合函数。`coll.rs::a2x_dyn_unpack_list_with` 从共享容器读取，错误时回收已转换前缀。`pack_expr_to_dyn` 删除多余的列表克隆，使用借用直接装箱，语义保留原列表及别名。未发现需要扩展默认发布支持面的改动。

新普通源用例单跑约 0.16s。两项生成运行时复验约各 0.01s，从显式准备好的二进制执行。完整日志的命令、时间、工具与输入摘要见 [计划 §9](../plans/archive/1322-a2r-dynamic-list-recovery.md#9-复审记录)。按两个阶段执行 `ace-a2x`。准备 563.814s，机器占用等待 305.193s。发现 20.780s，执行进程 107.493s，nextest 用例执行 87.256s，执行命令墙钟 129.246s，清理未单列。实际为 670 执行，661 PASS、9 FAIL、15 SKIP。


## 合入阻断

| 发现 | 当前失败和来源对照 | 恢复条件 |
|---|---|---|
| F-1322-01 · A2PY catalog | `tests_1255::a2py_covers_all_157_platform_source_ops_and_keeps_pure_zero_bloat` 在 `rt_sys_ext.rs:1136` 仍以 172 和实际 180 失败。相同问题在 1321 原主线独立复现。1323 `4c3f28dcb9` 已提供目录测试与具名拒绝适配。 | 完成修复的独立交付或明确共享前置，在 1322 冻结候选上重放。 |
| F-1322-02 · Web Rust 源边界 | `boundaries::source_face_no_forbidden_references` 在 `web_lib.rs` 发现 `a2r_std`。1322 未修改该文件，1323 的独立组同样失败。 | 对正式 Web/Rust 生成的中立运行时边界取证并修复，保留原守卫的意图与实际发射断言。 |
| F-1322-03 · PLAN-981 标量包路径 | `plan981_age_package_a2r` 4 项与 `plan981_rust_public` 3 项均进入 `lower_program`，处理 `__age_p_hidden_widget_view_0_0` 时拒绝 `ListNew`。1323 的独立组记录有七个同首错。 | 修复标量包选择与受检隐藏视图的边界，按原输入与 Rust 执行 oracle 重跑七项。 |

三个失败域均须交付后重放受影响并集。保留 1322 工作树及必要日志，暂缓合并。1323 完整 AutoEdit 窗口、1324 Windows 产品与 Linux 联验各保留其独立状态。

## 最终复审 · 2026-12-10

`review_scope: final` · `outcome: pass`。Codex 在 1322 工作树复核原实施及修复后的冻结树。本会话也执行了共享门修复，对该修复使用实际完整组和逐项反例复验。Plan r2 的 AC-01、AC-02 不变，验收对象见 [计划 §7 与 §9](../plans/archive/1322-a2r-dynamic-list-recovery.md#7-验收标准)。

- 冻结合入基面 `3080fc14247ca19559b4ecff911d6cfe44a753f3`，复审实施 `cf00499c3390b7d08878d3170f5c685e01f14cb5`。前一受测提交 `a44b9b2d15f32a2a1f05ed2f6ddc16ca8eb3f846` 的完整 Git 树 `326ac6028593bb89037964db801006a5a48ae210`。重基前后固定组的所有实现、锁文件、测试和配置字节一致，九个提交逐一等价。同组 AutoUI `1b8235a4`、AutoDown `6cdc2630`、AutoWeb `60ff12fb`，AutoEdit 实际输入 `b46d850`。
- AC-01 复核借用装箱、嵌套物化、顺序和类型转换。正常源前门 16/16，实际 Windows merged 安全输入显示 `中文🐦`，坏元素和坏源各触发一次回滚。生成代码的前缀清理及别名控制 2/2。实窗使用已有 `assemble_event_program_module`，与本轮变更的独立标量入口 `lower_program` 分开，旧定向证据覆盖的处理路径与输入未变化。
- AC-02 用同一工具实跑真实 AutoEdit，越过列表恢复、文件树装箱及其后续读取，在 `auto.widget.console.clear.v1` 具名停止。该宿主能力保留在 PLAN-1323，安装与业务签收保留在 PLAN-1324。
- F-1322-01 已关闭。复用 1323 的 A2PY 平台目录测试，正向确认全部当前端口，保留八项外部 view 负控。门内实跑 0.032s。
- F-1322-02 已关闭。`web_lib.rs` 发射的路径仍交下游，编译器自己的词法标识符和 Cargo 依赖继续受查。门内源码断言 1.971s。
- F-1322-03 已关闭。独立标量入口只略过已受检、绑定命名且无引用的生成视图。调用、闭包、回调、初始函数和入口使用均保留。原七项实跑 Rust oracle 未改，分别通过 0.927–2.378s。

固定 `ace-a2x` 一次准备和执行，共 670 PASS、0 FAIL、15 SKIP。按实际名称对比原 670 项，仅 A2PY 用例依已验修复调整名称。实际用例执行 101.657s，准备 612.950s，机器占用等待 2586.038s，发现 22.341s，执行命令 146.685s。`git diff --check` 通过，调试和发布准备与上个冻结基面的 warning 类别对比无差异。没有发现未授权缩减或替代用例。保持 Linux/WSL 和里程碑性能的既有排除。

复审后的文档增量为 [ACE/AutoUI 当前规范](../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1322--受检动态列表的-a2r-读取与保存)。对账代码 `lower_coll.rs`、`coll.rs`、`lower.rs` 与 A2R 工具收据，确认范围限于已验路径。merge 阶段负责落主、路标与债务状态、报告归档及守卫清理。
