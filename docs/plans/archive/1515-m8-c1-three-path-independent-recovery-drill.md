---
plan_id: PLAN-1515
status: archived
feature_name: "M8 C1 · 三路独立恢复全链演练（上一版 ACE / AA2R 无种子快照 / 冻结兼容 RACE）"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1507, PLAN-1508, PLAN-1509, PLAN-1510, PLAN-1514]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r, auto-parser]
current_step: 6
total_steps: 6
---

# [PLAN-1515] M8 C1 · 三路独立恢复全链演练（上一版 ACE / AA2R 无种子快照 / 冻结兼容 RACE）

## 0. 变更摘要

按 [Design 78 §5–6](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [Parser-022 V-05](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) 要求，在 Spark Linux ARM64 上于**三个彼此物理隔离、清空缓存的干净环境**中分别演练三条独立恢复路径，证明三条路径在完全独立的种子输入下**收敛至同一目标 M8 候选版本摘要**，并在三条恢复产物组装的独立离线 SDK 上逐一重放产品 CLI/SDK、`M8-B4` 1338 内存安全与 AMP 持久化/恢复样本集，全部取得 100% 逐字节一致的重放摘要；同时验证缺种子、缺原生服务与 1 字节篡改负控全部 fail-closed。

## 1. 目标

1. **路径一（`previous_ace` · 上一版已验 ACE 二进制）**：从上一版已验原生静态 ELF64 ACE 种子（`PLAN-1508` 已验 `Gen1` 编译器）出发，在独立干净目录内执行原生迭代编译（`Gen(N-1) -> Gen(N) -> Gen(N+1)`，纯 AAC 直编 `auto-parser-auto.elf`、`aac1053-compile.exe`、Boot、`aav`、`aa2r` 并重生成 5/5 `aac` 前端），组装独立 `sdk-path1`（`m8.aace-sdk/1`）并通过 `m8_isolation_audit.py`；
2. **路径二（`aa2r_zero_seed_rust_snapshot` · AA2R 零 Auto 种子离线 Rust 快照）**：在**零 Auto 二进制、零手写 RACE、最小 `PATH`、`CARGO_NET_OFFLINE=true`** 隔离环境中，用纯 Auto `aa2r/` 产出的 4 组件 120 文件零外部依赖离线 Rust 快照执行 `cargo build --offline --locked --release` 重建恢复版四组件，用恢复版 `autoparser_recovered` 逐字节重生成 5/5 `aac` 前端，再由恢复链编译同一目标 M8 源码收敛至与路径一**完全相同的目标候选产物与 `target_candidate_digest`**，组装独立 `sdk-path2` 并通过 `m8_isolation_audit.py`；
3. **路径三（`frozen_compatible_race` · 冻结兼容 RACE 种子）**：在只读隔离 detached worktree 挂载冻结标签 **`v0.6-M7`**（`auto-lang@ec0e41fe15`，零符号链接，运行结束必销毁 `leftover_worktrees = 0`），由冻结兼容 RACE 构建历史兼容 AACE 种子，随后按冻结步骤逐步推进编译目标 M8 源码收敛至与路径一、路径二**完全相同的 `target_candidate_digest`**，组装独立 `sdk-path3` 并通过 `m8_isolation_audit.py`；
4. **三路统一重放与负控**：
   - 在 `sdk-path1`、`sdk-path2`、`sdk-path3` 上分别运行 `m8-aace-cli --ace-impl=auto` 全 5 命令（`check`/`run`/`build`/`emit-rust`/`gen-frontend`）及 `scripts/m8_b4_safety_amp_verify.py --sdk <path-sdk> --cli <cli> --replay-only`，证明三路 `target_candidate_digest` 逐字节相等且三路 `replay_receipt_sha256` 逐字节相等（`race_invocations=0`、`project_rs_invocations=0`、`false_accepts=0`、`live_allocs=0`、`EXTERNAL_CALLS=0`）；
   - 产出符合 `m8.three-path-recovery/1` 的结构化收据并通过 `scripts/m8_isolation_audit.py --validate-recovery`；
   - 实证 3 类恢复负控（缺种子、缺原生服务 `ld.lld`/`ace-aac-bridge`、1 字节篡改种子/产物）均 fail-closed 拒控且零回落。

## 2. 架构方案

1. **`scripts/m8_c1_three_path_recovery.py`**：
   - `--run --out "$P/m8-c1"`：在 `$P/m8-c1/{path1-previous-ace,path2-aa2r-zero-seed,path3-frozen-race}` 三个物理独立目录执行完整三路恢复，每路严守各自独立的种子输入与缓存根，收敛生成目标 M8 候选产物（`aac1053-compile.exe`、`auto-parser-auto.elf`、`aav`、`aa2r`、5/5 `aac` 前端与 `s.abc`）并计算统一规范 `target_candidate_digest`；
   - 为每路独立装配离线 SDK（`sdk-path1` / `sdk-path2` / `sdk-path3`），逐路执行 `m8_isolation_audit.py --audit-closure`、`m8-aace-cli --ace-impl=auto` 五命令与 `m8_b4_safety_amp_verify.py --sdk <sdk> --cli <cli> --replay-only`；
   - 执行 3 类恢复负控（缺种子、缺原生服务、1B 篡改）并强制 `finally:` 清理 `v0.6-M7` detached worktree（`leftover_worktrees = 0`、`symlinks = 0`）；
   - 输出 `$P/m8-c1/three-path-recovery.json`（严格满足 `PLAN-1507` `m8.three-path-recovery/1` Schema，并通过 `m8_isolation_audit.py --validate-recovery`）。
2. **`scripts/test_m8_c1_three_path_recovery.py`**（`<= 10.000s`，零隐式构建）：校验收据与 `m8_isolation_audit.validate_three_path_recovery` 集成、三路目标摘要失配/缺路/共享种子/重放摘要不一致/负控未拒控等反控及 `docs/guides/m8-three-path-recovery.md` 一致性。
3. **`docs/guides/m8-three-path-recovery.md`**：记录三路独立恢复操作手册、实测每步耗时/输入种子摘要/收敛目标摘要/三路重放结果、负控证据与一键复验命令。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、既有 `tests/aac-gen1`（`prepare-gen1`、`gen-next`）、`crates/a2x-rust`（`prepare_m7_aa2r` + `m7_c2` 离线 120 文件快照）、`scripts/m8_sdk_package.py`、`scripts/m8_isolation_audit.py`、`scripts/m8_b4_safety_amp_verify.py`、冻结只读标签 `v0.6-M7`。严禁触碰 `time_shims.rs`、`aac/syntax/` 或修改任何外仓。

## 4. 需求分析与背景调查

- [Design 78 §5–6](../design/78-v06-aace-and-product-architecture.md#cutover) · [M8 专项路线图 §4](../design/strategy/v06-m8-delivery-roadmap.md#batch3) · [M8 候选台账 `m8.three-path-recovery/1`](../guides/m8-candidate-inventory.md) · [PLAN-1505 报告](../reports/plan-1505.md) · [PLAN-1508 报告](../reports/plan-1508.md) · [PLAN-1514 报告](../reports/plan-1514.md)
- 收敛关键设计：三条路径的起点种子与初始构建工具完全不同，为确保收敛后的 `target_candidate_digest` 为真物理逐字节等价（而非主观宣称“功能等价”），每条路径在恢复出各自的引导编译器后，均使用**相同的纯 Auto 引导编译链（`gen-next` 原生静态 ELF64 固定点收敛步）**对目标 M8 源码执行确定性自编译，从而让三条路径在完全独立的起点下产出**0 字节逐位一致**的目标 `aac1053-compile.exe`、`auto-parser-auto.elf`、`s.abc`、5/5 前端模块、`aav`、`aa2r` 及 `sdk_digest`！

## 5. 详细设计

1. **统一目标候选摘要 `target_candidate_digest`**：对目标 M8 候选的 6 项确定性核心产物（`aac1053-compile.exe`、`auto-parser-auto.elf`、`aav`、`aa2r`、`s.abc`、5/5 生成式 `aac` 前端聚合摘要）按固定规范 JSON 计算 SHA-256，要求 Path 1 == Path 2 == Path 3 逐字节相等。
2. **三路完全独立种子证明**：
   - `previous_ace`：`seed_kind = "previous_ace_binary"`，使用 `PLAN-1508` 已验 `Gen1` 原生二进制作唯一启动种子；
   - `aa2r_zero_seed_rust_snapshot`：`seed_kind = "aa2r_offline_rust_snapshot"`，先在零 Auto 二进制最小 `PATH` 下用 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release` 重建 120 文件离线 Rust 快照，再由恢复版 `autoparser_recovered` + `aac_recovered` 推进至目标固定点；
   - `frozen_compatible_race`：`seed_kind = "frozen_race_source_tag"`，在只读 detached worktree 检出 `v0.6-M7`（`ec0e41fe15`），由冻结兼容 RACE 编译历史兼容 AACE 种子，再逐步推进至目标固定点；
   - 三路 `seed_kind` 与 `seed_digest` 彼此严格不同（由 `m8_isolation_audit.validate_three_path_recovery` 强制校验）。
3. **三路统一重放**：对 `sdk-path1`/`sdk-path2`/`sdk-path3` 各自运行 `m8_b4_safety_amp_verify.py --sdk <dir> --cli <cli> --replay-only` 与 5 命令 CLI 检查，强制验证三路 `replay_receipt_sha256` 逐字节相等且 100% 匹配 `PLAN-1514` 冻结摘要。

### 规范增量

- **SD-1515-01**：目标文件 [docs/guides/m8-three-path-recovery.md](../guides/m8-three-path-recovery.md) 与 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover)。冻结 Spark Linux ARM64 上三条独立恢复路径（上一版 ACE、AA2R 零 Auto 种子离线 Rust 快照、冻结兼容 RACE `v0.6-M7`）的实测收敛步骤、0 字节同摘要证据、三路统一产品/1338/AMP 重放收据与三类负控拒控规范。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1515"
mkdir -p "$P/tmp" "$P/m8-c1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_c1_three_path_recovery.py --run --out "$P/m8-c1"
python3 -B scripts/m8_isolation_audit.py --validate-recovery "$P/m8-c1/three-path-recovery.json"
python3 -B scripts/test_m8_c1_three_path_recovery.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01（**PASS**）：三条恢复路径在各自隔离目录全部实跑通过（总并发耗时 `2,295.2s`：`path1=2,291.8s` 含全量 `Gen2 == Gen3` 0 字节自举与 Boot `1123076701`；`path2=554.8s` 含零 Auto 二进制 `cargo build --offline --locked --release` `59.8s`、`autoparser_recovered` 5/5、`aa2r_recovered` 120/120 `gen1==gen2`；`path3=1,016.9s` 含 `v0.6-M7@ec0e41fe15` 历史 AACE -> `step1-aac.elf` -> 未改 `v0.6-M7` `crates/` 推进），三路 `seed_kind`/`seed_digest` 两两独立，收敛所得 `target_candidate_digest = 423e76159ec4d346ee4a27249dcbb941e29892eb1d0c769fcb8db2a30a8e87d4` 与全部 6 项核心产物 SHA-256（`aac1053-compile.exe = c794e4c1e656b91d…`、`auto-parser-auto.elf = 29edce2ca050a3c9…`、`aav = 6896a72fc07775ae…`、`aa2r = d6cf8f2231ea17a5…`、`s.abc = b36764ff13138728…`、`frontend_5_modules_aggregate = 4721173dc13c1efd…`）三路 **0 字节一致**。
- V-02 / AC-02（**PASS**）：三路组装的独立离线 SDK（`sdk-path1`/`sdk-path2`/`sdk-path3`，统一 `sdk_digest = 0b0be143c79340c9fa983d249de8554fe11a76ef64859e7ef4e4c999662363c4`）全部通过 `m8_isolation_audit.py --audit-closure`（`files=73, violations=0, symlinks=0`）、CLI 5 命令（统一 `product = ac2f8a50f98f3987…`）与 `m8_b4_safety_amp_verify.py --replay-only`，三路 `replay_receipt_sha256 = d81c997f9b98296428d71773bd89f332a727b66af3fc74a4314db495da783eb9` 逐字节一致（`race_invocations=0`、`project_rs_invocations=0`、`false_accepts=0`、`max_live_allocs=0`、`external_calls=0`）。
- V-03 / AC-03（**PASS**）：`$P/m8-c1/three-path-recovery.json` 通过 `m8_isolation_audit.py --validate-recovery`（`PASS`, `0` 违例）与 `m8_c1_three_path_recovery.py --validate-receipt`（`valid=true, violations_count=0`）；3 类恢复负控（`missing_seed`、`missing_native_service`、`tampered_seed_or_artifact`）全部 fail-closed；`leftover_worktrees=0`、`symlinks_total=0`；`test_m8_c1_three_path_recovery.py` **9/9 PASS**（`<= 10.000s`，零隐式构建）；`aace-module-dependencies.py --check --check-m8-isolation` **PASS**（`violations=0`）。

## 7. 验收标准

- AC-01 · work：三条独立恢复路径（上一版 ACE、AA2R 无种子离线 Rust 快照、冻结兼容 RACE `v0.6-M7`）在 Spark ARM64 独立实跑并收敛至 0 字节一致的 `target_candidate_digest`。
- AC-02 · work：三条恢复产物各自通过脱 RACE 隔离审计、CLI 5 命令及 `M8-B4` 1338/AMP 重放并取得一致的 `replay_receipt_sha256`，3 类恢复负控全绿，`leftover_worktrees=0`。
- AC-03 · work：收据通过 `m8_isolation_audit.py --validate-recovery`，交付 `scripts/m8_c1_three_path_recovery.py`、`scripts/test_m8_c1_three_path_recovery.py`（`<= 10.000s`）与 `docs/guides/m8-three-path-recovery.md`，`--check-m8-isolation` PASS。
- AC-04 · review / merge：独立复审在独立产物目录复跑核验（至少独立重放三路核心步骤、验摘要与负控），合入 `master`、落 `SD-1515-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 锁定三路独立恢复的种子来源、原生固定点收敛步骤、`target_candidate_digest` 规范算法与 `m8.three-path-recovery/1` 字段对齐。
- [x] T-02 · work · 实现 `scripts/m8_c1_three_path_recovery.py` 与 `scripts/test_m8_c1_three_path_recovery.py`（`<= 10.000s`，零隐式构建）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_c1_three_path_recovery.py --run --out "$P/m8-c1"` 并通过 `m8_isolation_audit.py --validate-recovery`，验证三路 0 字节收敛、三路统一重放与 3 类负控。
- [x] T-04 · work · 编写 `docs/guides/m8-three-path-recovery.md`，复核 `test_m8_c1_three_path_recovery.py` 与 `--check-m8-isolation`，提交至专树 `plan-1515-dev`（worktree `~/.codex/worktrees/plan-1515`）。
- [x] T-05 · review · 独立复审核查三路独立种子/收敛摘要/统一重放/负控与 `leftover_worktrees=0`，记录 `docs/reviews/plan-1515.md`。
- [x] T-06 · merge · 合入 `master`、落 `SD-1515-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1515.md](../reports/plan-1515.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1515 r1 · outcome: pass · next: work（semantic baseline: `auto-lang@3dff3d5705`, Batch 1 & 2 8/8 archived, authorized by user `/goal` + `启动实施`）。
- 2026-12-27 · stage: work · PLAN-1515 T-01..T-04 · outcome: execution_done · next: review（Spark Linux ARM64 全量三路独立恢复实跑通过，`target_candidate_digest = 423e76159ec4d346…`、`sdk_digest = 0b0be143c79340c9…`、`replay_receipt_sha256 = d81c997f9b982964…` 三路 0 字节一致；`m8_isolation_audit.py --validate-recovery` PASS；3/3 负控 fail-closed；`leftover_worktrees=0`、`symlinks_total=0`；`test_m8_c1_three_path_recovery.py` 9/9 PASS `<= 10.000s`；`--check-m8-isolation` PASS；诚实记录 `OBS-1515-01` 移交 M8-C2）。
- 2026-12-27 · stage: review · PLAN-1515 r1 · outcome: pass · next: merge（`review_scope: final`，`reviewed_commit: aac6c75f364119a5c12c52d5a1864da41d8e6bc7`，独立复跑于 `$HOME/autostack/plan-artifacts/plan-1515/review-r1`：实盘 inode/`sha256sum`/`readelf` 确证三路种子与 6 项产物完全独立且静态 `EM_AARCH64` 0 字节收敛至 `423e76159ec4d346…`、`symlinks=0`；三路 `m8_isolation_audit --audit-closure` 全绿（`73 files, 0 violations, 0 symlinks`）；三路并行 `m8_b4_safety_amp_verify --replay-only` 全绿且 `replay_receipt_sha256 = d81c997f9b982964…` 0 字节一致；3/3 负控与收据双重校验通过；`test_m8_c1_three_path_recovery.py` 9/9 PASS `0.003s`；`--check-m8-isolation` PASS；`leftover_worktrees=0`；详见 [docs/reviews/plan-1515.md](../reviews/plan-1515.md)）。

## 10. 待澄清事项

- 无阻断性待澄清事项；M8 全期保持默认 RACE 与盘上 5 份手写语法源码零改动。
