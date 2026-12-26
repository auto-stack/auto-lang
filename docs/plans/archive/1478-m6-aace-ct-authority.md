---
plan_id: PLAN-1478
status: archived
feature_name: "M6 B4 · 编译期调度、冻结结果与服务执行授权"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1463, PLAN-1468, PLAN-1470, PLAN-1472, PLAN-1475, PLAN-1477]
supersedes_spec_components: [docs/specs/auto-cte/source-query-integration.md, docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-cte/source-query-integration, auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1478] M6 B4 · 编译期调度、冻结结果与服务执行授权

## 0. 变更摘要
把编译期查询、调度、求值、冻结和结果准入分开。把 `HostExecPermit` 从语言仓宿主样例提升到实际服务边界。运行期允许的外部操作在编译期未获许可时必须零调用。

## 1. 目标
按当前请求与有效权限决定能否执行、命中缓存或发布。验证纯 CT 的真实执行、重开与失效，向 1476 交付可撤销的运行期许可。保持 Spark 禁止 CT 外部 provider 的约定。

## 2. 架构方案
1477 提供只读查询事实，CT 服务调度并核准结果，桥与 AV 只执行受检输入。1475 提供会话和持有身份，受信宿主按操作签发许可。检查成功、持有结果和已缓存值均不能产生执行权。中立层只持权限合同，具体执行在适配层。

## 3. 技术栈
Spark Linux ARM64，Auto CT 入口、`ace-source-cte`、受检 ABC、AV、AQ01/AR01 桥、Rust 宿主、S936 冻结页。保留原有预算、能力和诊断版本。

## 4. 需求分析与背景调查
[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [AMP 阶段权限](../design/79-amp-unified-meta-programming.md#amp-m4-m6) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [规范总览](../specs/overview.md) · [SVC-04/05/09](../guides/m6-service-inventory.md)

规划基线 `auto-lang/master@280aa28c7e`。当前仅授权规划。确认并接收 1472 的 Bridge、1475 的会话身份、1477 的查询接口后，在含三案的已验 `master` 上启动。只改语言仓，保持 RACE 默认、AACE 显式、`aace-dev` 只读。跨端归 M8.5。

- [源 CT 合同](../specs/auto-cte/source-query-integration.md)与 `crates/source-cte/src/service.rs` 的 `execute_ct`、`execute_expr_ct` 涉及求值和命中，`store.rs` 校验冻结页。`set_forbid_av` 用于辨别命中路径，不等同于权限撤销。
- [1463](../reports/plan-1463.md) 已验 Spark 标量 CT。1472 负责原生外部调用并保留 CT 拒绝。`tests/aac-syntax/examples/m5-host-session.rs::HostExecPermit::verify_for` 现核授权与代次。沿用 [1470](../reports/plan-1470.md) 的四源诊断与关联。
- 本案交付授权接口和真实边界验证。1476 后续接进程内受检 ABC，1480 验完整跨线程通知与取消竞态。两案均非本案前置。

## 5. 详细设计

1. 新增 `crates/auto-host-runtime/src/service_authority.rs`，由宿主掌管许可签发、撤销与消费。核 holder、操作、实现、连接和会话代次、实例、源码快照及已发布结果代次。拒绝错误持有者、撤权后复用和旧连接重放。诊断、ABC 和跨进程请求不可自授许可，许可不随冻结页持久化。
2. 在 `m5-host-session.rs` 的 AGE 派发与组件执行前使用真实许可校验，保留成功派发路径。撤权阻止新调用，迟到结果发布前再核身份和权限，拒绝时不改实例与上次良品。已获准的历史只读持有仍按 1475 释放，不能据此执行。
3. 在 `crates/source-cte/src/{product,schedule,service,store}.rs` 将查询事实、当前阶段和允许效果交给调度器，实际求值和冻结分别校验。在探测缓存、消费命中及发布前核现行权限、来源、类型和期限。用现有执行键和来源轴标识影响结果的输入。拒绝、取消或过期不写入可复用结果。通过上层适配接入，保持查询、CT 与中立宿主依赖方向。
4. 保留 `aac/host/cte-entry/invoke.at` 的静态域选择及 `crates/aac-bridge/src/execution.rs::run` 的 CT 域校验。编译器自身工具、运行期能力与回调上下文均不可透传给 CT 脚本。保留 1472 的原生正例。合入时更新 M6 B4、SVC-04/05/09，交 1476、1480 及 UI-295/296 按批准版本重放。UI-296 可用检查快照和持有代次申请生成产物的验证执行许可，须绑定候选产物身份，无须依赖 1476 的 ABC 执行入口。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-cte/source-query-integration.md | 已验求值与冻结 → 补查询消费、现行授权、命中重验和失败不发布 | 阻止旧结果越权 | AC-01、AC-03 |
| SD-02 | modify | docs/specs/auto-ac/aac-service-boundary.md | 样例按代次授权 → 增加服务许可范围、撤权和阶段隔离 | 分开持有、检查与执行 | AC-02、AC-03 |

## 6. 测试设计

全部待执行。work 按 [Gen1 指南](../guides/gen1-build-modes.md)制备本树编译器与桥，按 [1458](../guides/m5-project-session.md) 和 [1450](../guides/m4-checked-events.md) 配齐 `M5PS_TOOL`、`M5PS_FRONTEND`、`M5PS_COMPONENT_FRONTEND`、`M4CE_TOOL`、`M4CE_GEN1`、`M4CE_IDENTITY`。新测试由 T-02～04 加入对应目标。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1478"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export ACE_AAC_COLLECTIONS_LIB="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-collections-runtime
cargo test --offline --locked -p auto-host-runtime --lib service_authority
cargo test --offline --locked -p auto-lang-ace-host --lib --test m5_ace_impl
cargo test --offline --locked -p ace-source-cte --lib --test plan1365_ct_recovery
cargo test --offline --locked -p ace-aac-bridge --test conformance --test spark_hosted --test m5_spark_ct_entry -- --test-threads=1
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-host-session -- --test-threads=4
python3 -B scripts/aace-module-dependencies.py --check
```

- V-01 / AC-01　复用 1365 的 `sum(20,22)` 和 `sum(20,23)`，验首次真实求值 42、重开命中且 AV 新增执行 0、改参重算 43。单改权限、依赖或冻结页类型，核拒绝或失效阶段。撤权期间不得读得旧值，重新获准后用真实消费者再读。
- V-02 / AC-02　同版 AGE 与组件正例应真实改变状态。逐次只换 holder、操作、实现、会话、实例、快照或代次，另验撤销、重连及取消后迟到。另验同一快照换入不同的组件候选产物时旧许可失效。错误请求零派发、零发布，旧实例可读，新许可生效后恢复执行，最终持有归零。
- V-03 / AC-03　用同一 `print(42)` 的运行期输出及宿主派发 1 次作正控，未授权 CT 直接和经 helper 调用均为 0。另从执行边界送回调转交的运行期许可或有效原生 provider，核 CT 实际调用为 0，桥拒绝 `bridge.foreign-domain`。独立重放 `invoke_ct` 得 `I32(42)` 和 1472 原生 9/0/5。分列前端拒绝与执行器隔离，不以前者代签后者。
- V-04 / AC-04　work 与 review 核定向及受影响完整组，merge 冻结 `cargo t auto-host-runtime ace-semantics ace-comptime ace-aac-bridge ace-aac-gen1 ace-aac-incremental`，按 1472 重验双模式及宿主显式入口。核子项、排除与真实运行次数。

## 7. 验收标准
- AC-01 · work　查询、调度、执行与冻结职责可区分，冷暖、换参、撤权和恢复均有真实结果。
- AC-02 · work　许可与持有分离，错主体或旧状态不可执行，撤权和失败保旧可重放。
- AC-03 · work　运行期有真实效果，未授权 CT 外部调用严格为零，原生与标量 CT 既有正控有效。
- AC-04 · review / merge　无反向依赖，冻结证据、SD-01/02 与后续使用方交接一致。

## 8. 执行步骤
专树 `$HOME/autostack/.wt/lang-1478/auto-lang`，分支 `plan-1478-dev`。登记 `$HOME/autostack/plan-artifacts/plan-1478` 为唯一材料目录，按任务号同步跟踪器，计划簿记留主检出。

- [x] T-01 work · 核三项前置提交、`CtService` 和 `HostExecPermit` 原边界，冻结 V-01～03、AC-01～03。 [✅ 已完成]
- [x] T-02 work · 接 T-01，实现中立许可与两类宿主消费，补撤权、取消、错代测试，V-02、AC-02。 [✅ 已完成]
- [x] T-03 work · 接 T-02，接查询事实与 CT 服务，核冻结页、命中重验和实际回灌，V-01、AC-01。 [✅ 已完成]
- [x] T-04 work · 接 T-03，补 `m5_spark_ct_entry.rs` 与执行隔离反例，复验 1472 和依赖，V-03/04、AC-03。 [✅ 已完成：`bae7c29a7a`]
- [x] T-05 review · 接 T-04，同树独立反查真实效果、缓存、回调、遗漏、警告和格式，核 AC-01～04。 [✅ 已完成：终审 `pass` `735ede4744`]
- [x] T-06 merge · 接 T-05 通过，冻结 V-04、合回主线、沉淀规范与报告、归档及守卫清理，AC-04。 [✅ 已完成：`auto-host-runtime`(165)+`ace-semantics`(310)+`ace-aac-bridge`(12)+`ace-aac-gen1`(53)+`ace-aac-incremental`(41) `gate_passed=true` + `ace-source-cte`(57)]

## 9. 复审记录

- 独立复审终判 `pass`（`docs/reviews/plan-1478.md`，提交 `735ede4744`，0 阻断项）；详见 `docs/reports/plan-1478.md`。

## 10. 待澄清事项

T-01 由宿主与 CT 负责人核实许可撤销的生效点和实际回调传递路径。若现有语法提前拒绝，另以可到达的执行器入口验证隔离，禁止为取证开放 CT 外部能力。
