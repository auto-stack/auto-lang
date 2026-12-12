# PLAN-1326 · Windows A2R 桌面动态显示交付

修复 `e1f7c2c0ea0a84bd7443bf233e19852b8e9f6809`。受检桌面事件生成的动态成员显示调用动态助手，静态整数继续通过整数助手。目标应用的旧调用、修复调用和源码行在两轮证据中均已核对。

| 验证 | 实际结果 | 时间 |
|---|---|---:|
| 合入版 ace-a2x | 670 通过、0 失败、15 跳过 | 准备 97.170s，整命令运行 204.410s |
| 合入版三应用定向复跑 | Video Player 和 Photo Gallery 出首帧。Launcher 冷编译 240.646s 超时，生成 Rust 已调用动态显示助手。 | 271.432s |
| 原冻结基线 28 App | 28/28 完整执行，原始全量 6 通过；Syslog 与 Calculator 补跑恢复，累计确认 8/28，较基线新增 2 个 | 全量 1048.570s，补跑 16.971s |

原审计的所有冻结输入在候选回读时一致。合入版保持相同 App pin、240 秒预算和审计入口。运行时编译产物与收据使用独立冷缓存。

同一组 app 的原始基线参见 [AutoOS PLAN-095 审计](../../../../auto-os/docs/reports/plan-095-a2r-audit.md)。Launcher 的大模块冷编译边界见 [PLAN-1328](../archive/1328-a2r-module-size-and-compile-time.md)。

复跑使用 AutoOS 的 scripts/tests/audit_a2r_apps.py，参数和固定输入保存在 `D:/autostack/plan-artifacts/plan-1326`。原覆盖见 comparison.json、apps.json、full-audit/report.json 与 frame-recheck/report.json。合入版见 final-review/repos.json、final-review/three-apps/report.json 与 final-review/ace-a2x-result/results.json。

[归档计划](../archive/1326-a2r-desktop-dyn-display.md) · [复审记录](../../reviews/1326-a2r-desktop-dyn-display-review.md)
