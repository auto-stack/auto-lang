# PLAN-1336 四仓工具绑定复审

2026-12-13，复核 c9bd710d9311e6d14e81ec767de5e7facab50b95 相对 68a7559928 的两个文件，结合 [前段复审](1336-windows-front.md) 和 [交付方复审](1336-delivery-owners.md)。本结论限 T-01，不替代最终联合复审。

## 实现与反例

沿 four_repository.run → bind_osconfig_tool → validate 跟踪真实输入。启动准备完成就记录应用路径与内容、daemon、provider 和工具绝对路径。ui-ti 的 Cargo 发现可以在同一路径重链工具，仅在此边界接纳新 SHA-256。执行结束对同一集合再核一次，收据消费端仍独立验证。新增用例覆盖路径变化、文件变化、根变化和执行阶段回退旧工具，均拒绝。没有变更命令、测试 ID、业务断言、超时和失败传播规则。

## 取证与结论

1. four10 首次记录的工具摘要过早，整轮未准入。工具日志与实跑观测均为 74772d6da9cd84dcb8848a10bee66a3f12cfeb22d62e4d25d6ad83bb26074f26。已重新核对 admit12 收据 acf042d59dcee9d741915f17dd72f791b681d912b9df737a2976116466a92f02 的工具、outcome 和 lang_web_e2e.run_exit。复用相同输入的实际结果，由既有验证器准入。此处没有发生第二次四仓全跑。
2. 定向脚本 19/19。cargo t web-delivery-controls generated-delivery-controls 两组各执行 19、15 个，全部通过，整命令退出 0。固定组结果摘要 39560fbc0f2d9472105bd3d46a720552c8187bf5e6cdefb18f621a60471fcbc5。定向数不再累加。
3. 逐行核查 diff，git diff --check 无输出。Python 改动未引入调试输出和跳过分支。固定收据不覆盖主线后续变更，联合验收仍需主线回归。阶段复审通过。
