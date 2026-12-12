# PLAN-1327 · ACE A2R 与 AV 后端交付

2026-12-11，r3 已通过复审并合入。AutoLang 交付 `8a567333edf4a78fe991cef8f2fbb8ea1223af16`，AutoUI 交付 `c00f6a61edde6869597aad716858ab49c65207d3`。AutoLang 测试提交 `f2a5098808` 后纳入复审文档，20 个实现提交均经 range-diff 核对等价。

| 验证 | 实际结果 |
|---|---|
| Windows debug 完整固定组 | 5,074 项中 5,073 通过，1 项同诊断基线失败，0 未终态 |
| 043 合入后的固定组刷新 | 五个完整组加 AV 74 项，共 2,656 项，2,655 通过，1 项同诊断基线失败，0 未终态 |
| AC-01、AC-05 | 零新增失败，原 27 项全部通过，原收据及预算保留 |
| AutoUI | 9 项 guest 和 3 项后端定向通过。Chat 示例的 `source.unsupported` 在主线与候选一致 |
| 候选验证 | 三件二进制 SHA-256 校验通过，V-NEG/B-A01 5/5，28 个 app pin 回读 verified |
| 三应用定向 | Video Player 6.242 秒发布 4 帧，Photo Gallery 6.850 秒发布 6 帧，Launcher 在 240.170 秒到冷启动预算 |
| 全量与补跑 | 28 项全部取得终态，单轮 890.427 秒、首帧 9/28。Sys Monitor 同配置两次单独冷跑分别用时 19.098、20.431 秒，各发布 1 帧。累计确认 10/28，与历史通过名单一致 |

修复覆盖两项包集合运行时、三项 Windows 原生检查、两项标准库校验、十三项 AGE/AV 检查及七项预算复验。另修复合入时发现的 Wave 2 宽场景入口回归，以及 AutoMusk 具名和位置记录构造中的整数上下文。AutoMusk 同 pin 定向 5.673 秒与全量 5.336 秒均出首帧。Native 所余断言在两侧的闭包指纹均为 `e9082b7f5289a35f`。

新确认的首帧应用为 0。Launcher、Jade Edit、File Manager 的生成 Rust 摘要与历史候选一致。Jade Edit 在 170.011 秒显露 `back::wsys` 的 `has` 局部名源码诊断，File Manager 在 231.733 秒显露 `E0382` 已移动值诊断。剩余源码和后端问题按 [AutoOS PLAN-096](../../../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md) 跟进，生成体量与冷编译按 [PLAN-1328](../archive/1328-a2r-module-size-and-compile-time.md) 跟进。

[逐应用审计](../../../../plan-artifacts/plan-1327/phase4-product-merge/report.md) · [复跑入口和 SHA-256 清单](1327-replay.md) · [复审记录](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md#r3-phase-4-最终复审) · [归档计划](../archive/1327-a2r-codegen-record-pack-and-av-backend-builtins.md)
