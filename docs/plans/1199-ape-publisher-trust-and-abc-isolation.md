---
plan_id: PLAN-1199
status: drafting
feature_name: APE 发布者信任与第三方 ABC 隔离
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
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

用户于 2026-12-03 要求规划首期后的路线。本次范围为草案编制和路线登记。实施候选仓为 auto-lang `6f0a245040`、auto-ui `f6bcf6fb`、auto-edit `dcf2fad`。开工重新核对实际基面及仓内规约。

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

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1199/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1199-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1199/`，开工登记。

首期 B 已交付。T-01 产出威胁模型与可运行探针，确定信任根/签名规范、撤销和权限提升策略、取消模型以及范围限制。此契约由远程分发和 Web 代码准入复用。

- [ ] T-01 冻结威胁模型与退出路线
  - owner_stage `work`。AC-01～03。明确签名、撤销与运行边界，运行一条最短实际终止/回收探针。

- [ ] T-02 接入发布者与许可事务
  - owner_stage `work`。依赖 T-01，AC-01、AC-02，覆盖本地安装、更新竞态、回滚和重启。

- [ ] T-03 在真实宿主验证 ABC 隔离
  - owner_stage `work`。依赖 T-02，AC-02、AC-03，执行负控、终止和最后引用回收。

- [ ] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。

- [ ] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。

## 9. 复审记录

stage: new · PLAN-1199 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

## 10. 待澄清事项

签名算法、信任根与权限确认入口、撤销传播边界及终止模型由 T-01 以本地工具和实际 ABI 冻结。等价路线先对照原调用与证据，再继续依赖任务。
