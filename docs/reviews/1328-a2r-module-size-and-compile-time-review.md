# PLAN-1328 r3 最终复审

2026-12-12 · `review_scope: final` · `outcome: pass`。复审由「排查 AutoOS Rust 适配问题」在同一聊天的冻结提交复审步骤执行。实现后重新读取实际输出、源码和帧文件。

- 主线基面 `7bd7478c8681780de3cbe0986108f2f72e6ebe1b`。生产实现 `df6eb3c6c067d05b2026dd845c1e1c4e6569d666`。复审提交 `8de0a06b6dc6014fd36eab37b28aff147dfd34fd`，树 `9e5a632d7776e6c1359d575d9b51d42bfc1598ce`，分支 `codex/plan-1328-dev`。
- r3 启动验收合同 SHA-256 `b70ac20e722d5ae029263dfab400609b6fe8fd48f07aa27e13aeb41470007f61`。依赖 PLAN-1327、PLAN-1329 和 AutoOS PLAN-096 的交付输入。候选独立工具组从 PLAN-096 的 `cd46a78e9c` 回移同一生产补丁，实际候选生产者为 `d2d102fe7d`。Rust 后端两个文件的代码改动逐行一致，AGE 包字段规则增量相同。最后一次提交只更新两处验证用例。 [候选依赖清单](../../../plan-artifacts/plan-1328/candidate-v2/repo-pins.json) · [读回复核](../../../plan-artifacts/plan-1328/review-product-readback.json)

| 条款 | 复核结果 |
|---|---|
| AC-01 | 按事件模块入口检查 std 运行时的错误传播、集合与记录的所有权、catch 和冻结集合路径。未知深清理 helper 保持原拒绝路径。2,037 项固定回归全过。原生验证 3/3。第二次分配失败时第一条记录已拥有的字符串释放至零，事务计数为零。下一次请求成功写入 3。 |
| AC-02 | Launcher 36.535 秒、Todo 123.201 秒、Notes 134.107 秒出帧。Launcher 与 File Manager 的生成 Rust 分别降至 5,605,500 与 8,595,803 bytes。File Manager 50.856 秒生成 DLL，旧 E0382 未复现。后端局部绑定 `let task` 的独立源码诊断仍在。 |
| AC-03 | 28 个交付 pin、入口摘要、清单、运行模式、观察窗口、工具链和 mpv 数据匹配。对实际生成的 19 个帧证据文件重新读回。原 16 项全保持，新增 Launcher、Todo、Notes。单次全量 865.188 秒，0 项超时，9 项无帧。 |

候选盖章和 V-NEG/B-A01 通过 5/5，用时 6.541 秒。两轮固定组的实际执行记录均保留。首轮的旧 `match` 形状断言和 AGE 包冻结值失败可追溯；用主线原文法重跑冻结值通过。更新后，动态和整数显示调用均检查错误传播，新文法用实际 AGE 包前门接收字段逗号、拒绝双逗号。邻接 profile 的冻结检查通过。普通冻结集合、显式作用域释放和后端独立诊断有实际覆盖。 [首轮固定组](../../../plan-artifacts/plan-1328/fixed-union-run/results.json) · [最终固定组](../../../plan-artifacts/plan-1328/fixed-union-final-run/results.json) · [主线文法对照](../../../plan-artifacts/plan-1328/base-age-grammar-fingerprint.log)

| 验证 | 实际范围 | 发现（秒） | 测试进程（秒） |
|---|---|---:|---:|
| `ace-a2x` | 674 过，排除 15，未终态 0 | 6.654 | 90.475 |
| `ace-source` | 1,363 过，排除 1，未终态 0 | 0.663 | 13.355 |
| 显式原生释放 | 3/3，另有一次故障单例复跑 | — | 1.20；单例 0.54 |

固定组以 debug 工具准备 76.642 秒，完整执行命令 112.466 秒，独立清理耗时未采集。显式原生释放总墙钟 3.092 秒，故障单例总墙钟 0.940 秒。更新的显示断言与文法断言在固定组分别用时 0.574 和 0.220 秒。准备和运行前均检查机器占用。 [准备清单](../../../plan-artifacts/plan-1328/fixed-union-final-prepared/prepared.json) · [本地计时](../../../plan-artifacts/plan-1328/fixed-union-final-wall.log) · [显式故障回归](../../../plan-artifacts/plan-1328/native-fault-final-case.log)

交付文档增量为现有 [ACE AutoUI Spec](../specs/ace-migration/m2-autoui.md#2026-12-12-plan-1328--a2r-桌面事件模块冷启动) 的 PLAN-1328 节。发布范围为标准库桌面事件模块传播错误释放语义、AGE 包逗号字段声明。GOAL-003 继续进行。固定 pin 的 File Manager 源码问题进入 AutoOS 原债务项。

全量的三次环境中断保留原始收据。有效一轮锁定所有生产者检出、离线解析 Cargo 依赖、直接调用 rustc 并保有链接临时目录句柄。调整了两份未跟踪的生成 Cargo 锁，候选与 app pin 沿用原值。 [可复跑审计](../../../plan-artifacts/plan-1328/report.md)
