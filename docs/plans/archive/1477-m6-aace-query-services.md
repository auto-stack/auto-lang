---
plan_id: PLAN-1477
status: archived
feature_name: "M6 B4 · 生成前端、语义树与查询服务分层"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1441, PLAN-1457, PLAN-1464, PLAN-1468, PLAN-1470]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md, docs/specs/auto-semantics/source-query-session.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-semantics/source-query-session]
current_step: 6
total_steps: 6
---

# [PLAN-1477] M6 B4 · 生成前端、语义树与查询服务分层

## 0. 变更摘要
把 1464 的前端适配层 F 和语义树层 T 接到可独立调用的查询服务。让实际消费者通过有来源的查询结果决定复用与重算，向 1478 交付查询接口和失效样本。

## 1. 目标
在 `aac` 与 `auto-plain` 两档证明源文件经 F/T 产生的事实进入真实查询与消费路径。重开后能区分签名变化、仅函数体变化和缺失名称变为可见。保持消费者到查询层的单向依赖。

## 2. 架构方案
上层适配器先校验完整装配包，按需调用 F/T。查询层只接收版本化输入、只读事实及其依赖，不保留驱动或执行器。由现有绑定器与求解器负责原有语义。CT、AV、Native 和 A2X 各自消费同一约定，查询接口不得执行 CT 或授予执行权限。

## 3. 技术栈
Spark Linux ARM64，Auto 生成前端、`ace-source-query`、现有查询页存储、Rust 宿主与 AV 实际消费。沿用现行配额、平台选择、离线 Cargo 锁和 1441 分层检查。

## 4. 需求分析与背景调查
[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [规范总览](../specs/overview.md) · [服务清单 SVC-03](../guides/m6-service-inventory.md)

规划基线 `auto-lang/master@280aa28c7e`。当前仅授权规划，确认后可独立从当时已验 `master` 启动，只改语言仓。产品默认 RACE，AACE 显式选用，`aace-dev` 只读，Windows 和 Aunix 留 M8.5。

- [1464 交付边界](../specs/auto-ac/aac-service-boundary.md#plan-1464-semantic-modules)与 `tests/aac-syntax/examples/m5-semantic-modules/harness.rs` 已验先重开九模块再选 F/T。最小装配尚未证明查询消费者已采用。
- [普通源码查询](../specs/auto-semantics/source-query-session.md)的 `SourceQuerySession` 持有事实页。`aac/driver/query.at::frontend_reuse_bound` 提供 Auto 决策。`tests/incremental/tests/query.rs` 和 `real_flow.rs` 分别验证决策和普通编译流，后者走 Gen0。需补足从实际 F/T 输出到应用事实的证据。
- 沿 [1470](../reports/plan-1470.md)保留诊断关联。本案不改 1475 句柄、1476 进程内执行或 1478 的 CT 准入，不扩大生成文法范围。

## 5. 详细设计

1. 在 `tests/aac-syntax/src/` 提取可复用的 F/T 调用适配，保留 `m5-semantic-modules` 原入口及独立判据。`m4_profiles::reopen_assembled_profile` 核九模块和配置。F 仅七模块且无标准库，T 增加 `semantic_tree`，显式注入 `std.bytes` 与 `std.text`。未核准包不得进入查询。
2. 在 `crates/source-query/src/` 增加中立查询接口，沿用 `session.rs`、`consumer.rs` 和 `restore.rs` 的所有者、版本轴与准入规则。输入关联前端身份、源码快照、逻辑所有者、签名/函数体版本、能力及正负读取。输出区分事实、诊断、未支持与失效原因。旧调用可经兼容适配，跨服务不暴露 Rust 私有 AST 布局。
3. 选 `tests/incremental/tests/real_flow.rs` 的普通函数子集，经真实 F/T 取得作者范围和调用关系，用其生成查询输入并让消费方读取。至少一条既有产品查询路径经新接口产出受检结果，运行 AV 观察返回值。保持已有 Rust 绑定和求解责任，列明仍依赖手写前端的步骤。另进程重开核相同请求与已变请求。
4. 查询会话只读借用输入，事实页由会话及显式持有者管理。拒绝、取消和旧结果不得发布，失败后重验上次良品与下一次修复。保留 L01～L04 和九模块发布合同，禁止从查询层向上依赖执行器。

合入时更新 M6 B4、服务清单 SVC-03 及交给 1478 的输入、接口与剩余耦合。如调用点变更同步 1441 指南。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | F/T 最小装配 → 独立调用、来源校验和实际消费边界 | 保留整包准入 | AC-01、AC-03 |
| SD-02 | modify | docs/specs/auto-semantics/source-query-session.md | 进程内查询事实 → 补服务输入输出、复用条件及重开约定 | 供 CT 和后端单向读取 | AC-02、AC-03 |

## 6. 测试设计

全部待执行。work 在专树准备本轮新目录。显式测试拟新增 `m6-query-services` example，由 T-03 提供，复用下列两档环境变量。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1477"
mkdir -p "$P/tmp"
export TMPDIR="$P/tmp" AUTO_PLAN_ARTIFACTS="$P" M5_SEMANTIC_MODULES_AAC_DIR="$P/aac" M5_SEMANTIC_MODULES_PLAIN_DIR="$P/auto-plain"
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs --example m5-semantic-modules
target/debug/prepare-m4-profile aac "$P/aac"
target/debug/prepare-m4-profile auto-plain "$P/auto-plain"
target/debug/examples/m5-semantic-modules --frontend "$P/aac" --plain "$P/auto-plain"
python3 -B scripts/aace-module-dependencies.py --assembled "aac=$P/aac" --assembled "auto-plain=$P/auto-plain" --identity "aac=$P/aac" --identity "auto-plain=$P/auto-plain" --check
cargo tree --offline --locked -p ace-source-cte -e normal
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-semantic-modules --example m6-query-services
cargo test --offline --locked -p ace-aac-incremental-conformance --test query --test real_flow --test session_restore
```

- V-01 / AC-01　双档各重开并执行 F/T，核作者字节及调用目标。换档、缺模块、隐藏入口、反向导入、T 缺标准库逐个定位，不得换用手写前端。
- V-02 / AC-02　A 调 B，B 返回 3 改 4，程序实际返回 3→4，A 的签名依赖保持命中。再改 B 签名及补上缺少的 N，核真实页、求解次数、诊断与最终值。单换同型调用目标验证实际读入 F/T 事实，另以独立冷建对照。
- V-03 / AC-03　重放跨进程重开、能力或前端身份变化、错所有者、取消后迟到和修复。核首次命中/拒绝、旧页及修复后再读。检查 Cargo、Auto 反向边与真实调用者。
- V-04 / AC-04　work、review 复核定向用例及受影响组。按 [1464 §6](archive/1464-m5-aace-semantic-modules.md)准备 Gen1 与回放包，merge 冻结 `cargo t ace-semantics ace-aac-frontend ace-aac-incremental ace-comptime`。若动后端适配，补 `ace-spark-av`、`ace-spark-a2r` 与实际 Native 入口，逐组记录未执行项。

## 7. 验收标准
- AC-01 · work　两档严格重开，F/T 可分别调用，错误装配不能产生受信结果。
- AC-02 · work　真实消费者采用查询事实，独立预期、正负读取和失效实测一致。
- AC-03 · work　恢复和取消不污染旧状态，依赖图无倒置，剩余耦合有归属。
- AC-04 · review / merge　按冻结身份复核验收与两项规范增量，交 1478 消费说明。

## 8. 执行步骤
专树 `$HOME/autostack/.wt/lang-1477/auto-lang`，分支 `plan-1477-dev`。登记 `$HOME/autostack/plan-artifacts/plan-1477` 为唯一材料目录，按任务号同步跟踪器，计划簿记留主检出。

- [x] T-01 work · 核 1464 两档、`query.at` 与 `real_flow.rs` 现况，锁定真实消费者和反例，V-01/02、AC-01/02。 [✅ 已完成]
- [x] T-02 work · 接 T-01，在 `tests/aac-syntax/src/` 提取 F/T 适配并保持旧入口，V-01、AC-01。 [✅ 已完成]
- [x] T-03 work · 接 T-02，接入 `source-query` 与新增 `tests/aac-syntax/examples/m6-query-services.rs`，V-02、AC-02。 [✅ 已完成]
- [x] T-04 work · 接 T-03，补页恢复、取消与依赖反例，复核真实消费者，V-03/04、AC-03。 [✅ 已完成：`9c56618ace`]
- [x] T-05 review · 接 T-04，同树独立复核 AC-01～04、遗漏、回退、警告与格式，查验同型替换反例。 [✅ 已完成：终审 `pass` `c218cb9e0b`]
- [x] T-06 merge · 接 T-05 通过，冻结 V-04，合回主线、沉淀 SD-01/02、报告归档、守卫清理，AC-04。 [✅ 已完成：`ace-semantics`(310)+`ace-aac-frontend`(156)+`ace-aac-incremental`(41) `gate_passed=true` + `ace-source-cte`(55)]

## 9. 复审记录

- 独立复审终判 `pass`（`docs/reviews/plan-1477.md`，提交 `c218cb9e0b`，0 阻断项）；详见 `docs/reports/plan-1477.md`。

## 10. 待澄清事项

查询负责人在 T-01 核实两档可表示的共同输入与最小消费路径。若必须改变共享语义或持久格式，提交实证与兼容方案并先修订契约，保留未通过项。
