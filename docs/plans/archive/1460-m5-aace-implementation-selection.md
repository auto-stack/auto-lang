---
plan_id: PLAN-1460
status: archived
feature_name: "M5 · ACE 实现选择、透传与隔离"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P1
depends_on: [PLAN-1441, PLAN-1442, PLAN-1443, PLAN-1444, PLAN-1455]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1460] M5 · ACE 实现选择、透传与隔离

## 0. 变更摘要

**P1 · 已归档 6/6（受审实现 `9179a86ce3` → 变基落主线 `93587fc52d`，独立终审 `PASS`）。** 已在中立层 `auto-host-runtime::ace_impl` 定义 `--ace-impl=rust|auto` 与隔离身份并新增 `m5-ace-impl.rs` 真实父子研究命令（16 新测均 ≤4.924s），复核 1441 37 处调用与原 10 条待判，完成含 PLAN-1457 变基交点检查、Spark 4 组冻结并集与 SD-01 规范沉淀，并完成守卫清理。

**[第三批交接](../design/strategy/v06-m5-delivery-roadmap.md#third)（2026-12-25）。** [1463](../reports/plan-1463.md) 已在 `c2c3f9a30f` 交付 `invoke_ct` 的真实 ELF 调用与域修复。[1464](../reports/plan-1464.md) 已在 `941f026eec` 交付两层语义模块独立装配。T-01 以两案实测更新原调用清单，分别登记已证、待判与替换条件。1457 后交时补核装配差额。真实入口通过不能代签实现选择、缓存隔离或 Rust 服务可移除。

## 1. 目标

保持默认 RACE 可独立运行，显式选择 AACE 时证明请求确实到达所选实现。选择错误、缺件、错代须能定位，任何失败都不能暗换另一实现。

## 2. 架构方案

宿主在入口解析一次，以独立枚举携带实现身份。工具、子进程、会话、缓存和返回结果交叉核对。研究命令先选两实现共有的检查能力，产品完整组合归 M8.5-A。

## 3. 技术栈

Spark Linux ARM64，Rust 中立请求契约、现有 Rust 与 Auto 检查入口、真实子进程。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md)

[Design 78 的实现选择](../design/78-v06-aace-and-product-architecture.md#ace-impl) 预拟 `--ace-impl=rust` 和 `--ace-impl=auto`。`crates/auto-host-runtime/src/ace_entry.rs` 的 `AceEngineChoice` 描述执行引擎。1449 的 debug 与 release 决定怎样制备 Gen1。三者及前端配置须能分别记录。

开工前须确认 1455 已快进、复核并登记生效。读取 [1441](../reports/plan-1441.md) 的 37 个调用点与 10 条待判，按主线重核。追溯宿主拼装的 `main`、`project_check` 和 `client`，逐项记录透传或不适用依据。用 1442～1444 的包、会话及缓存作为负控。无需等待所有在途案，禁止直接依赖其私有分支。

## 5. 详细设计

1. 核 `crates/auto-host-runtime/src/` 中立层的依赖图，新增实现选择类型和严格解析，保持旧入口和 `AceEngineChoice` 兼容。核 `crates/auto-ace-config/` 与 `crates/auto-lang-ace-host/` 调用边，不引入对研究包的产品依赖。
2. 在 `crates/auto-lang-ace-host/examples/` 新增 `m5-ace-impl.rs` 研究命令及对应测试，在同一合法、非法源码上分别调原 Rust 检查与 Auto 检查。记录父子命令、实际加载来源、工具版本及结果，验证子进程拒绝缺失或冲突的显式身份。禁止按文件存在性猜选。
3. 按实现、工具、包、配置、代次、目标和 ABI 约束会话、目录及缓存读取。撤下另一套工具单独运行，切换后拒绝旧产物和句柄。仅显式操作可恢复已验版本。
4. 逐条回填已证、待判与替换条件，交 M6 和 M8。与 1462 约定只读接口。首轮不改变发布物、平台支持与 Win 默认，不实施 AACE 产品全量切换。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` · ACE 实现选择及传递 | 只有执行引擎选择 → 独立实现身份、默认与拒绝规则 | 实现身份决定工具和会话可否复用 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | `cargo test --offline --locked -p auto-host-runtime --lib` 核省略、合法、未知和重复选项。运行 `cargo build --offline --locked -p auto-lang-ace-host --example m5-ace-impl` 后以独立进程运行研究命令，移除 AACE 可见性验证默认与显式 rust，显式 auto 核真实工具和同源结果。 | AC-01 |
| V-02 | 改子进程身份、撤工具、给错配置或损坏包，各自具名失败，另一实现启动计数为零。 | AC-02 |
| V-03 | 保持源码不变切换实现，注入另一代缓存、旧会话及异目标产物，均不能越界读取。显式恢复后只复用匹配项。 | AC-02 |
| V-04 | 对照 `cargo tree --locked --offline` 的实际产品闭包，重跑 1441 依赖检查、1442～1444 相关拒绝样本和默认入口，列明尚未覆盖的产品调用。 | AC-03 |

冻结组 `cargo t auto-host-runtime auto-ace-config ace-host ace-aac-frontend ace-aac-incremental`，另跑新增命令及实际消费者。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。1460 为十倍号，须核本次交付是否已覆盖，记录真实批次结论。

## 7. 验收标准

- AC-01 · work · 实现选择端到端可核，后端、制备模式和配置独立，默认无需 AACE。
- AC-02 · work · 错误选择、缺件和跨实现复用全部拒绝，无隐式切换。
- AC-03 · work · 产品依赖未倒置，清单逐项有依据与责任方，完整双轨仍交 M8.5-A。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放省略选择的默认调用和伪造子进程实现。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

从含合流点及上述交件的最新已验 `master` 建树。专树 `~/.codex/worktrees/lang-1460/auto-lang`，分支 `plan-1460-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1460`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，在主线复核调用清单、参数冲突与依赖方向，固定两侧共有检查及预期。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，实现选择类型、解析和研究入口，记录真实父子调用。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，补隔离、恢复与依赖回归，逐项注明 M6、M8 和 M8.5 的未验面。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03，核迁移案落地差额，再建独立工具根，复跑 V-01～04。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1460.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1460.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1460 r1 · outcome: pass · next: 待 1455 生效后 work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

**2026-12-25 · 排期复核。** 开工前置已满足，下一步为 T-01。未建实施树，未运行本案验证。

2026-12-25 · stage: work · PLAN-1460 r1 · outcome: execution_done（T-01～T-04 完成）· next: T-05 独立复审。
- **专树与提交**：`~/.codex/worktrees/lang-1460/auto-lang`（`plan-1460-dev`，base `master@7f98e9c2a6`，提交 `9179a86ce34cd06055ac5701fbe60cb8fd2227f4`），改动 4 文件 `+4546/-0`（`ace_impl.rs`、`lib.rs`、`m5-ace-impl.rs`、`m5_ace_impl.rs`），`Cargo.toml`/`Cargo.lock` 零改动，0 告警、`rustfmt --edition 2021 --check` 全绿、0 符号链接。
- **验证摘要（新鲜 `$P/t04`，dev/test）**：`auto-host-runtime --lib` 148/148、`auto-ace-config` 1/1、`auto-lang-ace-host --lib` 10/10 + `--test m5_ace_impl` 2/2 + `--example m5-ace-impl` 8/8（16 新测逐例 `0.174s–4.753s ≤ 10.000s`）；`aace-module-dependencies.py --check` PASS（37 调用点 0 违例 0 缺口）；1442/1443/1444 拒绝样本 1/1 + 2/2 + 3/3 通过；完成 37 处调用与原 10 条待判复核（6 条 1463 实证 M6 保留服务、2 条 RACE 产品调用、2 条保持待判）。首败已记录并关闭（大二进制全量 SHA-256 改为有界指纹、AACE 诊断 stage 预期校准、3 样本串联拆为 3 单测压进 ≤10s）。

2026-12-25 · stage: review · PLAN-1460 r1 · review_scope: final · outcome: pass（reviewed 5/6）· next: T-06 merge。
- **复审文档**：[docs/reviews/plan-1460.md](../../reviews/plan-1460.md)（原 doc-only commit `4718f19b72`，变基后等价 `32156cae16`），冻结 `reviewed_commit: 9179a86ce3`（变基 `range-diff` 精确 `=` → `93587fc52d`）。
- **独立重放**：16/16 新增单测逐例 `--exact` 全绿（`0.002s–4.924s ≤ 10.000s`）；AC-04 省略参数默认 RACE 人工重放 2/2（`0.141s`，`auto=0`）与伪造子进程身份 12/12（`0.101s`，`rc=2` 且对侧启动 0）；`aace-module-dependencies.py --check` PASS（`3.857s`）；L04 与产品闭包干净，0 阻塞发现。

2026-12-25 · stage: merge · PLAN-1460 r1 · outcome: pass（archived 6/6）· next: 同窗口待 1461/1462 合入后执行一次单实例 `cargo t all` 覆盖十倍号 1460。
- **变基与合并门禁（含 1457 `master@4399769018`）**：`git range-diff` 两提交精确 `=`；`aace-module-dependencies.py --assembled ×2 --identity ×2 --check` PASS（`15.558s`，1457 身份单元 25/25 OK + 1460 0 违例）；`m5-ace-impl` 8/8（`17.62s`）+ `auto-lang-ace-host --lib` 10/10 + `--test m5_ace_impl` 2/2；冻结 Spark 4 组并集（`auto-host-runtime` 148/0/0、`auto-ace-config` 1/0/0、`ace-aac-frontend` 156/0/3、`ace-aac-incremental` 41/0/0，`gate_passed=true`，`51.384s`；`ace-host`/`ace-facade` 因 `toolchains.json` Windows `.lib` 命名在 Linux 不适用已单列）。
- **沉淀、归档与守卫清理**：SD-01 写入 `docs/specs/auto-ac/aac-service-boundary.md#plan-1460-ace-impl`，发布 [docs/reports/plan-1460.md](../../reports/plan-1460.md)，更新 Design 78 与 M5 路线，`git mv` 至 `docs/plans/archive/1460-m5-aace-implementation-selection.md` 并 `--ff-only` 合回 `master`；守卫清理 `lang-1460` 专树、`plan-1460-dev` 分支与 `plan-artifacts/plan-1460`，刷新 `.retention/policy.json`。

## 10. 待澄清事项

由语言仓宿主负责人在 T-01 核定参数拼写，确认无冲突后实现。如需改变公开 ABI 或扩大产品默认，另行裁定。
