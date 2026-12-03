---
plan_id: PLAN-1196
status: archived
completion_kind: delivered
feature_name: M2 流式压缩与归档写入
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-1064, PLAN-1147, PLAN-1180, PLAN-1186]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-data.md]
new_spec_components: [docs/specs/stdlib/design/ace-compression-and-archive-write.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1196] M2 流式压缩与归档写入

## 0. 变更摘要

交付 ACE 标准库“流式压缩与归档写入”首片：纯 Auto RFC 1952/1951 流式 gzip 压缩与有界解压（`std.gzip`）、原子文件 gzip 包装（`std.gzipfile`）以及 `std.zip` 的 ZIP Stored（Method 0）写入能力，全部复用 `PLAN-1186` 交付的 `std.digest` 公共 IEEE CRC-32 与纯 `i32` 字节模型。

## 1. 目标

- **gzip 流与一次性接口**（`std.gzip` / `stdlib/ace/asm/gzip.at`）：支持流式增量写入（`gzip_writer_new` / `gzip_writer_write` / `gzip_writer_write_range` / `gzip_writer_finish`）、一次性压缩（`gzip_compress_bytes`）与有界解压（`gzip_decompress_bytes`，支持 RFC 1952 头/可选字段校验、RFC 1951 BTYPE 00/01/10 解码、硬性 `max_bytes` 上限、`crc32_verify` 校验与 ISIZE 校验）。
- **原子文件 gzip 包装**（`std.gzipfile` / `stdlib/ace/sys/gzipfile.at`）：`gzip_compress_file`、`gzip_decompress_file` 采用 `.acegz.tmp` + `replace_atomic`，失败或超限绝不破坏既有 `dest_path` 且清理临时文件。
- **ZIP Stored 写入**（`std.zip` / `stdlib/ace/sys/zip.at`）：在不破坏现有 `list_json` / `read_text` / `extract_entry` 全部语义的前提下，新增 `zip_writer_new` / `zip_writer_add_stored_bytes` / `zip_writer_add_stored_text` / `zip_writer_finish_bytes` / `zip_writer_write_file`，校验路径穿越/绝对路径/重名/超限，使用 `std.digest` 计算 IEEE CRC-32 并以 `.acezip.tmp` 原子落盘。
- **四端验证与独立预言机**：在 Windows 上完成 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 同源实跑，并与 Python `gzip` / `zipfile.ZipFile` 双向互读；Linux 实跑按 `PLAN-1063` 记为 `NOT_RUN`。

## 2. 架构方案

纯 Auto 字节模型（`List<int>` 元素 `0..=255`，纯 `i32` 算术，零 `i64` 位运算依赖）→ `std.digest` 公共 IEEE CRC-32（`crc32_new` / `crc32_update_range` / `crc32_finalize_hi` / `crc32_peek_lo` / `crc32_verify`）→ `std.gzip`（纯 Auto 装配集）与 `std.zip` / `std.gzipfile`（系统库装配集，复用 `std.file` 原子替换）。`std.gzip` 无任何 OS 或外部 C/Rust 依赖；`std.zip` 与 `std.gzipfile` 仅通过已受检的 `std.file` 端口写盘。

## 3. 技术栈

- 源码：`stdlib/ace/asm/gzip.at`（新增）、`stdlib/ace/sys/gzipfile.at`（新增）、`stdlib/ace/sys/zip.at`（扩展写入接口）、`experimental/ace/crates/core/src/source/packages/stdlib.rs`（注册冻结身份）。
- 测试：`experimental/ace/crates/av/tests/cases/archive_write_1196.rs`（新增）与 `experimental/ace/crates/av/tests/conformance.rs`；回归 `kv_zip_1064`、`digest_1186`、`ace-stdlib`。
- 工作树：`D:/autostack/.wt/lang-1196/auto-lang`（分支 `plan-1196-dev`）；暂存区：`D:/autostack/plan-artifacts/plan-1196/`。

## 4. 需求分析与背景调查

- 取材基线：`master@ce5fff90d583f5aafe51eaad7979d89effa27c19`。
- 上游依据：[路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[Design56 §4.5](../design/56-ace-m2-ffi-and-native-stdlib.md#45-字节流交付后的标准库扩充2026-12-02)、[PLAN-1186 归档](archive/1186-m2-streaming-digests-and-checksums.md)。
- 授权记录：2026-12-03 用户通过 `/goal` 并确认避开并发 `1194/1195`、同步 §43 并逐个立项交付未立项标准库扩充方向；本计划获得端到端 `/auto-plan-goal` 交付授权（work、review、有界修复、merge、规范沉淀、归档与 worktree 清理）。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | `std.gzip` 压缩使用 RFC 1952 标准 10 字节头（`1f 8b 08 00 00 00 00 00 00 ff`）与 RFC 1951 Stored 块（`BTYPE=00`，每块最大 65535 字节），尾随 4 字节 LE IEEE CRC-32 与 4 字节 LE ISIZE（`len % 2^32`）。分块流式写入结果与一次性压缩逐字节等价或完全可被标准 gzip 解压。 |
| D-02 | `gzip_writer_write_range` 先校验范围与每个字节 `0..=255` 再推进状态；`gzip_writer_finish` 后再次写入或再次 `finish` 均具名返回负错误码且不污染输出。 |
| D-03 | `gzip_decompress_bytes` 校验魔数、CM=8、保留标志位 `FLG & 0xE0 == 0`，安全跳过 FEXTRA/FNAME/FCOMMENT/FHCRC，解码 DEFLATE BTYPE 00/01/10；硬性 `max_bytes` 上限（`max_bytes` 成功，`max_bytes + 1` 返回 `-2`）；尾端核对 CRC-32 与 ISIZE，失败返回负码并清空/不交付成功状态。 |
| D-04 | `std.zip` 写入仅新增 Stored（Method 0）writer，保留 `list_json`/`read_text`/`extract_entry` 全部既有行为；拒绝空名、`/` 或 `\` 开头、`..` 段、NUL 字节、重名、非法字节、超条数或超容量；使用 UTF-8 标志位 `0x0800` 与 `std.digest` IEEE CRC-32；文件写盘采用 `.acezip.tmp` + `replace_atomic`。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-compression-and-archive-write.md` | 冻结 `std.gzip`、`std.gzipfile` 与 `std.zip` 写入合同、错误码、资源上限与原子写盘规则。 | AC-01..04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 登记流式 gzip 与 ZIP Stored 写入模块及与既有归档读取的对应关系。 | AC-02..04 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | `std.gzip`：空、ASCII、全 256 字节含 NUL、>65535B 多块分片、增量 writer vs 一次性；Python `gzip.compress`（level 0/6/9 含 FNAME/FCOMMENT）与 `gzip.decompress` 双向互读；负例：坏魔数、坏 CRC、坏 ISIZE、截断、`max_bytes` vs `max_bytes+1`、finish 后再写、越界字节。 | 解压与 Python 预言机逐字节一致；负例均返回负码且无部分成功。 | T-02 |
| V-02 | `std.zip` Stored：0 条目空归档、多条目二进制+UTF-8 文本+UTF-8 文件名；经既有 `std.zip`（`list_json`/`read_text`/`extract_entry`）与 Python `zipfile.ZipFile`（`testzip()==None`）双向互读；负例：`../escape`、`/abs`、重名、坏字节、原子写盘失败保旧文件。 | `testzip()` 为 `None`，条目列表与内容逐字节一致；负例均拒绝。 | T-03 |
| V-03 | `std.gzipfile`：真实临时文件压缩/解压往返、失败或超限保旧目标文件且不残留 `.acegz.tmp`。 | 字节一致；既有目标文件完好无损。 | T-02 |
| V-04 | 普通工程同源 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 实跑；回归 `kv_zip_1064`、`digest_1186`、`ace-stdlib`。 | 四端全部通过，零回归；Linux 按 1063 记 `NOT_RUN`。 | T-04、T-05 |

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**：`std.gzip` 与 `std.gzipfile` 通过 V-01、V-03 全部正反例与 Python `gzip` 互读（`v01_gzip` 6.819s、`v03_gzipfile` 2.861s）。
- [x] **AC-02 · owner_stage=work**：`std.zip` Stored 写入通过 V-02，既有 `kv_zip_1064` 零回归（`v02_zip` 3.239s、`kv_zip_1064` 8/8 PASS 31.71s）。
- [x] **AC-03 · owner_stage=work**：`stdlib.rs` 注册完整，V-04 同源实跑通过（`v04_av` 2.938s、`v04_ac_pe` 5.830s、`v04_a2py` 8.208s、`v04_a2r` 9.677s；Linux 归 `PLAN-1063` `NOT_RUN`）。
- [x] **AC-04 · owner_stage=review**：独立复审冻结提交（`9f0ded73873bdfdf8a6996ea4b04e03b9fa1ef50`）、零告警、无 workaround、Spec SHA256 与 `wt-guard` 核验通过。
- [x] **AC-05 · owner_stage=merge**：冻结固定组通过（`archive_write_1196` 7/7、`kv_zip_1064` 8/8、`digest_1186` 11/11、`ace-stdlib` PASS），`--ff-only` 落主，规范沉淀、路线 §43 更新、归档与 worktree/artifacts 清理完成。

## 8. 执行步骤

开工时在原生 TODO 工具登记任务 ID。

- [x] T-01 冻结纯 Auto gzip 与 ZIP Stored 接口与预算
  - `owner_stage=work`。核定 `zip.at` 与 `digest.at` 导出签名，冻结纯 `i32` 字节模型与错误码合同。
- [x] T-02 实现 `std.gzip` 与 `std.gzipfile`
  - `owner_stage=work`，依赖 T-01。新增 `stdlib/ace/asm/gzip.at` 与 `stdlib/ace/sys/gzipfile.at`。
- [x] T-03 扩展 `std.zip` Stored 写入
  - `owner_stage=work`，依赖 T-01。在 `stdlib/ace/sys/zip.at` 新增 Stored 写入与原子写盘，保留既有读取接口。
- [x] T-04 注册冻结标准库模块
  - `owner_stage=work`，依赖 T-02、T-03。更新 `experimental/ace/crates/core/src/source/packages/stdlib.rs`。
- [x] T-05 四端测试、Python 互读与规范增量
  - `owner_stage=work`，依赖 T-04。新增 `archive_write_1196.rs` 与两份 Spec 增量（`ace-compression-and-archive-write.md` SHA256 `596385F3D1E0CDB382FBF2F463D3F24058A9D5AF393E2DF7326CC93B61C3998D`、`m2-stdlib-data.md` SHA256 `7E9402423F2E4CF6C9561E923B057C220C31DC126217CF0C300FDFAEC8510BA3`），跑通 V-01..V-04。
- [x] T-06 独立复审
  - `owner_stage=review`，依赖 T-05。核对 AC-01..AC-04、零告警与 `wt-guard` clean。
- [x] T-07 合入、归档与清理
  - `owner_stage=merge`，依赖 T-06。rebase 至最新 `master` 后重验 `archive_write_1196` 7/7 与 `kv_zip_1064` 8/8 通过，`--ff-only` 落主 `master@9f0ded73873bdfdf8a6996ea4b04e03b9fa1ef50` 并归档清理。

## 9. 复审记录

2026-12-03 stage: goal | plan_id: PLAN-1196 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1196/auto-lang | commit: ce5fff90d583f5aafe51eaad7979d89effa27c19 | next: work/T-01 — `/goal` 授权端到端交付，避开并发 1194/1195。
2026-12-03 stage: work | plan_id: PLAN-1196 | plan_revision: r1 | outcome: pass | commit: 9f0ded73873bdfdf8a6996ea4b04e03b9fa1ef50 | evidence: archive_write_1196 7/7 PASS, kv_zip_1064 8/8 PASS, digest_1186 11/11 PASS, ace-stdlib PASS | next: review
2026-12-03 stage: review | plan_id: PLAN-1196 | plan_revision: r1 | outcome: pass | commit: 9f0ded73873bdfdf8a6996ea4b04e03b9fa1ef50 | evidence: AC-01..04 verified, wt-guard clean, Spec SHA256 verified | next: merge
2026-12-03 stage: merge | plan_id: PLAN-1196 | plan_revision: r1 | outcome: pass | commit: 9f0ded73873bdfdf8a6996ea4b04e03b9fa1ef50 | evidence: ff-only landed on master, specs deposited, archived & cleaned | next: done

## 10. 待澄清事项

无。
