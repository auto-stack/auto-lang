# PLAN-1328 r3 交付报告

2026-12-12 已完成复审并快进合入 AutoLang 本地 `master`。落地提交 `2d7266edbf708733e7c3b95e292abed8f7eb6194`，生产实现 `df6eb3c6c0`。复审提交 `8de0a06b6d` 的源码和 Spec 已在主线重新回读。 [归档计划](../archive/1328-a2r-module-size-and-compile-time.md) · [复审记录](../../reviews/1328-a2r-module-size-and-compile-time-review.md)

使用 PLAN-096 的 28 个交付 pin 和原 A2R 运行设置，全量 **19/28** 出首帧。累计基线的 16 项全部复现，新增 **Launcher、Todo、Notes** 三项。有效全量 865.188 秒，0 项冷启动超时。File Manager 在 50.856 秒完成 DLL，之后在 `src/back/downloads.at:185` 被 `let task` 局部名诊断阻塞。9 项仍未出帧。 [逐项审计及复跑配置](../../../../plan-artifacts/plan-1328/report.md) · [原始结果](../../../../plan-artifacts/plan-1328/runs/all-protected/report.json)

| 应用 | 结果 |
|---|---|
| Launcher | 36.535 秒，4 帧。生成 Rust 从 63,453,247 降到 5,605,500 bytes |
| Todo | 123.201 秒，5 帧 |
| Notes | 134.107 秒，5 帧 |
| File Manager | 生成 Rust 从 79,793,912 降到 8,595,803 bytes。旧 E0382 未复现，51.672 秒到后端源诊断 |

固定组 `ace-a2x` 674/674、`ace-source` 1,363/1,363，16 项排除，0 项未终态。debug 准备 76.642 秒，执行 112.466 秒。显式原生验证 3/3，故障注入新用例 0.54 秒。V-NEG/B-A01 5/5，候选 SHA-256 与 28 项输入回读通过。旧 `match` 形状和 AGE 包文法冻结摘要的首次两项失败均留存。 [固定组](../../../../plan-artifacts/plan-1328/fixed-union-final-run/results.json) · [原生故障验证](../../../../plan-artifacts/plan-1328/native-fault-final-case.log)

由于检出、Cargo 镜像和临时目录中断，前三轮保留为历史原始结果。有效轮使用锁定输入、受保护临时目录、本地 Cargo 依赖缓存和直接调用 rustc。Tetris、Todo 两份未跟踪的生成 Cargo 锁恢复到本机可解析的 `gimli 0.34.0`。交付 app pin 和 A2R 运行参数保持一致。 [复跑入口与候选清单](../../../../plan-artifacts/plan-1328/replay.md)


实现工作树通过 reparse point 检查后已移除，已合并的实施分支也已删除。File Manager 的固定输入与原始审计按 OS095-A2R-STARTUP-COVERAGE 留存。自动审批拒绝递归清理本计划的四个临时构建目录，返回原因 blocked by policy，缓存清理登记待续。 AutoOS 债务台账更新提交 7aa8dc0。
