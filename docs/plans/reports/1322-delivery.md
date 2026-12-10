# PLAN-1322 · Windows ACE/A2R 动态列表交付

2026-12-10 · r2。AutoLang `cf00499c3390b7d08878d3170f5c685e01f14cb5` 已合入 `master`。受检的 A2R `DynCast` 恢复嵌套和对象列表，以借用方式装箱，保留源和别名。异常时释放已经物化的前缀并保留原视图。

| 验证 | 实际结果 | 时间 |
|---|---|---|
| 语言前门列表用例 | 16/16 | 编译 37.14s，执行 0.22s，命令 37.529s |
| 同组工具构建与 merged 实窗 | `中文🐦`，一次 Rust handler，错误元素与假列表各一次回滚 | 工具 199.100s，实窗 4.232s |
| 生成运行时负控 | 2/2，错误前缀清理与源别名保留 | 准备 0.491s，命令 0.080s |
| AutoEdit 真实源码入口 | 越过列表恢复与装箱，在 `auto.widget.console.clear.v1` 处停止 | 98.287s |
| 完整 `ace-a2x` | 670 通过、0 失败、15 跳过。此前 9 项失败逐项恢复 | 准备 612.950s，等待 2586.038s，发现 22.341s，用例 101.657s，执行命令 146.685s |

AutoEdit 控制台和编辑器宿主由 1323 继续，Windows 发行 App 验收归 1324。Windows 固定组保留 Linux/WSL 和专项排除。

[归档计划](../archive/1322-a2r-dynamic-list-recovery.md) · [复审](../../reviews/1322-a2r-dynamic-list-recovery-review.md) · [正式规范](../../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1322--受检动态列表的-a2r-读取与保存)
