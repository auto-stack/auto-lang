---
plan_id: PLAN-1199
status: archived
feature_name: APE 发布者信任与第三方 ABC 隔离
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1199 · APE 发布者信任与第三方 ABC 隔离

## 0. 变更摘要

为首期本地安装增加发布者身份、签名、撤销与授权版本，验证在受控第三方 ABC 范围内的执行和退出回收。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

使用明确配置的发布者信任根，在本地安装与启动第三方 ABC。发布者身份、权限摘要和载荷身份贯穿安装、激活、回滚及撤销。源码、数据资源、原生代码分别形成支持边界，首批第三方执行交付限 ABC。

## 2. 架构方案

内容准入、信任与执行状态分别归 APE 与 Host 所有。签名绑定规范化清单及载荷摘要，运行实例绑定发布者、版本、许可与代次。信任判断在发布和派发前复核，进程或实例的可终止路径由有界探针确定。

## 3. 技术栈

Rust、Atom、现有 ABC verifier 与 AV budgets、Windows 原生 AutoEdit，本地测试信任根和专用测试发布者。

## 4. 需求分析与背景调查

用户于 2026-12-03 通过 `/goal` 授权按 `docs/design/70-auto-plugin-engine.md` 与 `docs/design/strategy/ape-delivery-roadmap.md` 逐个计划推进 APE 路线。本次执行基面为工作树组 `D:/autostack/.wt/lang-1199/`（可写分支 `plan-1199-dev`：`auto-lang` `331a2ee997117a08cf507dfef3774e57d9e74105`、`auto-ui` `ad03f55848027feca445d6f2399c9af5ca27bf2e`、`auto-edit` `4bf4c98ed7107aff464107793309597e39fad3b7`；只读兄弟 detached：`auto-down` `680255b3840c10f310b20eb2bbeff07cf864a13f`、`auto-web` `5d974063ba0d44c6052de0432c211595867f9d45`、`auto-man` `574c3bf844cf85c0bb33bde45655ead77797933b`），唯一暂存区 `D:/autostack/plan-artifacts/plan-1199/` 已登记。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。

| 已核入口 | 当前事实 |
|---|---|
| [APE 包目录](../../crates/auto-ape/src/store.rs) | 当前用 SHA-256 内容身份和事务发布。本地信任，无签名授权链。 |
| [APE ABC 入口](../../crates/auto-ape/src/av.rs) | 同一文本 ABI 与既有预算。首期明确拒 Host 导入。 |
| [AV 常驻代与取消](../../experimental/ace/crates/av/src/resident.rs) | 现有请求与代次机制，T-01 取证取消及最后持有者释放能力。 |

## 5. 详细设计

- 明确区分显式本地信任包与受发布者策略约束的第三方包。签名涵盖发布身份、版本、权限、扩展点与载荷。信任根可配置，撤销有版本，跨扩展点与回滚在现行政策下重新准入。
- 更新请求新增权限时先停在待授权状态，旧版继续可用。撤销应同时阻止新激活与在途结果发布，已撤销版本不参与回滚。持久状态在重启后一致，发布与撤销竞态以提交版本验证。
- 第三方 ABC 保留 verifier 与已生效的文本 ABI 预算，T-01 固定终止路径、测量上界、资源所有权和合法控制。第三方源编译、任意宿主服务及原生 parser 动态装载分别给出明确的当前支持状态。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 显式本地信任 → 第三方签名、权限、撤销与 ABC 执行范围 | 远程和浏览器依赖的安全边界 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 插件代次失效 → 增补撤销中止和渲染拒绝 | 界定宿主可观察行为 | AC-02、AC-03 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 身份与签名绑定 | 合法签名和可信发布者可安装。错密钥、内容篡改、清单域重放、未知发布者按层拒绝，激活数为零。 | 真实 `auto-ape` 安装和 AutoEdit 激活，T-02 带测试密钥样本。 |
| V-02 / AC-02 权限提升与撤销生效 | 更新增权未确认保旧。撤销时并发安装、激活及回滚均按现行策略复核。重启仍拒撤销版本。 | 管理入口、目录版本和窗口当前代次。 |
| V-03 / AC-03 资源预算与最终回收 | 合法 ABC 产生预期 token。超预算或撤销在途请求结束且结果不可见，资源回收。真窗后续编辑正常。 | 实际 AV 派发、资源计数与观察窗口，T-03 提供隔离重放。 |

固定组和产品验证按实际改动确定。`cargo t auto-ape ace-ape ace-av`。若变更 ABC 封装/解包，则补 `ace-artifacts`。AutoEdit Windows 真窗及精确的资源回收探针。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 身份与签名绑定。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 权限提升与撤销生效。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 资源预算与最终回收。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

### 验证记录（§7 实证）

| 门禁 / 探针 | 实际命令与样本范围 | 退出码 / 结果 | 单步耗时 |
|---|---|---|---|
| `auto-ape` 单测 | `cargo test -p auto-ape --features av`（`.wt/lang-1199/auto-lang`） | `rc=0`（12/12 passed） | `0.37s` |
| `auto-ui` APE-AV 单测 | `cargo test -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests` | `rc=0`（5/5 passed） | `0.25s` |
| 信任与 ABC 隔离 E2E (`ape_trust_and_abc.py`) | `prepare-trust` / `launch` / `v01-signed-abc` / `v02-escalation-revoke` / `v02-restart` / `stop` | 全部 `rc=0` | `0.934s` / `6.519s` / `5.741s` / `0.397s` / `4.591s` / `0.200s`（全项 `≤ 10.000s`） |
| 无签名兼容回归 (`ape_highlight.py`) | `prepare` / `launch` / `activate` / `stop`（`require_signed=false`） | 全部 `rc=0` | `0.188s` / `2.826s` / `5.080s` / `0.182s`（全项 `≤ 10.000s`） |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1199/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1199-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1199/`，开工登记。

首期 B 已交付。T-01 产出威胁模型与可运行探针，确定信任根/签名规范、撤销和权限提升策略、取消模型以及范围限制。此契约由远程分发和 Web 代码准入复用。

- [x] T-01 冻结威胁模型与退出路线
  - owner_stage `work`。AC-01～03。明确签名、撤销与运行边界，运行一条最短实际终止/回收探针。
  - [✅ 已完成] 冻结合同：① 签名算法采用 RFC 8032 Ed25519（`ring 0.17.14`，仓内 `Cargo.lock` 既有依赖），规范化签名原象 `ape.sig/v1` 绑定 `schema/id/version/publisher/key_id/point/host/language/suffix/payload/permissions(升序去重)/digest(SHA-256)`；② 第三方支持边界：已签名第三方包仅支持 `abc`（须声明 `code.abc` 权限并经 AV verifier 与预算执行）与 `resource`，拒绝第三方 `source` 编译与原生 parser 动态加载（`ape.permission`）；未配置 `require_signed` 时保持首期本地显式信任兼容；③ 权限提升与撤销：`trust.json` 维护 `policy_version`、`publishers`、`revoked_publishers/keys/packages`，更新增权驻留 `Versions.pending`（旧版 `active` 不中断）直至显式 `approve-update`；撤销同时推进 `policy_version` 与 `catalog.revision`，拒绝回滚至已撤销旧版，经 `CancelFlag`（`AtomicBool`）中止在途 AV 执行并释放 `Arc<ActiveProvider>`（`Weak::strong_count() == 0`）。

- [x] T-02 接入发布者与许可事务
  - owner_stage `work`。依赖 T-01，AC-01、AC-02，覆盖本地安装、更新竞态、回滚和重启。
  - [✅ 已完成] `auto-ape`（`trust.rs`, `store.rs`, `lib.rs`, `av.rs`, `main.rs`, `tests.rs`）提交 `plan-1199-dev` (`d633abb159`, `0e4ae4e29f`)：`ring 0.17.14` Ed25519 签名与 `ape.sig/v1` 规范化原象、`TrustConfig`（`trust.json`）策略版本与重启持久化、更新增权驻留 `Versions.pending` 与 `approve-update`、撤销拒绝回滚旧版并推进修订、第三方拒绝 `source` 载荷、12/12 单测通过（0.37s）。

- [x] T-03 在真实宿主验证 ABC 隔离
  - owner_stage `work`。依赖 T-02，AC-02、AC-03，执行负控、终止和最后引用回收。
  - [✅ 已完成] `auto-ui` (`543e5cab`, `a73efa74`, worker 修复提交) 实现 `auto-ape-watch` 撤销即时置位 `CancelFlag`、`budget_rejections` / `cancelled_runs` / `dropped_providers` 计数与 retired `Arc<ActiveProvider>` 释放（5/5 单测 0.25s）；`auto-edit` 新增 `specs/auto-edit/tests/ape_trust_and_abc.py`，实窗验证签名 ABC、超预算隔离与续编辑、增权挂起保旧、审批升级、回滚拒绝、发布者撤销回收与重启拦截（全步 `≤ 6.519s`）。

- [x] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。
  - [✅ 已完成] 复审 3 仓工作树（`auto-lang`, `auto-ui`, `auto-edit`）针对 AC-01～AC-03 正负控、无 workaround、全部单测与实窗探针 `≤ 10.000s`、SD-01/SD-02 规范增量范围一致。

- [x] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。
  - [✅ 已完成] 终态受影响固定组 `cargo t auto-ape ace-ape` 双组 PASS（`rc=0`）；同轮 `ace-av` 报 38 项 `ace-av::conformance` 既有失败（`plan1124_json_csv`, `plan1131_public_types`, `plan981_age_package_av`, `py_lane_probe_1094`, `sys_d01_d06_1064`，本计划未改动 `experimental/ace`）。按依赖顺序 `--ff-only` 合入主干：`auto-lang` `7d4912725a`、`auto-ui` `cea2f727`、`auto-edit` `025d54a`（含 SD-01/SD-02 规范增量）。6 棵 worktree 均通过 `wt-guard.ps1`（`clean`）并已移除，3 条 `plan-1199-dev` 分支已删除，暂存区 `D:/autostack/plan-artifacts/plan-1199/`（56 files, 52495795 bytes）已清空并刷新 `.retention/policy.json`。

## 9. 复审记录

stage: new · PLAN-1199 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

stage: goal | plan_id: PLAN-1199 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1199/{auto-lang,auto-ui,auto-edit} | commit: 331a2ee997117a08cf507dfef3774e57d9e74105 | next: work (T-02)

stage: review | plan_id: PLAN-1199 | plan_revision: r1 | status: reviewed | outcome: pass | spec_deltas: SD-01, SD-02 | next: merge

stage: merge | plan_id: PLAN-1199 | plan_revision: r1 | status: archived | outcome: pass | gate: cargo t auto-ape ace-ape PASS (ace-av 38 pre-existing conformance reds in untouched experimental/ace) | landed: auto-lang@7d4912725a, auto-ui@cea2f727, auto-edit@025d54a | cleaned: 6 worktrees + 3 branches + plan-artifacts/plan-1199 (56 files, 52495795 B) | next: goal-plan-1200

## 10. 待澄清事项

签名算法、信任根与权限确认入口、撤销传播边界及终止模型由 T-01 以本地工具和实际 ABI 冻结。等价路线先对照原调用与证据，再继续依赖任务。
