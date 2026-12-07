# PLAN-1253 独立复审

- stage: review
- review_scope: final
- outcome: pass
- reviewer: ACE Rust 路线 Codex，独立于 1253 实现
- Plan revision: 1
- reviewed_commit: `3274284b992436ea5dcb2a3798919153280ff464`
- source base: `df226395dfdb0b4ab218399f5d3db19505a52106`
- 执行身份: 同一计划工作树的干净验证快照 `cf81b201cdfd09b71a9b39a8687ad38a9eebbcfa`，在交付提交之上加 985 的两项输入发现修复。四笔 1253 提交在该快照中保持相同身份。

| 验收 | 核验结果 |
|---|---|
| AC-01 / V-01 | 八条 VM 旧跳转的活跃作者、Case、虚拟路径、入口和原 VM 判决均有冻结绑定。原分母及篡改负控 2/2 通过（9.839s、9.857s）。复核确认改 canonical oracle 能独立于别名哈希触发拒绝。 |
| AC-02 / V-02 | batch 复用原 Case 文档解析位置，继续从同一 check 解析独立 oracle。变更源时判决保持，单改 oracle 时源保持，删除作者失败。两次原完整组均 12/12 通过（nextest 25.441s、28.134s），原 15 条和 K1/K3/K10/tail 验证保留。 |
| AC-03 / V-03 | prepared 路径校验单一 case-parent、路径与内容哈希，发现阶段消费该已预备工具。真实 VM 包装消费者 1/1；清理进程注入配置后 infra-fixed 110/110。缺文件、错 SHA、缺绑定分别退出 2、2、1，均在输入构建前报 PREPARATION_REQUIRED。 |
| AC-03 / V-04 | 从原 nextest 事件重新按精确用例 ID 求交集，2,083 个原未执行身份全部找到终态，2,036 PASS 和 47 FAIL。保持原 ace-workspace 正式失败、原截止与适用条件；47 条候选红按 985 分工处理。 |

原命令与结果位于 `D:/autostack/plan-artifacts/plan-1253/`，独立对账程序及结果位于 `D:/autostack/plan-artifacts/plan-985/current-fix-forward/1253-intake/`。独立对账复用已核实的原执行收据，区分于 985 新合成候选的复跑。代码审查范围覆盖原分母投影、batch 作者定位、prepared 输入发现及兼容 legacy 组联合调度；新补的缺件检查沿用原入口和预算。

SD-01 核原义务及 canonical VM 作者绑定。SD-02 核 prepared legacy wrapper 只消费已验 case-parent，原父截止不充有效终态。两条增量随交付沉淀于原 feature-organized-corpus 与 module-selection 规范。

T-05 对接 985 的两项前置修复，核合成候选的正式入口、适用范围及受影响组。985 的其他红项和合成候选最终签发沿 PLAN-985 执行。
