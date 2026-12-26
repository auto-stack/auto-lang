---
plan_id: PLAN-1470
status: archived
feature_name: "M6 · 四类宿主诊断与请求关联"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1450, PLAN-1458, PLAN-1460, PLAN-1462, PLAN-1467]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1470] M6 · 四类宿主诊断与请求关联

## 0. 变更摘要

把工程检查、受检事件、Rust 前端和宿主运行结果投影成同一版本的诊断与终态数据。提交诊断或采纳事件前，对照真实请求及源码代次。建立后续服务调用共用的错误表示。

## 1. 目标

让 Rust 宿主能区分可发布的源码错误、授权拒绝、资源不足、取消、过期和传输失败。不同来源须保留原始阶段、诊断、位置与关联信息。错请求不能清空当前诊断、发布 ABC 或改变运行实例。

## 2. 架构方案

沿用原有四个生产源，先在宿主侧做版本化转换，定义可独立编码、解码的值，再由实际发布方读取。`M5PS/1`、`M4CE/1` 与单次 `M4PC/1` 继续兼容。跨语言传值不暴露 Rust 枚举布局。执行权限仍由现有 `HostExecPermit` 独立判断。

## 3. 技术栈

Spark Linux ARM64、Rust 中立宿主、既有 JSON 与 TAB 协议、Auto 工程会话、Gen1 事件提取。使用现有序列化设施及原有资源上限。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 首批](../design/strategy/v06-m6-delivery-roadmap.md#first) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@0a43610bb3`。当前授权限规划。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1462 §4](../reports/plan-1462.md)与[宿主合同](../specs/auto-ac/aac-service-boundary.md#plan-1462-host-session)说明四套编码与 O-1 请求关联差额。`tests/aac-syntax/examples/m5-host-session.rs` 的 `parse_m4_projection` 读入内层 request，`parse_m5_reply` 读外层 rc、seq、发布行和可选检查结果。事件客户端另核 JSON 的 `request_id`。要在消费前核实每种操作实际携带哪些字段。
- `crates/ace-source-ast/src/diag.rs::Diagnostic` 含 stage、code、message、span 和可选 surface。`crates/auto-host-runtime/src/ace_entry.rs::AceOutcome` 有六种终态，`crates/auto-lang-ace-host/src/lib.rs` 承接运行结果。资源和传输失败不能降成普通源码错误。
- 1468 提供调用归属。1469 与 1471 无代码前置关系。UI 正式采纳和非标量所有权分别交 [B6、B3](../design/strategy/v06-m6-delivery-roadmap.md#services)。

## 5. 详细设计

1. 在 `crates/auto-host-runtime/src/service_diagnostic.rs`（新增）定义中立值与独立版本，`src/lib.rs` 导出。列出每种来源的必填、可选及禁止字段，明确长度单位和既有上限。保留来源协议、操作、原始阶段与代码、消息、精确字节区间、文件身份、版本、请求、快照、代次、组件或实例、终态和发布意图。可选字段缺失保持缺失，保留源有的结构化事实和多条诊断次序。值中不含授权对象、裸指针、可执行 ABC 或活动句柄。
2. `AceOutcome` 在中立宿主侧投影。`ace_core::Diagnostic` 在 `crates/auto-lang-ace-host/src/` 的适配层投影。工程与事件在 `tests/aac-syntax/examples/m5-host-session.rs` 解析后、提交前转换。共用一份类型与解码器，若需引用中立包只在 `tests/aac-syntax/Cargo.toml` 加测试侧依赖并核锁差异。禁止中立层反向依赖 core、UI 或实现包。
3. 先核原协议状态、计数和关联，再校验中立值。`complete` 内层回显与当前请求交叉核验，`read_hold` 按被持有的历史快照核验。无诊断的控制帧按其本身合同处理。缺关键字段、重复冲突、身份不合、越界位置或不支持的版本均不得发布。保留无需位置的合法终态。校验失败后可继续使用旧良品。
4. 用同一条真实消费路径核显式清空、成功与坏编辑。LSP 用作者文本转换 UTF-16，拒绝截断码点的区间。有效源码错误可以更新诊断，运行实例只接受匹配的已核准良品。失败、取消和迟到不产生清空、重复派发或新执行许可。

合回更新 M6 首批及 B3/B4/B6 接口交接。保留原始协议供回退，不改 UI 仓或替宿主接管产品。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 各源独立解析 → 增加共用版本化诊断值、请求核对、发布与保旧规则，保留旧协议 | 跨宿主可区分终态，拒绝错配 | AC-01、AC-02、AC-03 |

## 6. 测试设计

全部待执行。work 按 [1458 指南](../guides/m5-project-session.md)准备 `rules-v1`、`rules-age-component-v1` 的单次与持有包。按 [1449 指南](../guides/gen1-build-modes.md)制备 Gen1，再按 [1450 指南](../guides/m4-checked-events.md)准备同版事件身份。导出 `M5PS_TOOL`、`M5PS_FRONTEND`、`M5PS_COMPONENT_FRONTEND`、`M4CE_TOOL`、`M4CE_GEN1`、`M4CE_IDENTITY` 及单次对照需要的 `M4PC_*`。先构建全部被调用工具。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1470"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-project --example m4-project-check --example m5-project-session --example m4-checked-events --example m5-host-session
cargo test --offline --locked -p auto-host-runtime --lib service_diagnostic
cargo test --offline --locked -p auto-lang-ace-host --lib --test m5_ace_impl
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-project-session --example m5-host-session -- --test-threads=4
target/debug/examples/m5-host-session verify-joint
cargo tree --offline --locked -p auto-host-runtime -e normal
python3 -B scripts/aace-module-dependencies.py --check
```

- V-01 / AC-01　逐源使用真实成功或错误生产路径，例如 1460 的 `nosuch`。人工冻结一份合法字节样本和每类终态预期，跨编码/独立解码逐字段对照。六种 `AceOutcome` 各有用例，补无位置、同码异阶段、多条诊断及版本不兼容。构造值只能补边界。
- V-02 / AC-02　未保存双文件及 SelectDay 组件 `good → bad → repaired`。UTF-16 独立期望 `(0,28)..(0,34)`、`(3,42)..(3,44)` 和 `(3,46)..(3,48)`。另验 CRLF、emoji、空文档及 EOF。修复后显式清空，下一次读当前结果与旧持有分别匹配对应快照。
- V-03 / AC-02/03　用真实成功帧单改内层请求，重算外层长度、摘要和尾部，确保通过传输层后才被关联检查拦截。另换事件实例、代次、快照，验取消后迟到、坏帧及超限。不更新已发布状态。校验合法旧持有与无检查体控制操作，防误拒。
- V-04 / AC-03　沿 1462 派发合法 AGE 事件，核状态变化。对相同检查结果撤权或换代，拒绝且派发计数不增。确认生产者失败后重开能继续处理好输入，关闭释放无新增余额。
- V-05 / AC-04　work 和独立 review 核新例、旧协议与依赖方向。merge 复核冻结 `cargo t auto-host-runtime auto-ace-config ace-aac-frontend ace-aac-incremental` 并重放上述显式入口。核 `ace-host` 的实际 Spark 工具可用性，若仍受 1460 的 MSVC 准备限制，记录原错及显式宿主覆盖差额，不计通过。

## 7. 验收标准

- AC-01 · work　四个真实生产源对应同版值，独立解码与手写预期一致，原始诊断可追查，中立包无反向边。
- AC-02 · work　诊断只提交到匹配的请求，合法清空与失败保旧可区分，历史读和修复后再次读取均正确。
- AC-03 · work　错代、错实例、无许可、迟到均零未授权执行。原单次与会话协议仍可用。
- AC-04 · review / merge　冻结实测、独立复审和 SD-01 完整。按实际覆盖点登记 1470 主线批次责任。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1470/auto-lang`（`plan-1470-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1470`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [x] T-01 work · 核四源字段和 1468 行，记录真实旧帧与错 request 对照，V-01/03、AC-01/02。
- [x] T-02 work · 接 T-01，新建中立编解码、六终态映射及 Rust 适配测试，V-01、AC-01。
- [x] T-03 work · 接 T-02，将工程、事件和真实发布方接入校验，V-02/03、AC-02。
- [x] T-04 work · 接 T-03 与 1468 首版样本，重放许可、恢复、兼容及清理，核依赖变化，V-04/05、AC-03。
- [x] T-05 review · 接 T-04，同树独立变异并逐项核 AC-01～04，复查原协议缺字段的处理。
- [x] T-06 merge · 接 T-05 通过，冻结 V-05，沉淀 SD-01、报告、归档、清理，交主线按 `covered_commit` 核 `cargo t all`，AC-04。

## 9. 复审记录

- `stage: new` · `PLAN-1470 r1` · `outcome: pass`（草案已备）。
- `stage: final` · `PLAN-1470 r1` · `verdict: pass`（0 阻塞）· 原受审实现 `21cf628c07` / 复审文档 `9574c51e74`（[docs/reviews/plan-1470.md](../../reviews/plan-1470.md)）；无冲突变基至含 PLAN-1465 的 `master@d23ececfd3`（`git range-diff` 精确 `=`）后主线提交 `96cebc6432`（实现）与 `ed48fbe898`（复审）。
- `stage: merge` · 冻结固定组并集 `auto-host-runtime`（152/152，`0.584s`）+ `auto-ace-config`（1/1，`0.248s`）+ `ace-aac-frontend`（156/156、3 既有 ignored，`40.896s`）+ `ace-aac-incremental`（41/41，`9.538s`）全绿（`gate_passed=true`，`source_state == prepared_source_state == e1fabdb97ad1…`）；显式 `m5-project-session` 9/9、`m5-host-session` 12/12（4 项新例逐例 `0.80–5.27s <= 10.000s`）、`verify-joint` OK、`auto-lang-ace-host` 12/12+3/3、`aace-module-dependencies.py --check` PASS。`ace-host` 固定组受 Spark 上 `toolchains.json:128` Windows `.lib` 命名限制，不计通过。交付报告见 [docs/reports/plan-1470.md](../../reports/plan-1470.md)，SD-01 已沉淀至 [aac-service-boundary.md](../../specs/auto-ac/aac-service-boundary.md#plan-1470-service-diagnostics)。

## 10. 待澄清事项

宿主负责人在 T-01 核定无回显操作的关联依据。若已有协议确实无法区分两个合法请求，先提交反例与兼容方案，相关路径不得放宽校验。统一外部 ABI 的资源、许可与进程内调用留给 B3/B4。
