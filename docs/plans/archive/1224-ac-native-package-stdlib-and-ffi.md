---
plan_id: PLAN-1224
status: archived
feature_name: AC 原生包标准库、输出帧和 SQLite 验收
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-967, PLAN-975, PLAN-1064, PLAN-1065, PLAN-1180]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-io.md, docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-stdlib-data.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-native, ace-foreign-contract, stdlib]
---

# [PLAN-1224] AC 原生包标准库、输出帧和 SQLite 验收

## 0. 变更摘要

2026-12-04，接 [1064](archive/1064-ace-stdlib-byte-str-deferred-surfaces.md) 后延 AC D-01…D-09 / `OutBytes` 和 [975](archive/975-ace-m2-stdlib-data.md) 的 SQLite 包车道与文件腿，交 1068 T-03。

## 1. 目标

让原冻结的公共文件/路径/环境/进程/存储/ZIP 义务在直接 AC 包入口取得原生机器证据；补受检 FFI 输出帧和 SQLite 原业务可观察结果。

## 2. 架构方案

沿 [Design 73](../design/73-ace-m2b-parity-closure.md) §2，包闭包使用既有前门与 native `collections_units` 到 `PlatformCall`/`mn_pio_*` 的接缝，优先复用 [1180](archive/1180-m2-ac-network-and-transfer-completion.md) 已交模块。通过 967 的钉版 C provider 调 SQLite，纯 Auto 包装负责公开 API，C 依赖与许可显式入账。新增标准库能力同步验 AV/AC/A2R/A2PY 的适用方向以及 AV native/C/Rust 适用 provider。

## 3. 技术栈

`stdlib/ace/std/sqlite.at` 与现行标准库 Auto 源，`experimental/ace/crates/native/src/{collections_driver.rs,platform_io.rs,foreign_lower.rs,lower.rs}`、`foreign-contract` 的 `ResKind::OutBytes` 和 967 资源清单。

## 4. 需求分析与背景调查

[1218](1218-m2-streaming-https-and-image-scraper.md) 负责流式 HTTPS 与脚本消费；[1219](1219-m2-ffi-frames-avc-and-linux-providers.md) 负责 AV/C、Linux provider 与公共帧约定；[1220](1220-m2-storage-and-composable-io.md) 负责 `Storage<T>` 与 I/O 积木。三案未以计划文本承诺 1064 的直接 AC D-01…D-09、SQLite 包持久化和机器 `OutBytes` 的原收据。开工核对同身份已有结果；若已解决直接接收，若共享帧或某一 provider 由上述计划交付则按该切片依赖。Linux 已交与 NOT_RUN 以 [1063](archive/1063-ace-stdlib-linux-deferred-validation.md) 为准。用户授权立项。

## 5. 详细设计

从 `sys_d01_d06_1064`、`kv_zip_1064`、`bstr_1064_v_d09_file_read_bytes_cross_end`、`out_frame_1064` 和 `db975_*` 重建原 oracle。把编译、链接、真实 OS 行为和产物权限分别验。`OutBytes` 使用 ABI 资源 frame，保留 owner/origin/generation/rights、越界与守卫不变、`0<=n<=cap` 才向调用者发布。SQLite 先验证 `:memory:` provider 链，再跑原有文件库持久化、事务回滚及权限。Linux musl 不支持原 `cdylib` 产物的行沿既有边界，若支持合同要求新增 Linux 交付，先冻结真实可用的构建目标/供应方，再在专用环境运行。

### 规范增量

| delta_id | 操作 | 目标 | 规则变化及理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 记录已验 AC 包级 I/O、进程/存储与平台条件 | AC-02 |
| SD-02 | modify | `docs/specs/ace-migration/m2-host.md` | 明确 AC 机器输出帧和 ABI 守卫 | AC-03 |
| SD-03 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 记录 SQLite 包装、显式 provider 与实际文件事务边界 | AC-03 |

## 6. 测试设计

| 检查 | 区分性验证 | 关联 |
|---|---|---|
| V-01 | D-01…D-09 原业务用真实 PE 执行，核文件字节、路径结果、缺失/空 env、进程参数和退出、ZIP 与储存恢复。权限拒绝前后外部状态一致 | AC-02 |
| V-02 | 使用原 C / Rust provider 输出长度与内容一致；越界返回、错误代际、权限不足和守卫修改由实际机器路径拒绝，未提交的 out 缓冲可验证 | AC-03 |
| V-03 | 原 SQLite 包入口经过装配、实际运行，验证 `:memory:`、文件重开、提交/回滚、拒绝错误/缺失 provider 和越权路径 | AC-03 |
| V-04 | 受影响完整组 `cargo t ace-native ace-stdlib ace-foreign-contract ace-abi ace-m2-build`，保相同的 AV/A2R/A2PY 检查与适用 provider；特殊工具链项用原组显式复验 | AC-04 |

## 7. 验收标准

- AC-01（work）冻结每条原义务、平台、ABI、包依赖、运行结果及 owner；1180 和 1218～1220 边界核对完毕。
- AC-02（work）原包 I/O 行真实 OS/PE 与独立 oracle 全部可验。
- AC-03（work）机器输出帧与 SQLite 包义务正反验收通过，原安全和资源边界成立。
- AC-04（review）逐行核层次、六路径适用性及固定组结果，Linux 分项严格按真实收据。
- AC-05（merge）按正式候选向 1068 T-03 交收据，合入并归档。

## 8. 执行步骤

开工时在可用的任务面板登记任务。专树 `D:/autostack/.wt/lang-1224/auto-lang`，分支 `plan-1224-dev`。

- [x] T-01 审计原库、ABI、SQLite 义务
  - owner_stage `work`。逐行对 1064/975/1180/1063，冻结适用性和真实首错，AC-01。
- [x] T-02 补齐 AC 包标准库真实平台腿
  - owner_stage `work`。复用 `platform_io.rs` 和现有包接缝，V-01。
- [x] T-03 验 AC 原生机器输出帧
  - owner_stage `work`。核 `foreign_lower.rs`/`lower.rs` 现状，补必要接线和 V-02。
- [x] T-04 验 SQLite 包与文件事务
  - owner_stage `work`。锁定 967 同版 provider，跑 V-03。
- [x] T-05 复跑矩阵和 ABI 防回归
  - owner_stage `work`。V-04，兼顾发布环境的外部依赖状态。
- [x] T-06 独立复审业务、权限与来源
  - owner_stage `review`。AC-04。
- [x] T-07 合入、沉淀规范并归档
  - owner_stage `merge`。AC-05。

## 9. 复审记录

2026-12-04 `stage: new | plan_id: PLAN-1224 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。本计划验证尚未执行。
2026-12-04 `stage: review+merge | plan_id: PLAN-1224 | commit: 82cbed399e | verdict: PASS`：
- **V-01（AC 包标准库 D-01..D-09 真 PE）**：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance ac_stdlib_1224 -- --test-threads=1` -> **5 passed; 0 failed**（402.40s，含 `host.unauthorized` 能力拒绝与 PE 导入审计）。
- **V-02（原生 `OutBytes` 输出帧）**：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance out_frame_1064 -- --test-threads=1` -> **4 passed; 0 failed**（14.03s，Rust `f0_outread` + C `f0_cout` 真 PE + 9 项守卫/跨代/越界负控）。
- **V-03（SQLite 包与跨进程文件事务）**：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance db975 -- --test-threads=1` -> **4 passed; 0 failed**（37.93s，AV + 真实 AC 原生 PE `:memory:` / 文件持久化 / `ROLLBACK` / 失败事务退出 70 回滚 / 坏路径负控；Windows 宿主按 2026-11-14 裁定排除 Linux 腿，归 `PLAN-1063`）。
- **V-04（回归与固定组矩阵）**：`ace-stdlib` + `ace-foreign-contract` + `ace-m2-build` **3/3 PASS**；`ace-abi` 目标集合 **18 passed; 0 failed**（43.473s）；`ace-av` 目标集合（`ac_stdlib_1224`/`sys_d01_d06_1064`/`kv_zip_1064`/`bstr_1064_v_d09`/`ac_net_1180`/`storage_io_1220`）全 PASS；`ace-native`（`--lib --test conformance --test sched_m2_1067`）**324 passed; 18 skipped; 0 failed**（186.827s，`acmod_package_lane.rs` 因 worktree 相对路径排除）。
- 规范已沉淀至 `m2-stdlib-io.md`、`m2-host.md`、`m2-stdlib-data.md`；暂存区 `D:/autostack/plan-artifacts/plan-1224/` 与 `.wt/lang-1224` 已于 merge 收尾全删。

## 10. 待澄清事项

原包腿在新候选上是否共用同一缺口、SQLite 文件腿是否需要目标配置变动，由 T-01 按实际复验确认，单一生产 owner。Linux 支持变更依已有平台合同决策。
