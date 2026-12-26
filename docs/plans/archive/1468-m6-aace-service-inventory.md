---
plan_id: PLAN-1468
status: archived
feature_name: "M6 · 服务清单、迁移依赖与成本样本"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1441, PLAN-1460, PLAN-1462, PLAN-1463, PLAN-1464, PLAN-1467]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 6
total_steps: 6
---

# [PLAN-1468] M6 · 服务清单、迁移依赖与成本样本

## 0. 变更摘要

把 M5 的依赖图、调用点、FFI 既有能力和新主线差额合成可执行的服务清单。输出为 [M6 后续拆案](../design/strategy/v06-m6-delivery-roadmap.md#services)和 M7 三组件共用的验收依据。

## 1. 目标

对一个具体调用回答谁发起、为何跨语言、使用哪份数据、谁释放、哪种失败会阻塞迁移。给出可重放输入、独立预期和成本比较方法。允许查出未实现能力，禁止把缺证据记为不需要。

## 2. 架构方案

从消费方沿调用追到实际执行点，再从 Cargo 闭包、Auto 装配与生成物反查遗漏。按服务组织多处调用，保留每个原始位置、调用方向和独立适用性。构建工具、仅测试、参考对照、保留原生服务和手写前端依赖分列。

## 3. 技术栈

Spark Linux AArch64，Git、Cargo 离线锁、Python 3、1441 依赖检查、1457 身份读取与 M5 实际宿主。沿用现有工具，交付 Markdown 清单。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 首批](../design/strategy/v06-m6-delivery-roadmap.md#first) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@0a43610bb3`。当前授权限规划。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1441 指南](../guides/aace-module-dependencies.md)的六个 Cargo 根、两档装配和手工调用清单覆盖不同事实。[1460](../reports/plan-1460.md) 原 37 处含 10 条曾待判的调用，其中 6 条保留桥服务、2 条 RACE 运行入口、2 条注册与动态库装载仍待判。
- [1462 §4](../reports/plan-1462.md) 五项、[1463 §4](../reports/plan-1463.md) 保留服务、[1464](../reports/plan-1464.md) F/T、[现行会话合同](../specs/auto-ac/aac-service-boundary.md)与 [AutoABI L-01～08](../specs/auto-abi/ffi-capability-gap-audit.md)共同定初始范围。核现行代码，例如 `crates/a2x-rust/src/foreign_bridge.rs::structured_i32` 已特判一种结果，不能直接套用 L-05 历史描述。
- `crates/source-query/Cargo.toml` 消费 core 和中立求解器，`crates/source-cte/Cargo.toml` 依赖 query、lowering 与 av-core。两者已有职责分工。M6 要定位仍需移出的 Rust 私有数据、手写前端或执行依赖，避免重复拆包。

## 5. 详细设计

新增 `docs/guides/m6-service-inventory.md`。既有 `aace-call-sites` 块继续维护文件与符号，M6 清单按来源键引用，另记服务归属和实测差额。按服务分表，每行保留稳定键、文件和符号、生产者与消费者、阶段和能力、传输与版本、ABI/目标、借用或转移、取消/最后释放、后端、重放命令、独立预期、现有证据、适用判定、缺口、责任方及关闭条件。将“必需且已验、必需待验、可替代待验、不适用、待判”分开。替代方案须过同一验收才可消除依赖。

1. 逐条映射 37 处，记录删除、改名、新增和一对多。核 `inventory::collect!`、`load_backend_cdylib` 的实际调用者与外仓证据，无新实证维持待判交 M8.5。按 `9c642cd295..HEAD` 核 Shell 流式输出、A2R 时间与文件接口、Decimal 等差异。未进入 AACE 的条目写明排除依据。
2. 从 AAC、AAV、AA2R、AGE、UI、LSP、SDK/插件、Man 与实际运行库回看。核前端 F/T、查询、CT、编译器自身和运行期授权，保留桥帧及子进程回收。逐一关联 L-01～08、D-1405-01、1462 五项、1469～1471 与 M7 领取条件。外仓按其主线提交读源码，分开样例与实际产品使用。
3. 冻结大模块发射、工程冷暖编译、图形帧批量提交和长期宿主各一份可重放输入，记录大小、批次、循环次数、结果摘要或人工判据、直接 Rust 基准和各适用后端、计时区段、复制/调用计数、峰值与终态。沿用既有预算并注明来源。没有已定阈值时列基线、建议上界及确认人，须在正式比较前确定，禁止看完候选再挑门槛。

合入后更新路线首批、后续依赖和待判项，链接清单。后续实施案维护自己改变的行。

### 规范增量

无。只交付可复核的调用与工作量清单，不改变现行编译、加载或权限行为。

## 6. 测试设计

全部待执行。work 在专树设置 `P` 后运行。准备输出用新目录，重复验证换目录。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1468"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
git diff --name-status 9c642cd295 HEAD -- crates tests aac scripts Cargo.lock
cargo tree --offline --locked -p ace-source-cte -e normal
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs
target/debug/prepare-m4-profile aac "$P/aac"
target/debug/prepare-m4-profile auto-plain "$P/auto-plain"
python3 -B scripts/aace-module-dependencies.py --assembled "aac=$P/aac" --assembled "auto-plain=$P/auto-plain" --identity "aac=$P/aac" --identity "auto-plain=$P/auto-plain" --check --graph-out "$P/graph.json"
python3 -B scripts/test_aace_module_dependencies.py
```

- V-01 / AC-01　核两档真实装配与正反向边。C1 每档 233 导入及 25/25 身份只作参照。用独立 `cargo tree`、源码和依赖工具既有负控验证错误方向或缺件会被识别。
- V-02 / AC-02　逐条交叉核 `scripts/aace-module-dependencies.py`、[1441 指南](../guides/aace-module-dependencies.md)的 `aace-call-sites`、[1460 归档](archive/1460-m5-aace-implementation-selection.md)及现行调用。先取 `ui=$(git -C "$HOME/autostack/auto-ui" rev-parse master)`，再用 `git -C "$HOME/autostack/auto-ui" grep -n -E 'M5PS/1|M4PC/1|M4CE/1' "$ui" -- crates` 核对宿主，勿读取其他分支工作区。抽查从调用点到代码及从新代码到清单各一条，验证误列 UI 已采用、遗漏新增调用会失败。
- V-03 / AC-03　每类成本样本核入口、输入摘要、预期与现有基准的对应。能运行的最小正控按源案准备后验证，未具备消费者则交具体阻断和恢复命令。无性能达标结论。
- V-04 / AC-04　独立复核四类样本和每个待判项，抽一项错误归属反查。纯文档交付核链接、命令和 `git diff --check`，不跑日常全组。

## 7. 验收标准

- AC-01 · work　两档装配、查询依赖方向和差异有实证，异常无静默跳过。
- AC-02 · work　37 处及增删逐条可回查，10 条历史归属、五项宿主缺口、L-01～08 与桥均有结论。三组件可分别读出必需、已验和受阻项。
- AC-03 · work　四类成本样本可定位、可区分错误结果，有预算来源或明确的待决门槛。
- AC-04 · review / merge　独立复核后按冻结提交更新清单、交接与归档，不宣称 M6 已签收。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1468/auto-lang`（`plan-1468-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1468`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [x] T-01 work · 核 1467 冻结值、当前主线及外仓提交，按 V-01 重建六根与两档图，AC-01。[✅ 已完成] `plan-1468-dev@94d10faf0e`、`Cargo.lock` `aba6d7b2…16e3`（0 diff）、外仓只读核实（`auto-ui/master@054fe4b4`、`auto-parser/main@1f0973b4`、`auto-man@030d9563`），`aace-module-dependencies.py --check` PASS（15.960s，84 包/6 根/40==40 边/233 导入×2/25/25 身份×2/37 调用点/0 违例），`test_aace_module_dependencies.py` 39/39 PASS（准备 50.085s + 运行 107.512s）。
- [x] T-02 work · 接 T-01，在新清单逐项核调用与外仓实际采用，V-02、AC-02。[✅ 已完成] 37 处调用点（`CS-01`～`CS-37`）逐条校验磁盘文件与符号并归入 `SVC-01`～`SVC-14`，补齐 `CS-38`～`CS-47`；实证 `auto-ui@054fe4b4` `M5PS/1` 0 命中（未采用）并首次查实原待判 `CS-36`（`auto-ui-runtime/src/lib.rs:205`）与 `CS-37`（`auto-ui-tools/src/run_vm.rs:1398`）的真实外仓调用方。
- [x] T-03 work · 接 T-02，补 L 项、三组件依赖和后续任务归属，按 V-02 反查，AC-02。[✅ 已完成] 核实 `L-01`～`L-08`（含 `foreign_bridge.rs::structured_i32` 实盘差额）、`D-1405-01`、1462 五项缺口及 AAC/AAV/AA2R 三组件独立阻断矩阵与 B1～B6/C1～C3 归属。
- [x] T-04 work · 接 T-03，锁四类成本输入与预算依据，合并 T-03 差额，V-03、AC-03。[✅ 已完成] 冻结 `W1-LARGE-EMIT`/`W2-COMPILE-CACHE`/`W3-GRAPHICS-BATCH`/`W4-LONG-HOST` 四类输入 SHA-256、独立判据、预算来源/待决上界，实跑 W3 最小正控 `plan981_age_package_av` 1/1 PASS（0.10s / 墙钟 0.265s），交付 `docs/guides/m6-service-inventory.md`（提交 `fed9d7b087`，SHA-256 `50f01eb8…44b104`，链接与 `git diff --check` 全绿）。
- [x] T-05 review · 接 T-04，在同树独立复核 V-01～04、AC-01～04，记录遗漏与判定。[✅ 已完成] 独立终审 `pass`（`docs/reviews/plan-1468.md`，提交 `0125654f61`，受审实现 `fed9d7b087`，0 阻塞项）。
- [x] T-06 merge · 接 T-05 通过，复核冻结文档和引用，更新路线、报告、归档及清理，AC-04。[✅ 已完成] `--ff-only` 合回 `master@0125654f61`，发布 `docs/reports/plan-1468.md`，更新 `v06-m6-delivery-roadmap.md`，归档计划并守卫清理 `lang-1468` 与 `$P`。

## 9. 复审记录

`stage: new` · `PLAN-1468 r1` · `outcome: pass`（草案已备）· `next: work`（待确认）。尚未实施、实测或独立复审。确认时登记批准版本与提交，按 §8 任务号同步原生任务跟踪器（如有）。执行时记录首败、重放、命令及子项、排除项、分段耗时和证据摘要。复审逐条核 AC、遗漏、绕行、债务、格式与警告。合入前在冻结提交验证，主线批次按实际交付另核。

---

### 2026-12-26 · stage: work (T-01～T-04) · PLAN-1468 r1 · outcome: execution_done · next: review (T-05)

- **专树与提交**：`/home/zpm/autostack/.wt/lang-1468/auto-lang`（分支 `plan-1468-dev`，基面 `master@94d10faf0ed8b7b79f2e3ae740f77a75b8c1689d`，实现提交 `fed9d7b087c44d34ec0d6591a6f30035ba0e5dad`，0 符号链接）；材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1468`；仅新增 `docs/guides/m6-service-inventory.md`（SHA-256 `50f01eb8c47d6615f8fec3126b4984d1b867b201e0a40100aeba16061e44b104`，262 行），`Cargo.toml`/`Cargo.lock` 与生产代码零改动。
- **依赖与外仓基线**：`auto-lang/Cargo.lock` `aba6d7b2…16e3`（0 diff）；只读 `auto-ui/master@054fe4b4`、`auto-parser/main@1f0973b4`、`auto-man@030d9563`、`auto-web@f5ea2536`、`auto-down@ec81459e`。主检出未提交文件 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 未触碰。
- **本轮实测记录（Spark Linux ARM64，dev/debug profile，无新增代码测试用例）**：

| 检查范围 | 结果与计数 | 准备/构建 | 执行 | 墙钟 |
|---|---|---:|---:|---:|
| `prepare-m4-profile` + `aace-module-dependencies.py --assembled ×2 --identity ×2 --check` | PASS（84 包/6 根/40==40 边/233 导入×2/25/25 身份×2/37 调用点/0 违例/0 缺口） | 38.091s + 0.407s | 15.960s | 54.458s |
| `PLAN_1441_ARTIFACTS=$P/dep-test python3 -B scripts/test_aace_module_dependencies.py` | 39/39 PASS（0 fail/0 skip，含 L01～L04 与过期调用点负控） | 50.085s | 107.512s | 157.597s |
| W3 最小正控 `cargo test --offline --locked -p ace-av --test conformance plan981_age_package_av::age_package_forwarded_empty_list_remains_writable_widget_state` | 1/1 PASS（0.10s 测试，无性能达标宣称） | 45.58s（首次编 conformance） | 0.10s | 0.265s（暖重放） |
| 链接检查 + 37 条 `CS-01..37` 磁盘符号逐一核验 + `git diff --check` | PASS（0 断链、37/37 实盘匹配、0 格式问题） | — | <0.5s | <0.5s |

- **首败记录**：首次执行 `test_aace_module_dependencies.py` 未传 `PLAN_1441_ARTIFACTS` 与 `--prepare` 报 `PREPARATION FAILURE`（exit 3）；首次运行 W3 用例误加 `--exact` 且漏模块前缀匹配 0 项。均已修正并取得完整通过结果。
- **待决交接**：T-05 独立复审（AC-01～AC-04）、T-06 merge（更新 `v06-m6-delivery-roadmap.md`、发布 `docs/reports/plan-1468.md`、归档与守卫清理）。不宣称 M6 已签收，不宣称性能达标。

### 2026-12-26 · stage: review (T-05) & merge (T-06) · PLAN-1468 r1 · outcome: pass · status: archived

- **独立终审（T-05）**：`review_scope: final`，`outcome: pass`，`reviewed_commit: fed9d7b087c44d34ec0d6591a6f30035ba0e5dad`，复审提交 `0125654f61a047c1fbf9aaff880eb2b1314e398b`（见 [plan-1468.md](../../reviews/plan-1468.md)），0 阻塞项。
- **合入与归档（T-06）**：`prepared` → `landed`（`git merge --ff-only plan-1468-dev` 至 `0125654f61`）→ `canonical_verified`（无 SD 增量，链接检查全绿）→ `archived`（[交付报告](../../reports/plan-1468.md)、更新 `v06-m6-delivery-roadmap.md` 与 `m6-service-inventory.md` 归档链接）→ `cleaned`（0 符号链接守卫清理 `/home/zpm/autostack/.wt/lang-1468`、删除 `plan-1468-dev` 与 `/home/zpm/autostack/plan-artifacts/plan-1468`）。主检出未提交文件 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 保持未触碰。

## 10. 待澄清事项

由服务负责人在 T-03 说明每一项待判的证据缺口。性能负责人在 T-04 提出无历史预算项的比较条件，正式成本验收前确认。此案不预先承诺速度或移除 Rust 服务。
