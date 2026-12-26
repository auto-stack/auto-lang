---
plan_id: PLAN-1476
status: archived
feature_name: "M6 B3 · Rust 进程内派发与非标量全局所有权"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1338, PLAN-1462, PLAN-1470, PLAN-1475, PLAN-1478]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md, docs/specs/auto-abi/resource-and-callback-bridge.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-abi, auto-av]
current_step: 6
total_steps: 6
---

# [PLAN-1476] M6 B3 · Rust 进程内派发与非标量全局所有权

## 0. 变更摘要

让 Rust 宿主直接调用已核准的 Auto 程序，返回有类型的值并持有非标量全局状态。向 UI-295 交可复用的进程内接口、正反例和关闭规则。

## 1. 目标

在两个隔离实例中执行同一份受检 ABC。每次派发不拉起外部执行器。跨代失败保留原实例，旧引用最后释放可观察。保留 1475 的进程协议作为来源与对照。

## 2. 架构方案

中立入口表达值、持有和错误，`auto-lang-ace-host` 负责准入、链接和派发，AV 管实例与作用域。调用前核 1475 身份和 1478 许可，结果提交前复核。跨边界禁止裸指针、容器布局、`ProgramSnapshot` 或 `AvValue`。

## 3. 技术栈

Spark Linux ARM64，`M5PS/1`、`M4CE/1`、AutoABI 适配、受检 ABC、`ace-av-core` 与 `ace-av`。预检及制备可有工具进程，进程内调用和运行时执行须单列。

## 4. 需求分析与背景调查

[Design 78 §3.2](../design/78-v06-aace-and-product-architecture.md#m6-services) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@280aa28c7e`。当前仅获规划授权。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1462](../reports/plan-1462.md) 的 `tests/aac-syntax/examples/m5-host-session.rs::link_published_abc` 从发布记录取 `abc_hex`，按 `global` 文本恢复 int 槽。`read_i32_globals` 只能读整数。`crates/av-core/src/program_snapshot.rs` 与 `crates/auto-lang-ace-host/src/lib.rs` 是实例和生产适配的核查点。
- [SVC-07/09、W4](../guides/m6-service-inventory.md) 与 [1338](archive/1338-ace-memory-safety-acceptance.md) 要求区分全局值所有者、外来只读视图及复制回退。沿用 [资源合同](../specs/auto-abi/resource-and-callback-bridge.md) 和 [宿主边界](../specs/auto-ac/aac-service-boundary.md)。1474 管同步批量数据，1480 管跨线程租约。本案只验同步派发的生命周期。

## 5. 详细设计

1. 新增 `crates/auto-lang-ace-host/src/inprocess_service.rs`，接中立库的值与结果合同，迁移样例使其消费同一入口。核发布方身份、源码/配置、签发请求、ABC 摘要、模块 owner、导出签名、全局槽类型/可变性及初始化函数。以受信期望核对实际解码内容，重验组装后的调用单元，拒绝错源、缺项、重复和越界。只有检查结果且无执行载荷的组件不能实例化。
2. 保留 Panel 原例。增加真实 Auto 服务，初始化并更新至少一个拥有所有权的字符串全局，返回有类型的结果。若现有事件生产方只支持整数，补齐所需生产与验证链，或用独立受检 Auto 模块经同一入口证明非标量路径，写清支持矩阵。不得直接在 Rust 伪造槽值、手拼 ABC 或声称所有组件均可执行。
3. 入口明确借用期、转移点和释放责任。视图仅在有效调用期内使用。跨期留存须复制或显式持有，受字节预算约束。对无效编码、超限、取消、重入和可捕获 panic 拒绝提交，回收临时值。不得让展开穿越 ABI。提交用候选实例或可回滚写集，先核撤权与当前代。
4. 关停先禁新派发，待在途调用退出，再按持有关系销毁。关停前取得的独立只读结果可保留至末次释放，不能重新派发。置换实例后拒绝旧票，修复后重新授权。记录活实例、视图、转移、复制、释放次数与进程启动数。合入更新 B3 和 SVC-07/09 的实际支持集及 UI-295 复建步骤。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 样例执行整数全局 → 受检发布、实例、执行许可与有类型结果 | UI-295 按同一准入实调 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/auto-abi/resource-and-callback-bridge.md | 单次视图与持有 → 全局值、回滚、关停和末次释放 | 复用 1338 反例 | AC-02～04 |

## 6. 测试设计

待执行。按 [事件指南](../guides/m4-checked-events.md) 和 [会话指南](../guides/m5-project-session.md) 制备同源工具，沿用 [1475](1475-m6-aace-session-handles.md) 的配置与 [1478](1478-m6-aace-ct-authority.md) 的授权负控。T-02～04 新增 `m6_inprocess_service`，包括外部 Rust 消费入口和真实事件。缺前置交付或必需输入时具名阻断。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1476"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
cargo test --offline --locked -p auto-lang-ace-host --lib --test m5_ace_impl --test m6_inprocess_service
cargo test --offline --locked -p ace-av --test p1007_foreign_views
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-host-session -- --test-threads=4
python3 -B scripts/aace-module-dependencies.py --check
cargo t auto-host-runtime auto-ace-config ace-aac-gen1 ace-aac-frontend
```

- V-01 / AC-01　真实 Panel 双实例，A 依次 `Add(7)`、`Add(5)` 读得 `[7,0,7]`、`[12,0,5]`，B 仍为零。宿主进程内观察执行计数，制备后每次派发新增进程为 0。错 ABC、owner、类型、代次、许可与只有诊断的输入均在派发前拒绝。
- V-02 / AC-02　用独立 Rust 值对照字符串从空值到 `"A中😀\0"` 的 9 字节及覆盖结果。释放源后再读，换实例后读旧持有。核只读借用、经过复制的脱离源结果、转移成功各自的地址有效期和真实析构次数。借用结束后不得解引用旧视图。
- V-03 / AC-03　复用 1338 适用反例，逐项注入预算差一字节、分配失败、非法视图、回调重入、可捕获 panic、执行中撤权和关闭后迟到。验证拒绝阶段、无外泄、旧状态与旧持有未污染、恢复后可用，末次释放一次。
- V-04 / AC-04　W4 同源 30 轮，记录检查和执行各自的工作量与计数，关闭后活实例、调用租约及所拥有字节归零。冻结受影响 `ace-av`、`ace-host`、`ace-facade` 组与上述命令。按 [1467](../reports/plan-1467.md) 核 Spark 可用范围，若 Windows 专用制备阻断，列明未跑项和 Linux 原目标逐项重放结果，不能用父命令替代。

## 7. 验收标准

- AC-01 · work　生产 Rust 接口实际执行已发布 ABC，前置检查和事件派发可独立计数，实例隔离。
- AC-02 · work　非标量全局跨调用真实存续，有类型返回、所有权与复制策略可复核。
- AC-03 · work　故障路径不提交候选，重开恢复，最终无泄漏或重复释放。
- AC-04 · review / merge　复核 1338 适用表、W4、依赖与生成适配，规范及 UI 接入说明与实测一致。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1476/auto-lang`（`plan-1476-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1476`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [x] T-01 work · 核 1475/1478 实际接口，冻结发布证据、适用反例与 V-01～04 / AC-01～04。
- [x] T-02 work · 提取进程内入口，核授权与真实事件、拒绝错源，V-01 / AC-01。
- [x] T-03 work · 接受检非标量全局、视图和有类型返回，V-02 / AC-02。
- [x] T-04 work · 补回滚、关停、析构、W4 和可独立复建消费者，V-03/04 / AC-03/04。
- [x] T-05 review · 同树独立追查替代执行、私有布局、重入、越权、资源与遗漏，复核全部 AC。
- [x] T-06 merge · 冻结复验，合回并沉淀 SD-01/02 和清单，交 UI-295、1480 与 C1/C2，归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1476 r1` · `outcome: pass`（草案已备）。
- `stage: review`（R1）· 冻结提交 `c343584603` · `outcome: needs_fix`（`eacf6951d7`）：阻断项 `F-01`（`InProcessServiceHost` 未在 `registry.consume` 前拒绝 `PermitOperation::CompileTimeEval`）与 `F-02`（`crates/auto-lang-ace-host/src/lib.rs` 模块排序 `rustfmt` 差异），另记观察项 `O-01`～`O-03`。
- `stage: review`（R2）· 冻结修复提交 `a2e801ac57` · `outcome: pass`（`83b31f6ceb`，[plan-1476.md](../reviews/plan-1476.md)）：`F-01`、`F-02` 与 `O-01`～`O-03` 全部闭环，`rustfmt` 7/7 零 diff、`aace-module-dependencies.py --check` 通过、7 项新增 `--exact` 单测均 `0.19s–2.87s <= 10.000s`。
- `stage: merge` · 变基主线（`git range-diff` 4/4 精确 `=`：`c82105d979` / `afa931103f` / `d7c2e6b679` / `7e534f9c9f`），冻结固定组并集 `auto-host-runtime`(166)+`auto-ace-config`(1)+`ace-aac-gen1`(53)+`ace-aac-frontend`(156) `gate_passed=true`（`52.017s`），Spark 显式 Linux 目标 `auto-lang-ace-host`(20)+`auto-ace-session`(5)+`p1007_foreign_views`(7)+`m5-host-session`(21)+`verify-joint` 全绿，`--ff-only` 合回 `master` 并沉淀 SD-01/SD-02、[报告](../reports/plan-1476.md)、清单与归档清理。

## 10. 待澄清事项

提请确认先以字符串作为非标量全局的必验类型。宿主负责人须在 T-01 记录事件生产方支持集与独立受检模块的区别。
