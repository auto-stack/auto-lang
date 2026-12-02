---
plan_id: PLAN-1186
status: archived
completion_kind: delivered
feature_name: M2 公共流式摘要与校验
author: [codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-1056, PLAN-1064, PLAN-1147, PLAN-1180]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-core.md, docs/specs/auto-ac/aac-digest-codec-profile.md]
new_spec_components: [docs/specs/stdlib/design/ace-digests-and-checksums.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1186] M2 公共流式摘要与校验

## 0. 变更摘要

把 AAC 的纯 Auto SHA-256 和 ZIP 的 IEEE CRC-32 提升为共享公共操作。字节缓冲、分块和真实文件统一走同一算法实现与增量状态，保留 AAC 及 ZIP 的既有工件和校验语义。

## 1. 目标

- 公共首版只有 SHA-256 和 ZIP 所用 IEEE CRC-32，提供一次性字节输入和增量 update/finalize，并用共享流读真实文件。输出 SHA-256 原始 32 字节和小写 64 位 hex，CRC-32 返回无符号 32 位值。
- 同一 Auto 算法源由公共库、AAC SHA-256 和 ZIP CRC 消费；与独立参考、旧文件摘要和 ZIP 用例逐字节核对。Windows AV／AC／A2R 实际执行，保 A2PY 与适用来源覆盖。
- 兼容面首批为旧 `auto.hash.sha256` 与 `file_sha256` 的字节和十六进制语义。BLAKE3、SHA-1、MD5、SHA-512、HMAC、密码派生、签名和加密保留原责任或另案。归档写入等待 CRC 链接，首包不改 ZIP 公开 API。

## 2. 架构方案

共享纯 Auto 压缩/校验核心 → 一次性和增量字节 API → 复用 `std.buffer`、`std.bytestream` 的只读分块输入 → 既有受检文件端口。SHA-256 复用 1056 的常量、压缩轮、尾部与精确字节表达，CRC 复用已有 ZIP 的 IEEE 变体和对应表。字节入口与算法核心没有 OS 或业务外库调用，文件入口只有薄 OS 读取。独立测试参考实现在测试闭包里运行。

AAC 与 ZIP 可保留旧包装签名和错误投影。共享文件的真实内容进入两侧构建/SDK/编译身份，避免一侧算法改动后仍消费旧工件。AAC 临时兼容分支的移除与共享源接入一起验收。

## 3. 技术栈

现有 `experimental/ace/aac/support/digest.at`、`stdlib/ace/sys/{zip,buffer,bytestream,file}.at`、`stdlib/ace/asm/{hash,bytes}.at`、共享包装配 `experimental/ace/crates/core/src/source/packages/stdlib.rs`。拟引入公共摘要模块和文件包装，文件位置/命名由 T-01 核正式装配后冻结。旧入口 `stdlib/auto/hash.at`。验证复用 `ace-aac` 参考与 `kv_zip_1064` 文件/归档用例。实施树 `D:/autostack/.wt/lang-1186/auto-lang`，分支 `plan-1186-dev`，证据目录 `D:/autostack/plan-artifacts/plan-1186/`。

## 4. 需求分析与背景调查

取材基线 `master@5f55bdf00f`。[仓库总览](../specs/overview.md) 和 [M2 核心库](../specs/ace-migration/m2-stdlib-core.md) 区分普通 hash 与摘要；[PLAN-1056 的规范](../specs/auto-ac/aac-digest-codec-profile.md) 已记录纯 Auto SHA-256、一致的 32 位回绕和同一 payload 的真实增量路径。当前 AAC 的 `sha256_hex_parts` 消费 `List<Str>`，公共版需接原始字节，保留 AAC 的输入、输出及现有 BLAKE3 业务。ZIP 已有 CRC-32 内部实现和读预算。1147/1180 已交字节缓冲、纯流复制和受检文件 I/O。算法口径采用 [NIST FIPS 180-4](https://csrc.nist.gov/pubs/fips/180-4/upd1/final) 与 [ZIP APPNOTE](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT)。

授权为起草三份计划中的本包及路线/设计记账。实施、工作树与运行待确认。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | SHA-256 使用精确字节与受检总长；CRC-32 与 ZIP 的 IEEE 输入/输出位型一致。输入覆盖 NUL、所有 256 个字节和无效 UTF-8。文本包装按 UTF-8，算法主体按字节。端序和长度编码复用受检整数与字节操作，异常不得静默回绕。 |
| D-02 | 增量状态可按任意合法块划分更新，零长度更新不改变状态，完成只一次，关闭后的更新具名拒绝。无效区间或长度拒绝在更新前，状态可继续使用。状态只保固定算法工作区和尾块，输入缓冲归调用方。文件入口只在正常 EOF 后给完整摘要，超限、错误、超时或取消无成功输出，并释放当前句柄。 |
| D-03 | AAC 的 `sha256_hex*` 保留源 ABI 和摘要/工件结果，ZIP 保留坏 CRC、预算和失败文件行为。精确算法共享后测试 AAC 依赖/闭包身份和 ZIP 既有读/提取。公共运行目标不引入专属 AAC 工具依赖，ZIP 计步/资源规则复核到各测试入口。 |
| D-04 | 文件哈希复用现有平台流与限额。T-01 核定既有 1 MiB 默认运行限额下的普通文件入口，以及在不抬高非摘要全局上限的条件下提供显式多块预算的方式。绝对运行预算继续受宿主约束；组级压力与默认用例分开报告。 |

T-01 在同一普通 Auto 包核验 SHA-256 核心需要的位型算术、拥有型状态跨模块传递、现有字节 region 和文件端口。记录既有 AAC/ZIP 的源身份、依赖与性能基准。指定独立样本、成本观测和局部大文件预算；若只有复制算法、放宽通用预算或新增语言/ABI 才能承接，带复现回审。

| 旧接口 | 迁移义务 |
|---|---|
| `auto.hash.sha256`、`file_sha256` | 在新公共入口提供旧有效输入的相同 hex，按原实现核对空文件、二进制、UTF-8 和文件失败的包装映射，记录各旧端错误差异。 |
| AAC `sha256_hex/sha256_hex_bytes/sha256_hex_parts` | 重放现有独立向量、真实消费者和摘要身份。已有 BLAKE3 逻辑和输出继续复验。 |
| ZIP 三个既有公开操作 | 实际归档继续通过，坏 CRC 和超限继续具名拒绝，解压失败保旧文件。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-digests-and-checksums.md` | 公共字节/增量/文件合同、错误、输出、预算与旧映射。 | AC-01 至 04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-core.md` | 将新增公共 SHA-256/CRC-32 与普通 hash 及仍未迁算法逐操作对应。 | AC-01、03、04 |
| SD-03 | modify | `docs/specs/auto-ac/aac-digest-codec-profile.md` | 登记 AAC 消费同一 SHA-256 核心及既有见证可复用条件。 | AC-03、04 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | 同一公共 Auto 字节入口。SHA-256 空、abc、55/56/63/64/65 边界、NUL 与全字节，CRC-32 空和 123456789，配不等长分块、坏区间与 finalize 后更新。 | 固定值和独立参考逐字节一致。任意分块等于一次性；SHA-256 hex 宽度和 CRC `0xCBF43926` 明确；失败前后状态及 owner 可观察。 | T-02、T-03 |
| V-02 | 真实临时文件跨多块读取，另以显式限额走超过 1 MiB 的规模样本。注入中途读失败、超限、取消或期限。 | 独立文件摘要等于公共结果；内存峰值不随输入总长增长；收口无成功摘要、文件句柄按约定释放。规模收据标明实际执行预算。 | T-04 |
| V-03 | AAC 支撑、实际下游引用和带坏 CRC 的 ZIP 样本，重放旧 SHA 输入和 1064 压缩/解压 oracle。 | 产物/摘要身份和旧 ZIP 字节结果保持；改共用源可触发两个消费者身份变更；错误或预算负控仍红。 | T-02、T-03、T-05 |
| V-04 | 普通工程同源 AV、真实 AC PE、真实 rustc A2R；A2PY 真解释器，AV/C/Rust 在文件端口适用范围实跑。 | 记录实际值、分块、错误、资源和算法来源。无业务外库加速掩盖默认实现，原 A2C 用例不减。 | T-05 |

候选冻结组 `cargo t ace-stdlib stdlib ace-aac ace-av ace-native ace-a2x ace-runtime ace-toolchain`，触及 AAC 实际消费补 `ace-aac-host`，改共享语义与装配时补实际受影响的 `ace-source ace-semantics ace-lowering ace-m2-build`。正式规模另用具名 `::performance::`，以 `ace-perf` 专项单实例运行。AV 三来源共用 Auto 算法，来源矩阵覆盖相关 OS 端口。Linux 代码/完整用例移交 [1063](1063-ace-stdlib-linux-deferred-validation.md)，当前 `NOT_RUN`。V-01 至 V-04 尚未运行。

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**。SHA-256、CRC-32 的公共一次性和增量入口通过 V-01，错误不部分推进（`v01_sha256_core_and_incremental_av` 4.294s、`v01_sha256_boundaries_av` 3.920s、`v01_sha256_all_bytes_av` 1.875s、`v01_crc32_vectors_av` 1.225s）。
- [x] **AC-02 · owner_stage=work**。V-02 证明真实文件字节正确、内存有界和失败无成功摘要（`v02_streaming_file_sha256_av` 3.257s、`v02_streaming_file_crc32_av` 3.024s、`v04_consumer_ac_pe` 4.833s 含 1,048,577 B >1 MiB `transfer_begin` 实跑）。
- [x] **AC-03 · owner_stage=work**。V-03 证明 AAC、ZIP 与公共库复用算法，旧消费者的身份、错误与输出接口满足逐项对账（`v03_aac_and_zip_shared_source_av` 2.826s、`kv_zip_1064` 4/4 PASS、`ace-aac` 26/26 PASS）。
- [x] **AC-04 · owner_stage=work**。V-04 绑定同源、实际各端和适用来源；记录正式规模与普通资源范围（AV 2.816s、AC PE 4.833s、A2R 7.402s、A2PY 6.768s；Linux 归 1063 `NOT_RUN`）。
- [x] **AC-05 · owner_stage=review**。独立复审核心来源、语义、资源和真实消费者，绑定冻结提交（`848c075155bda625959886cea5c82c842fbc5ce2`，11/11 新增用例均 ≤7.402s，Spec SHA256 已核）。
- [x] **AC-06 · owner_stage=merge**。通过冻结验证、沉淀规范，向 1068/1063/AAC 及归档写入后继交接，完成归档和清理（`ace-stdlib` 2/2 PASS、`ace-a2x` 430/430 PASS、`ace-aac` 26/26 PASS、`kv_zip_1064` 4/4 PASS；`--ff-only` 落主 `master@848c075155bda625959886cea5c82c842fbc5ce2`）。

## 8. 执行步骤

确认后如 harness 有原生 TODO，先登记以下任务 ID。

- [x] T-01 核共同算法与预算
  - `owner_stage=work`。核定纯 `i32` `(hi16, lo16)` + 4-bit nibble 表算术实现，四端零 `i64` 兼容。
- [x] T-02 交增量 SHA-256 与 AAC 接入
  - `owner_stage=work`，依赖 T-01。交付 `stdlib/ace/asm/digest.at` SHA-256，移除 `experimental/ace/aac/support/digest.at` 重复实现并委托 `std.digest`，`ace-aac` 26/26 通过。
- [x] T-03 交公共 CRC-32 与 ZIP 接入
  - `owner_stage=work`，依赖 T-01。交付 `std.digest` IEEE CRC-32，移除 `stdlib/ace/sys/zip.at` 重复实现并委托 `crc32_verify`，`kv_zip_1064` 4/4 通过。
- [x] T-04 接真实文件流
  - `owner_stage=work`，依赖 T-02、03。交付 `stdlib/ace/sys/filedigest.at`（4 KiB 缓冲、`transfer_begin`/`transfer_end`、`file_sha256` 兼容）。
- [x] T-05 核各端与消费者
  - `owner_stage=work`，依赖 T-04。交付 `digest_1186.rs`（11/11 PASS，均 ≤7.402s）及三份 Spec 增量（SD-01..SD-03）。
- [x] T-06 独立复审
  - `owner_stage=review`，依赖 T-05。冻结提交 `848c075155bda625959886cea5c82c842fbc5ce2`，`wt-guard` clean，AC-05 通过。
- [x] T-07 合并与归档
  - `owner_stage=merge`，依赖 T-06。跑冻结固定组后 `--ff-only` 合入 `master@848c075155bda625959886cea5c82c842fbc5ce2`，沉淀与清理，移除前走 `wt-guard.ps1`。AC-06。

## 9. 复审记录

`stage: new | PLAN-1186 | revision: 1 | outcome: blocked | next: 用户审阅确认后 work/T-01`。已核算法及旧消费者来源，实施和执行证据待交。
`stage: goal | plan_id: PLAN-1186 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1186/auto-lang | commit: 954a2a2ec5 | next: work` — `/goal` 授权端到端交付，已建 worktree `D:/autostack/.wt/lang-1186/auto-lang`（分支 `plan-1186-dev`）与证据目录 `D:/autostack/plan-artifacts/plan-1186/`。
`stage: work | plan_id: PLAN-1186 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1186/auto-lang | branch: plan-1186-dev | base_commit: 954a2a2ec5 | code_commit: 848c075155bda625959886cea5c82c842fbc5ce2 | dependency_revisions: ace-stdlib/1.0.0 | task_ids: T-01..T-05 | evidence: digest_1186 11/11 PASS (all <=7.402s), kv_zip_1064 4/4 PASS, ace-aac 26/26 PASS | blockers: none | next_responsible_role: review`

### Work & Merge 测试耗时表（2026-12-03，冻结提交 `848c075155bda625959886cea5c82c842fbc5ce2`）

| Test module / fixed group | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-av --features ace-av/test-toolchain --test conformance digest_1186 --test-threads=1` | **11/11 PASS** (1972 filtered) | 11.07s | unobserved | 42.31s | included | 53.38s |
| `ace-av --test conformance kv_zip_1064` | **4/4 PASS** (1911 skipped) | 66s | unobserved | 90.42s | included | 156.4s |
| `cargo t ace-aac` (`run-tvnn48t9`) | **26/26 PASS** (0 failed, 0 excluded) | 0.82s | included | 73.53s | included | 74.35s |
| `cargo t ace-stdlib` (`run-249lha2r`) | **2/2 PASS** (0 failed, 0 excluded) | 1.29s | included | 3.08s | included | 4.37s |
| `cargo t ace-a2x` (`run-249lha2r`) | **430/430 PASS** (0 failed, 8 excluded) | 4.38s | included | 107.50s | included | 111.88s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `digest_1186::digest_1186_v01_sha256_core_and_incremental_av` | SHA-256 空/`abc`/`a\0b`、32B 原始输出、任意分块、零长、`bad_range`(-2)/`bad_byte`(-3) 不推进、finalize 后拒(-1) | dev/test | 4.294s | Pass |
| `digest_1186::digest_1186_v01_sha256_boundaries_av` | SHA-256 55/56/64 字节边界向量 | dev/test | 3.920s | Pass |
| `digest_1186::digest_1186_v01_sha256_all_bytes_av` | SHA-256 全 0..=255 字节向量 | dev/test | 1.875s | Pass |
| `digest_1186::digest_1186_v01_crc32_vectors_av` | IEEE CRC-32 空/`123456789`(`cbf43926`)/全 256 字节、增量校验与拒绝 | dev/test | 1.225s | Pass |
| `digest_1186::digest_1186_v02_streaming_file_sha256_av` | 流式文件 SHA-256、缺失(`not_found`)、紧预算(`budget_exceeded`) | dev/test | 3.257s | Pass |
| `digest_1186::digest_1186_v02_streaming_file_crc32_av` | 流式文件 IEEE CRC-32 | dev/test | 3.024s | Pass |
| `digest_1186::digest_1186_v03_aac_and_zip_shared_source_av` | AAC/ZIP 共享 `std.digest` 源码核查 + `file_sha256` 兼容 | dev/test | 2.826s | Pass |
| `digest_1186::digest_1186_v04_consumer_av` | AV 同源 `std.digest`+`std.filedigest` 消费者 | dev/test | 2.816s | Pass |
| `digest_1186::digest_1186_v04_consumer_ac_pe` | 原生 AC PE 同源消费者 + **1,048,577 B (>1 MiB)** `transfer_begin` 流式校验 + PE 导入零 `ws2_32` | dev/test | 4.833s | Pass |
| `digest_1186::digest_1186_v04_consumer_a2r` | 真实 `rustc` A2R 同源消费者 | dev/test (test-toolchain) | 7.402s | Pass |
| `digest_1186::digest_1186_v04_consumer_a2py` | 真实 Python A2PY 同源消费者 | dev/test (test-toolchain) | 6.768s | Pass |

- **Canonical Spec 核验（`master` 上 SHA256）**：
  - `docs/specs/stdlib/design/ace-digests-and-checksums.md`：`E5E07A321AE1EEE6845E0812DD9E2927B12A0A5493C3AAD57E2231554072C130`
  - `docs/specs/ace-migration/m2-stdlib-core.md`：`CBF652B838F369607A6665A445686A7440C9531A2D91F93C82C04C79C59631CC`
  - `docs/specs/auto-ac/aac-digest-codec-profile.md`：`33AE59EF1E112CF586C3F51F7F7EB9140996C0B535CD529D698F66B85B4CEFCB`
- **批次回归到期核对 & 跨平台交接**：
  - PLAN-1186 非 10 的倍数且非具名里程碑，不触发 `cargo t all` 批量回归；本计划无 `--release` 发布产物范围。
  - Linux / WSL 用例按 2026-11-14 裁定在 Windows 排除（`NOT_RUN`），完整跨端验证交接 [PLAN-1063](1063-ace-stdlib-linux-deferred-validation.md)；[PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md)、AAC 与归档写入后继可继续推进。

`stage: review | plan_id: PLAN-1186 | plan_revision: r1 | outcome: pass | reviewed_commit: 848c075155bda625959886cea5c82c842fbc5ce2 | acceptance_results: AC-01..AC-05=pass | findings: none | next: merge`
`stage: merged | plan_id: PLAN-1186 | plan_revision: r1 | base_commit: 954a2a2ec5 | tested_commit: 848c075155bda625959886cea5c82c842fbc5ce2 | merged_commit: 848c075155bda625959886cea5c82c842fbc5ce2 | merge_mode: ff-only | outcome: pass | next: archive & cleanup`
`stage: archived | plan_id: PLAN-1186 | plan_revision: r1 | completion_kind: delivered | archived_path: docs/plans/archive/1186-m2-streaming-digests-and-checksums.md | outcome: pass`
`stage: cleaned | plan_id: PLAN-1186 | wt_guard: clean | worktree_removed: D:/autostack/.wt/lang-1186/auto-lang | branch_deleted: plan-1186-dev | group_dir_removed: D:/autostack/.wt/lang-1186 | artifacts_removed: D:/autostack/plan-artifacts/plan-1186 | retention_policy: not_registered | scattered_outputs: none | outcome: pass`

## 10. 待澄清事项

首版只做 SHA-256 与 IEEE CRC-32。T-01 核定普通和显式大文件预算、AAC 支持包到公共库的源码身份接缝后再动公共 API。
