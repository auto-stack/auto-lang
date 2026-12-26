---
plan_id: PLAN-1475
status: archived
feature_name: "M6 B3 · 长驻会话客户端、跨进程句柄与末次释放"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1458, PLAN-1462, PLAN-1468, PLAN-1470]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-host-runtime]
current_step: 6
total_steps: 6
---

# [PLAN-1475] M6 B3 · 长驻会话客户端、跨进程句柄与末次释放

## 0. 变更摘要

把语言仓样例里已验证的 `M5PS/1` 客户端提为可被宿主直接依赖的 Rust 接口。补齐进程重启、在途取消、持有与发布失配的测试，向 1478、1476 和 auto-ui 三案交同一套会话身份。

## 1. 目标

两个独立宿主连续检查同名工程，能各自保留历史诊断，撤销迟到结果，关闭后释放最后一份持有。服务重启并重新发出相同数值令牌时，旧客户端凭据必须失效。

## 2. 架构方案

`auto-host-runtime` 管连接、帧、身份及本地持有，Auto `check_session` 仍是服务端资源与请求代的权威。中立客户端只提供有界检查和只读快照。执行许可另由 1478 签发。事件发布仍走 `M4CE/1`。

## 3. 技术栈

Spark Linux ARM64，Rust 进程管理、Auto 工程会话、`M5PS/1`、`M4PC/1`、`auto.service-diagnostic/1`。不修改既有线协议，不让中立包依赖 AV、`ace-core`、`auto-lang-ace-host`、UI 或测试工程。

## 4. 需求分析与背景调查

[Design 78 §3.2](../design/78-v06-aace-and-product-architecture.md#m6-services) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@280aa28c7e`。当前仅获规划授权。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1458 协议](../guides/m5-project-session.md)的 `m5-project-session serve --frontend`（源码 `tests/aac-syntax/examples/m5-project-session.rs`） 持有长驻服务，每次检查仍可启动 Auto 子进程。`aac/driver/{project_session,check_session}.at` 核来源、当前字节、请求代及资源。数值令牌只在本服务存续期间有意义。
- [1462](../reports/plan-1462.md) 的 `tests/aac-syntax/examples/m5-host-session.rs` 定义 `M5psClient`、`project_m5ps_reply_envelope`。沿用 [1470 诊断合同](../specs/auto-ac/aac-service-boundary.md#plan-1470-service-diagnostics) 与 `crates/auto-host-runtime/src/service_diagnostic.rs`，保留四源映射和关联负控。
- [SVC-02/09/14、W4](../guides/m6-service-inventory.md) 要求真实宿主能独立消费。此案交客户端、配置与重放说明。UI-294/295/296 各自在外仓接入，不能用语言仓样例代签。

## 5. 详细设计

1. 在 `crates/auto-host-runtime/src/service_session.rs` 提供库入口并由 `lib.rs` 导出。提取收发、子进程回收、投影与有界解析，让原样例经库调用。保留独立帧对照。固定工具与前端身份，核长度、摘要、尾标、操作和响应关联，拒超长、截断、未知状态与重签错请求。具名区分传输失败、服务拒绝和可发布诊断。
2. 每次新连接分配不可复用的本地代次。会话绑定连接、实现、owner 和 token，请求再绑定 seq、入口、配置、前端、打开代、各文件版本与字节。结果持有绑定该请求、槽及代次、hold。用私有构造的类型承载，跨进程只传原协议字段。禁止凭裸数值重建或跨连接释放。
3. 分开 `submit/cancel/complete` 和同步 `check`。完成前再次验证当前快照及 `validate_correlation`，按文件一次性替换或清空。若服务端已前进而本地校验失败，隔离失配结果，保留上次良品，重新同步前不得签发持有。阻塞时先撤销本地发布资格，丢弃迟到帧。超时或断连须限时回收整棵进程树、失效连接、重开重检，单线程服务阻塞期间不得虚报远端取消成功。
4. 同一活连接中，`reset` 或 `close` 阻止读取旧的当前结果，显式持有仍按原快照读取。最后一个本地所有者负责一次远端释放。显式关闭可报告错误，`Drop` 有界兜底。失联时记录失效与进程回收，分开已确认释放和无法回读的远端计数。交 1478 只读身份和失效信号，交 1479/1480 取消语义。合入更新 B3 与 SVC-02/09，列 UI 三案使用的制备命令及同源输入。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 样例持有与诊断关联 → 连接代次、强类型持有、发布撤销和断连重建 | 外仓复用同一客户端 | AC-01～04 |

## 6. 测试设计

均待执行。按 [Gen1](../guides/gen1-build-modes.md)、[工程会话](../guides/m5-project-session.md) 与 [事件](../guides/m4-checked-events.md) 在同树制备普通、组件和单次对照。导出 `M5PS_TOOL`、`M5PS_FRONTEND`、`M5PS_COMPONENT_FRONTEND`、`M4PC_TOOL`、`M4PC_FRONTEND`、`M4CE_TOOL`、`M4CE_GEN1`、`M4CE_IDENTITY`。缺一必需输入即报阻断。T-02～04 新增库级及真实服务反例。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1475"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
cargo test --offline --locked -p auto-host-runtime --lib service_session
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-project-session -- --test-threads=4
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-host-session -- --test-threads=4
python3 -B scripts/aace-module-dependencies.py --check
cargo t auto-host-runtime auto-ace-config ace-aac-frontend ace-aac-incremental
```

- V-01 / AC-01　独立 Rust 消费者仅依赖中立库。单次与长驻同源对照，普通 `util.at` 的 UTF-16 `(0,28)..(0,34)` 与组件 `.d`、`.s` 两处精确命中，修复后逐文件清空。重签错请求、截断帧、同版换字节不得清空。核检查次数与用户程序执行 0 次。另取 UI-291 的 `widget` 最小实参发送和 1462 的 Panel，分别检验两协议对同一作者输入的接受范围。若无共同可用的组件样本，具名交生产方补齐，UI-296 采用行保持待验。
- V-02 / AC-02　同进程两会话和独立服务各两轮，核交叉持有 `21`、关闭后持有可读、末次释放后旧读 `20`、重放释放 `22`、旧槽复用失效。重启复用数值的旧令牌在本地拒绝，服务无新增操作。显式和析构路径均查真实释放次数。
- V-03 / AC-03　用屏障控制取消 `5`、过期 `13`、配置切换、服务阻塞、断连及修复重开。核最后一次有效发布、活进程、文件和新旧请求的终态。会话/结果/持有各触 4/4/8 与再加一，单结果触 32 行、8 文件、4096 字节及越界，按原层级核 `-4/17/16` 或更早帧拒绝，无截断。
- V-04 / AC-04　W4 同一长驻服务 30 轮好→坏→修复，夹持有、迟到及取消。健康关闭前核会话、结果、持有、引用、行和字节归零，退出后无子进程。输出进程次数及复制量供 C1，性能阈值另验。复跑固定组、依赖检查及三宿主原回归。

## 7. 验收标准

- AC-01 · work　可复用库由真实宿主调用，两个协议对照、诊断关联与保旧有效。
- AC-02 · work　跨主体、跨连接、跨代及重复释放均拒绝，历史结果按最后持有释放一次。
- AC-03 · work　取消、阻塞、断连和各容量边界均可恢复，未污染新会话。
- AC-04 · review / merge　W4 资源终态、依赖方向、样例兼容、SD-01 与外仓接入说明可复建。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1475/auto-lang`（`plan-1475-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1475`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [x] T-01 work · 核已归档输入、旧协议、两类前端及跨仓消费面，冻结 V-01～04 / AC-01～04。 [✅ 已完成]
- [x] T-02 work · 提取中立库，迁移原客户端和投影，保留独立帧对照，V-01 / AC-01。 [✅ 已完成]
- [x] T-03 work · 实现连接隔离、持有、显式释放与析构，V-02 / AC-02。 [✅ 已完成]
- [x] T-04 work · 补在途取消、断连、上界与 W4，交最小调用方，V-03/04 / AC-03/04。 [✅ 已完成：`99994b2b57`]
- [x] T-05 review · 同树独立追查句柄构造、假取消、重启误认、泄漏、依赖与遗漏，复验全部 AC。 [✅ 已完成：终审 `pass` `12ba082bb5`]
- [x] T-06 merge · 冻结复验，合回并沉淀 SD-01、清单与调用示例，交 1478、1476 和 UI 三案，归档清理。 [✅ 已完成：`auto-host-runtime`(159)+`auto-ace-config`(1)+`ace-aac-frontend`(156)+`ace-aac-incremental`(41) `gate_passed=true`]

## 9. 复审记录

- 独立复审终判 `pass`（`docs/reviews/plan-1475.md`，提交 `12ba082bb5`，0 阻断项）；详见 `docs/reports/plan-1475.md`。

## 10. 待澄清事项

提请确认由中立库承载共享客户端，沿用原帧。若必须持久化跨进程凭据，交宿主负责人另议协议版本，本案只承诺重连失效和重检。
