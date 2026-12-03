---
plan_id: PLAN-1200
status: archived
feature_name: APE 远程分发与插件目录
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

用户于 2026-12-03 通过 `/goal` 授权按 `docs/design/70-auto-plugin-engine.md` 与 `docs/design/strategy/ape-delivery-roadmap.md` 逐个计划推进 APE 路线。本次执行基面为工作树组 `D:/autostack/.wt/lang-1200/`（可写分支 `plan-1200-dev`：`auto-lang` `64260485d69de7c9c10683652501bf4c8af2a734`、`auto-ui` `cea2f727b1c228cacc589194ad2cf839d7f68414`、`auto-edit` `025d54a586ff235697e3da7af917ed553f47660e`；只读兄弟 detached：`auto-down` `680255b3840c10f310b20eb2bbeff07cf864a13f`、`auto-web` `5d974063ba0d44c6052de0432c211595867f9d45`、`auto-man` `574c3bf844cf85c0bb33bde45655ead77797933b`），唯一暂存区 `D:/autostack/plan-artifacts/plan-1200/` 已登记。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。依赖 [PLAN-1199 归档](archive/1199-ape-publisher-trust-and-abc-isolation.md)（已合入 `auto-lang@7d4912725a`、`auto-ui@cea2f727`、`auto-edit@025d54a`）。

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

### 验证记录

1. `auto-ape` 单测：`cargo test --manifest-path D:/autostack/.wt/lang-1200/auto-lang/Cargo.toml -p auto-ape --features av` → `14 passed; 0 failed; 0 ignored`（2.39s），`auto-ape` crate 0 warnings；含回环 HTTP 单测 `remote_catalog_install_cache_hit_and_rollback` 与 `remote_faults_truncation_mismatch_revocation_and_offline`（提交 `auto-lang@532a8ccd4b`）。
2. `auto-ui-runtime` APE 单测：`cargo test --manifest-path D:/autostack/.wt/lang-1200/auto-ui/Cargo.toml -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests` → `5 passed; 0 failed; 0 ignored`（0.27s）。
3. Dev 产物构建：`auto-ape.exe`（1.75s）与 `auto-ui-tool.exe --features ape-av`（2m 19s）均 0 error 编过。
4. AutoEdit 远程目录 E2E 探针（`specs/auto-edit/tests/ape_remote_catalog.py`，提交 `auto-edit@0a08f3f`）：
   - `prepare-remote ok in 0.924s`（wall 1.106s）
   - `launch ok in 3.323s`（wall 3.446s）
   - `v01-discover-install ok in 1.951s`（wall 2.076s）— 远端发现、v1 安装渲染 `constant`、v2 升级渲染 `keyword`、rollback 恢复 `constant` 全通过
   - `v02-faults-offline ok in 8.442s`（wall 8.607s）— 截断/错摘要/目录错配/无签名/302 重定向/未知源/撤销拒绝均失败且零推进零残留，断网重启保持活动版本与已撤销版本拒绝
   - `stop ok in 0.179s`
5. 冻结固定组门禁：`cargo t auto-ape ace-ape` → `PASS: auto-ape`（7 executed, 0 excluded）、`PASS: ace-ape`（14 executed, 0 excluded），0 failures。

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1200/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1200-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1200/`，开工登记。

发布者信任计划合入并提供签名包、撤销及权限升级负控收据后，T-01 才冻结远程可安装载荷、目录字段、身份绑定和暂存清理。

- [x] T-01 确认信任收据和下载边界
  - owner_stage `work`。依赖发布者信任计划。AC-01～03，固定单源方案、字节上限、干预点和诊断。
  - [✅ 已完成] 冻结合同：① 单一受信远端配置持久于 `<root>/remote.json`（仅允许 `http://<host>[:port][/prefix]`，禁止重定向，5s 连接/读取超时，目录 ≤128 KiB、清单 ≤2 KiB、载荷 ≤256 KiB，相对路径禁止 `..`/前导 `/`/`:`/`\`）；② 远端目录 `ape.remote-catalog/v1` 仅具发现权，暂存先校验 `Content-Length` 截断、精确 SHA-256、目录与清单 `(id, version, publisher, digest)` 一致性及既有 `TrustConfig::verify_package`（Ed25519 签名+撤销+载荷边界），再经 `PackageStore::apply_with` 事务提交；③ 内容寻址缓存 `<root>/cache/<digest>/` 仅保存已验包，临时下载使用 `tempfile::tempdir_in(&root)` RAII 清理，失败零残留、活动目录零推进。

- [x] T-02 接入下载缓存与本地安装
  - owner_stage `work`。依赖 T-01。AC-02、AC-03，埋设截断及提交竞态探针。
  - [✅ 已完成] 新增 `crates/auto-ape/src/remote.rs` 并接入 `lib.rs`/`store.rs`/`main.rs`/`tests.rs`（`auto-lang@532a8ccd4b`）：实现 `RemoteConfig`、`RemoteCatalog`、`RemoteEntry`、`RemotePackageStatus`、纯 std 有界 HTTP 客户端 `http_get_bounded`、`<root>/cache/<digest>/` 内容寻址缓存、`remote_stage`/`remote_install_with`/`remote_update_with` 及 CLI `remote-set`/`remote-list`/`remote-install`/`remote-update`；回环单测覆盖缓存命中、回滚、截断、摘要/目录错配、302 重定向、离线重启与撤销。

- [x] T-03 接入目录和真窗消费
  - owner_stage `work`。依赖 T-02。AC-01～03，补读取、缓存命中、旧版恢复与管理状态对照。
  - [✅ 已完成] 在 `auto-edit` 新增 `specs/auto-edit/tests/ape_remote_catalog.py`（`auto-edit@0a08f3f`），验证 `remote-list` 发现双版本、`remote-install` v1 / `remote-update` v2 / `rollback` v1 在 AutoEdit 真窗着色切换、6 类故障下载零推进零临时文件残留、断网重启保活及撤销保持拒绝。

- [x] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。
  - [✅ 已完成] 独立复核 `auto-lang@532a8ccd4b` 与 `auto-edit@0a08f3f`：目录发现权边界、SHA-256 与清单一致性校验、`TrustConfig::verify_package` 复核、`<root>/cache/<digest>/` 缓存命中、6 类故障零推进零残留及离线保活/撤销拒绝均已由单测与真窗探针实证；`auto-ape` 0 warnings，无临时 workaround；`SD-01`/`SD-02` 规范增量已沉淀。

- [x] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。
  - [✅ 已完成] `cargo t auto-ape ace-ape` 全通过（`auto-ape`: 7/7, `ace-ape`: 14/14）；`plan-1200-dev` 已 `--ff-only` 合入 `auto-lang` `master` (`fc9246d91e`) 与 `auto-edit` `main` (`8a50610`)（`auto-ui` 无变更无需合入）；6 个工作树均经 `wt-guard.ps1` 验证 `clean` 后移除，`plan-1200-dev` 分支、工作树组 `D:/autostack/.wt/lang-1200` 及暂存区 `D:/autostack/plan-artifacts/plan-1200/` 已清空，`.retention/policy.json` 已刷新。

## 9. 复审记录

stage: new · PLAN-1200 r1 · outcome: blocked（依赖 [PLAN-1199](1199-ape-publisher-trust-and-abc-isolation.md) 合入） · next: 依赖发布者信任交付后执行 T-01。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

stage: goal | plan_id: PLAN-1200 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1200/{auto-lang,auto-ui,auto-edit} | commit: 64260485d69de7c9c10683652501bf4c8af2a734 | next: work (T-02)

stage: review | plan_id: PLAN-1200 | plan_revision: r1 | round: 2 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | commits: auto-lang@532a8ccd4b, auto-edit@0a08f3f | checks: auto-ape(14/14, 2.39s), auto-ui-runtime ape(5/5, 0.27s), ape_remote_catalog.py(prepare 0.924s, launch 3.323s, v01 1.951s, v02 8.442s, stop 0.179s) | specs: SD-01(ape-host.md), SD-02(editor-store.md) | next: merge (T-05)

stage: merge | plan_id: PLAN-1200 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | landing: auto-lang@fc9246d91e, auto-edit@8a50610 | gate: cargo t auto-ape ace-ape PASS (7+14 executed, 0 excluded, 0 failed) | cleanup: wt-guard clean x6, worktrees/branches/plan-artifacts removed | next: PLAN-1201

## 10. 待澄清事项

首个目录服务使用可控单源。公共目录、多镜像、商业发布和原生 parser 的远程安装由各自后续合同负责。
