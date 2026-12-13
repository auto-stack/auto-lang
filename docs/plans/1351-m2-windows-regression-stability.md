---
plan_id: PLAN-1351
status: drafting
plan_revision: 1
feature_name: m2-windows-regression-stability
author: [codex]
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-tool-execution, auto-test-case]
current_step: 0
total_steps: 6
---

# [PLAN-1351] M2 Windows 最终回归与失败清零

## 0. 变更摘要

2026-12-13 用户同意为 Windows M2 新建独立收尾计划。沿用 PLAN-1336 的已交付结果，追查反复出现的 D-954-2，清查 AutoLang 现役 Windows 正确性测试，在正常并发下核验最终主线。保留已有本地标签及 v12 原件。本计划未执行测试。

## 1. 目标

明确哪些用例实际运行、哪些有有效的同源证据、哪些按原条件排除。消除范围内的未解决失败和漏跑，给出可发布提交及其与现有标签的关系。不能用一次串行重放、放宽超时、自动重试或删减用例完成签收。

## 2. 架构方案

沿用现有 Cargo 固定组和主线单实例回归。先按测试身份对账，再用真实 Windows 进程定位问题。优先修正已证实的夹具时序问题，若证据指向生产代码，则在对应实现修复并覆盖受影响消费者。保留进程所有权、截止和管道语义，不引入第二套测试调度器。

## 3. 技术栈

Windows 原生 PowerShell、Git、Rust/Cargo、cargo-nextest、`scripts/test-groups.toml`、`auto-tool-execution` 的 `te-child` 子进程及现有批量回归收据。测试材料统一放入 `D:/autostack/plan-artifacts/plan-1351/`，开工时登记用途与持有人。

## 4. 需求分析与背景调查

- [路线图的 M2 联合签收](../roadmap-v0.6.md#v06-m2-tag-gate)、[ACE 路线的联合签收](../design/strategy/ace-m2-delivery-roadmap.md)、[仓库总览](../specs/overview.md)与[固定组规范](../specs/auto-test-case/module-selection.md)界定本轮范围。Windows 产品已签收，Linux、WSL 与发行版交付留给 M3。UI、Man、AGE 专属套件沿用各仓证据，只有本次改动实际影响的部分需要补验。冻结 v12，不换包、不重复跑 29 个入口。
- 起草时 AutoLang `master` 为 `331dff2832b2ac4dc23508349d7fcb884e6adc93`。本地附注标签 `v0.6-M2` 解引用为 `cae97b7a8f1d86cdab21446c894b642d15ef9828`。二者间 12 个文件均在 `docs/` 下。开工和最终回归均重新核实输入，保留其他会话的在途改动。
- [PLAN-1336 复审](../reviews/1336-windows-joint.md)与[批量台账](.last-batch-regression.json)记录同一份准备产物的两次执行。四线程首跑 34/35 次调度通过，`auto-tool-execution` 49/50，唯一失败在 2 秒内未见孙进程心跳。单线程重放 35/35 次通过，1,606 项通过、14 项条件排除。上述数字属于历史固定组，不能推出裸 `cargo test` 或当前所有专项均通过。
- [D-954-2](KNOWN-DEBT-AND-RISKS.md#d-954-2--auto-tool-execution-非拥有后代就绪证据) 及标签内旧批量台账记录同类失败。根据[工具执行契约](../specs/tool-execution/project.md)，`DirectChildOnly` 只终止直接子进程。现有测试在检查结果分类前等待首个心跳，首败无法区分后代未启动、已启动但未写入、心跳读取失败或生产路径异常。并发负载仅是待查因素。
- 只在 AutoLang 修改本计划所需代码及簿记。跨仓或接口变动若超出既定范围，列明实证、影响与待决事项。已归档计划不重开，已批准的退役负控与现役行为分列。

## 5. 详细设计

### 用例对账与失败归因

按工作区、包、目标、原生用例名、特征与平台核对根 Cargo 默认选择、daily、all 和 ACE 四个常规组。分开记录单元、集成和文档测试。记录未注册、过滤、忽略及排除理由。逐项查明现役缺口并补测，复用时列明源码、依赖锁、工具、配置、断言和证据路径。历史计数只作差异参照。

每个首败保留命令、提交、子项、首次诊断及退出码。先复现，再以同输入对照旧版与修复版，记录根因、永久用例和结果。基线已有的现役失败也须处置。条件排除不计通过，无法解释的缺测或失败阻止签收。

### 进程与时间边界

从 `crates/auto-tool-execution/tests/exec_lifecycle.rs` 的 `deadline_covers_blocked_stdin_with_unowned_holder` 追到 `src/lib.rs::run`、`src/win_stdin.rs`、`src/bin/te-child.rs` 的 `stdin-holder` 和 `heartbeat`（均相对该 crate）。核对根进程派生、stdin 管道实际阻塞、后代继承、PID 发布、首次和后续心跳、到期取消、API 返回及后代自退的先后。以同一计时基准或可关联事件取证，避免依赖固定睡眠。

保留 1 MiB 输入、250 ms 截止、`ExitKind::Timeout`、API 实测小于 1,500 ms、首心跳等待 2 秒、后代 5 秒寿命及 6 秒自退等待。证明后代在返回后仍活着且心跳推进，随后真实退出。等待自退在 API 计时之外。不得预写假心跳、提前杀死非拥有后代或把启动成本移出原有 API 计时来制造通过。

### 规范增量

当前无 SD 项。修复测试可靠性并恢复现有契约，不改变公开行为或测试选择规则。复审核对实际差异。若需要改动契约，先修订计划并明确目标规范与验收项。

路线图仅在收尾时据实补充最终回归身份和标签差异，保留原签收历史。债务关闭须有根因及正反例证据。

## 6. 测试设计

以下均为拟执行检查。work 在专属工作树做发现和定向验证，review 独立核对，merge 在冻结提交执行受影响完整组并负责主线回归。

| 用例 | 入口与输入 | 可观察结果 |
|---|---|---|
| V-01 | `cargo metadata --format-version 1 --no-deps`、`cargo t --list`、`scripts/test-groups.toml` 和 Cargo 清单、实际发现及子收据 | 对账 `cargo test` 默认范围、`cargo t`、`cargo t all` 与 `cargo t ace`。按包和目标具名发现、补跑可适用缺口，不能把 metadata 当作已运行清单。Windows 不启动 Linux/WSL 腿 |
| V-02 | `cargo test -p auto-tool-execution --test exec_lifecycle deadline_covers_blocked_stdin_with_unowned_holder -- --exact`，再以 `NEXTEST_TEST_THREADS=4` 执行 `cargo t auto-tool-execution` | 用真实子进程验证 §5 的阻塞、超时、所有权、持续心跳和退出。按已定位的触发条件反复核验，记录次数、耗时和每次结果。单线程仅作归因对照 |
| V-03 | 在同一生命周期测试与真实夹具中构造能区分根因的反例，核对已有 `run_admission_failure_is_named_and_threadless` | 未真正阻塞、后代未就绪或在返回前退出不能误判成功。无管道输入按原断言拒绝。证明旧路径暴露缺陷、修复后正例通过且负控仍能拒绝 |
| V-04 | 按 V-01 差集运行受影响完整组与消费者。ACE 常规组为 `ace-workspace`、`ace-adapters`、`ace-batch`、`ace-facade` | 在适用范围逐项核销，列出新增、缺失和失败。正式 `ace-perf`、实验和外仓专项遵循原条件，不据此声称裸 workspace 全绿 |
| V-05 | 遵循 [周期回归说明](../../scripts/full-regression.md)，在主检出单实例以 `NEXTEST_TEST_THREADS=4` 运行 `cargo t all`，保留原资源组、串行约束、重试及截止配置 | 核验提交、工具与配置指纹、ID、全部子项终态、首败和耗时。核查重试前失败，禁止靠重试签收。若失败则回到实施修复，针对新冻结提交重新验收 |
| V-06 | `git rev-parse HEAD 'v0.6-M2^{}'`、`git diff --name-status 'v0.6-M2^{}' HEAD`，核对回归覆盖提交、归档提交和原标签对象 | 明确已验证提交、后续差异、现有标签是否覆盖本次修复及发布建议。禁止自动移签、删签、另打标签或推送 |

## 7. 验收标准

- AC-01（work，V-01）形成可核对的 Windows 测试清单，每一差异有来源、归属及处置，未执行项不充通过。
- AC-02（work，V-02、V-03）D-954-2 有可证实根因、修复前后对照和永久回归。保留所有时间与所有权断言，无夹具残留。
- AC-03（work，V-04）各适用现役失败均有关闭证据，漏跑已补齐，无未知跳过、未归因失败或削弱断言。
- AC-04（review）从冻结差异和证据独立复核 AC-01～03、格式、警告、负控、未授权延期和规范影响，给出结论。
- AC-05（merge，V-05）冻结受影响完整组通过。合入后主线正常并发批次无失败，逐子项证据与 `.last-batch-regression.json` 一致，保留旧首败身份。最终候选不得依靠串行重放过关。
- AC-06（merge，V-06）归档、守卫清理、债务更新及发布建议可追溯。明确标签和验证提交是否一致，保留 v12、原标签、用户备份和 M3 交接。

## 8. 执行步骤

拟用分支 `codex/plan-1351-dev`，工作树 `C:/Users/zhaop/.codex/worktrees/lang-1351/auto-lang`。开工核对主线、工作树及依赖解析，按需使用同组真实兄弟仓或环境覆盖，不创建链接。主检出只做计划簿记、合入和规定的批量回归。

- [ ] T-01（work，无前置）核对 `Cargo.toml`、`scripts/test-groups.toml` 和历史收据，列出实名差集及计划补测项。V-01 → AC-01。
- [ ] T-02（work，依赖 T-01）在 §5 所列测试、夹具与执行器中定位并修复 D-954-2，验证原断言与负控。V-02、V-03 → AC-02。
- [ ] T-03（work，依赖 T-01、T-02）按差集补足现役用例，修复剩余失败，冻结实施提交，记录受影响组并交付复审。V-04 → AC-03。
- [ ] T-04（review，依赖 T-03）独立核对差异、用例清单及证据，更新 §9 和规范影响字段。未通过退回对应实施项。AC-04。
- [ ] T-05（merge，依赖 T-04）冻结受影响完整组通过后合入，主线单实例正常并发回归，核对子报告，更新批量台账。失败时保留首败、修复并重新复审，不能提前归档。V-05 → AC-05。
- [ ] T-06（merge，依赖 T-05）核对标签与最终候选，记录发布建议，更新债务、归档和留存登记。对专属树先跑 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际路径>`，确认 clean 后按仓规清理已合并工作树、分支及临时材料。V-06 → AC-06。

## 9. 复审记录

- 2026-12-13 · stage: new · PLAN-1351 r1 · outcome: pass · next: work。用户同意新建本计划，范围依据本轮六项建议、§4 所列提交、D-954-2 与 PLAN-1336 的 Windows 实测。已核对源码和原始约束，未执行 V-01～06。实施、独立复审、合入和发布核对均待进行。

## 10. 待澄清事项

根因由 T-02 用实证判定。若修复产生了原标签未覆盖的代码，T-06 提交具体候选和差异，由用户决定发布标签。该决策不妨碍测试、修复及提交建议。
