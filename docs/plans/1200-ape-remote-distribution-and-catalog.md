---
plan_id: PLAN-1200
status: drafting
feature_name: APE 远程分发与插件目录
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

# PLAN-1200 · APE 远程分发与插件目录

## 0. 变更摘要

在已交付的发布者信任契约上，经同一安装通道接入一个受信远端，验证下载、签名准入、版本缓存、回滚和目录发现。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

从一个受信源发现并安装资源或已获准的 ABC，发布仅发生在本地事务边界。网络、缓存或签名失败时继续运行最后允许的版本。第一批以可控 HTTP 测试源和 Windows AutoEdit 产品验证。

## 2. 架构方案

目录只提供可发现版本和候选摘要。请求由管理端发起，下载到有界暂存并校验完整性，然后交给现有 APE 安装事务。缓存按已验证内容身份管理，激活仍从本地已提交目录读取。

## 3. 技术栈

Rust、Atom/签名描述、HTTP 测试源、APE 管理入口、AutoEdit 原生消费。

## 4. 需求分析与背景调查

用户于 2026-12-03 要求规划首期后的路线。本次范围为草案编制和路线登记。实施候选仓为 auto-lang `6f0a245040`、auto-ui `f6bcf6fb`、auto-edit `dcf2fad`。开工重新核对实际基面及仓内规约。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。依赖 [PLAN-1199](1199-ape-publisher-trust-and-abc-isolation.md) 交付。

| 已核入口 | 当前事实 |
|---|---|
| [本地安装事务](../../crates/auto-ape/src/store.rs) | 候选先校验后换代，可复用安装、更新、回滚。远端候选需要相同准入合同。 |
| [管理命令入口](../../crates/auto-ape/src/main.rs) | 已有 CLI install/update/rollback/uninstall/status。 |
| [AutoEdit 供⑭](../../../auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md) | 原生 parser 分发另验供应链和平台边界。 |

## 5. 详细设计

- 目录信息与载荷分别观察。目录声明包 ID、确切版本、内容摘要和下载引用。安装前按签名和当前策略复核，目录内容只有发现权。限制下载字节、重定向、解包成本及本地目录边界。T-01 绑定实际 HTTP/缓存入口和可复现请求条件。
- 下载失败、摘要不符、目录错配、签名/撤销拒绝和并发提交冲突不得更新活动目录。已安装且仍被授权的内容可离线工作。已知撤销不因离线失效。失败后可重试，清理临时件，不保留无主文件。
- 在管理入口列出可选版本和已安装状态，同一受检安装通道用于目录选包与本地安装。首批产品验证只含单一信任源、安装、更新、回滚与卸载。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 本地信任准入 → 单一远端、缓存、下载和同事务发布 | 共用发布策略 | AC-01～03 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 真窗本地包 → 经管理端远程安装后的产品行为 | 固定掉线与旧版回退 | AC-01、AC-02 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 目录到实际运行 | 本地受控源列出双版本，选择、下载并通过已交付签名准入，打开真窗看到对应版本 token，显式回滚后变色。 | 真实 HTTP 源、`auto-ape` 管理及 AutoEdit 真窗，T-03 的端到端探针。 |
| V-02 / AC-02 错误下载及离线恢复 | 截断、错摘要/签名、撤销、断网、重试、并发卸载。失败无换代且旧版仍可用，已知撤销版仍拒，重启准确选择。 | 活动目录及回滚引用哈希、读回结果、暂存清单。 |
| V-03 / AC-03 目录描述与载荷身份 | 目录版本/摘要不符、未知来源或无签名载荷具名拒。管理端显示安装状态，正确的包有独立通过证据。 | 安装、查询与撤销同一路径，T-02 开启测试源。 |

固定组和产品验证按实际改动确定。`cargo t auto-ape ace-ape`。若新增通用归档载体，核改动后加入 `ace-artifacts`。实际 HTTP 源由本 Plan 只监听回环地址，AutoEdit 真窗按原探针验收。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 目录到实际运行。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 错误下载及离线恢复。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 目录描述与载荷身份。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1200/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1200-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1200/`，开工登记。

发布者信任计划合入并提供签名包、撤销及权限升级负控收据后，T-01 才冻结远程可安装载荷、目录字段、身份绑定和暂存清理。

- [ ] T-01 确认信任收据和下载边界
  - owner_stage `work`。依赖发布者信任计划。AC-01～03，固定单源方案、字节上限、干预点和诊断。

- [ ] T-02 接入下载缓存与本地安装
  - owner_stage `work`。依赖 T-01。AC-02、AC-03，埋设截断及提交竞态探针。

- [ ] T-03 接入目录和真窗消费
  - owner_stage `work`。依赖 T-02。AC-01～03，补读取、缓存命中、旧版恢复与管理状态对照。

- [ ] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。

- [ ] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。

## 9. 复审记录

stage: new · PLAN-1200 r1 · outcome: blocked（依赖 [PLAN-1199](1199-ape-publisher-trust-and-abc-isolation.md) 合入） · next: 依赖发布者信任交付后执行 T-01。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

## 10. 待澄清事项

首个目录服务使用可控单源。公共目录、多镜像、商业发布和原生 parser 的远程安装由各自后续合同负责。
