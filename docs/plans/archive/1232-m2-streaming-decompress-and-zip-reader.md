---
plan_id: PLAN-1232
status: archived               # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-streaming-decompress-and-zip-reader
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-compression-and-archive-write.md
  - docs/specs/stdlib/design/ace-streaming-decompress-and-archive-read.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/gzip-streaming-reader
  - stdlib/asm/archive
touched_goals:
  - ace-m2-stdlib-wave3
  - ace-m2-compression-archive
affects:
  - docs/specs/stdlib/design/ace-compression-and-archive-write.md
  - docs/specs/stdlib/design/ace-streaming-decompress-and-archive-read.md
current_step: 7
total_steps: 7
---

# [PLAN-1232] M2 Gzip / Deflate 流式解压与纯 Auto Zip 归档读取（Wave 3-B）

## 0. 变更摘要

围绕 [Design 72 §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md#4-四波演进路线wave-1--wave-4共-11-项计划) 的压缩闭环目标（G6），在保留 [PLAN-1196](archive/1196-m2-streaming-compression-and-archive-write.md) 既有 `std.gzip` / `std.gzipfile` / `std.zip` 公开签名完全兼容的基础上：(1) 在 `stdlib/ace/asm/gzip.at` 增量补齐裸 RFC 1951 `deflate_decompress_bytes` 与任意分片喂入的增量状态机 `GzipReader`；(2) 新增 L3 纯 Auto 模块 `stdlib/ace/asm/archive.at`（`std.archive`），提供对接 `std.streamio`（PLAN-1220）`BufReader`/`BufWriter` 的流式 Gzip 解压管道 `gzip_stream_copy`，以及零 OS 依赖、基于 `std.memstorage` / 字节切片的 ZIP 归档读取与解压提取器，全量兼容 `AV`、`AC` 独立 PE 与 `A2R` 三端。

## 1. 目标

1. 为 `std.gzip` 增量交付裸 RFC 1951 `deflate_decompress_bytes` 与跨任意字节切分边界的增量 `GzipReader`（`gzip_reader_new` / `feed` / `finish` / `read` / `eof` / `total_out`）。
2. 交付 L3 纯 Auto `stdlib/ace/asm/archive.at`（`std.archive`），实现基于 `std.streamio` `BufReader` + `BufWriter` 的 `gzip_stream_copy`（可与 `LimitReader`/`TeeReader`/`std.digest_io` 组合）以及纯内存/Storage ZIP 归档读取器（Stored Method 0 + Deflated Method 8）。
3. 强制执行 `max_bytes` 炸弹上限、IEEE CRC-32 与 ISIZE 校验、路径穿越/加密/ZIP64/不支持方法拒绝，并通过 `AV`、`AC`（独立 PE + `audit_ordinary_pe_imports`）与 `A2R` 三端验证。

## 2. 架构方案

- **分层定位**：`std.gzip` 与 `std.archive` 均为 L3 纯 Auto 积木（`stdlib/ace/asm/`），仅注册于 `stdlib_assembled_files` 与 `uses_any_asm`，零 `sys.*` / `std.file` 依赖。
- **零碰撞命名**：既有 `stdlib/ace/sys/zip.at` 绑定文件系统；新建 `stdlib/ace/asm/archive.at`（`std.archive`）承担纯 Auto / `Storage` 归档读取与 `streamio` 解压桥接，与既有 `std.gzip`、`std.gzipfile`、`std.zip` 职责正交且零名称冲突。
- **对称积木链**：写入端（PLAN-1196）与读取/解压端（本计划）通过 `std.streamio`（PLAN-1220）的 `BufReader` / `BufWriter` / `TeeReader` / `LimitReader` 与 `std.digest_io` 形成可插拔字节流闭环。

## 3. 技术栈与分层边界

- **实现语言**：ACE 纯 Auto（纯 `i32` 算术；无 `else if`、无 `take`/`tag`/`ext` 变量名、无 `xs[i]`、无尾逗号、无参数 `move` 后复读）。
- **依赖边界**：`std.archive` 仅依赖 `std.gzip`、`std.digest`、`std.streamio`、`std.memstorage`、`std.bytes`；禁止导入 `std.sys*`、`std.file`。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §2 G6 / §3 L3 / §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md)、[ace-compression-and-archive-write.md](../specs/stdlib/design/ace-compression-and-archive-write.md)、[ace-byte-stream-io.md](../specs/stdlib/design/ace-byte-stream-io.md)。
- **已观察基线**：
  - `stdlib/ace/asm/gzip.at`（897 行）已实现 `gzip_writer_*` 与一次性全缓冲 `gzip_decompress_bytes(raw, max_bytes, out)`，但缺少裸 DEFLATE 解压出口与支持分块流式喂入的 `GzipReader` 状态机。
  - `stdlib/ace/sys/zip.at`（1450 行）已实现文件系统路径级 `list_json` / `read_text` / `extract_entry` 与 Stored `zip_writer_*`，但耦合 `std.file`，无法在 `Storage`/裸机/内存流上直接消费。
  - `stdlib/ace/asm/streamio.at`（PLAN-1220）已交付 `BufReader`/`BufWriter`/`LimitReader`/`TeeReader`。
- **授权与并发边界**：当前仅执行 `drafting` 建档；后续执行必须在独立 worktree `D:/autostack/.wt/lang-1232/auto-lang`（分支 `plan-1232-dev`）进行，暂存证据放 `D:/autostack/plan-artifacts/plan-1232/`。

## 5. 详细设计

### 5.1 `std.gzip` 增量流式解压（`stdlib/ace/asm/gzip.at`）

1. **裸 RFC 1951 解压**：
   - `deflate_decompress_bytes(raw List<int>, max_bytes int, out List<int>) int`：复用已有 `inflate_all_blocks` + 位流与 `align_byte`，校验精确字节结束位置与 `max_bytes` 上限（超限返回 `-2`，损坏返回 `-1`，失败清空 `out`）。
2. **分块状态机 `GzipReader`**：
   - `gzip_reader_new(max_bytes int) List<int>`
   - `gzip_reader_feed(r List<int>, chunk List<int>, off int, len int) int`：支持任意分片大小（含 1 字节 / 7 字节跨头尾切分），逐阶段解析 RFC 1952 10 字节头与可选 `FEXTRA`/`FNAME`/`FCOMMENT`/`FHCRC`、增量消费 DEFLATE 载荷并推进 IEEE CRC-32 与 ISIZE，校验 `0..=255` 字节域（`-3`）与 `max_bytes` 硬上限（`-2`）。
   - `gzip_reader_finish(r List<int>) int`：标记输入 EOF，核对完整 DEFLATE 结尾、8 字节尾标 CRC-32（`-3`）与 ISIZE（`-4`）；截断流返回 `-1`。
   - `gzip_reader_read(r List<int>, out List<int>, max_n int) int`：从解码输出缓冲按 `max_n` 增量拉取字节到 `out`。
   - `gzip_reader_eof(r List<int>) bool`、`gzip_reader_total_out(r List<int>) int`。

### 5.2 `std.archive` 积木链与纯 Auto ZIP 读取器（`stdlib/ace/asm/archive.at`）

1. **`std.streamio` Gzip 解压管道**：
   - `gzip_stream_copy(br List<int>, src_store List<int>, bw List<int>, dst_store List<int>, max_bytes int) int`：循环通过 `std.streamio.buf_reader_read` 从 `src_store` 拉块喂给 `GzipReader`，将解码字节通过 `std.streamio.buf_writer_write` 写入 `dst_store`，结束时 `gzip_reader_finish` + `buf_writer_flush`，任一错误及时返回负码且不遗留半成品状态。
2. **纯 Auto ZIP 归档读取器**：
   - `zip_reader_open_bytes(raw List<int>) List<int>` 与 `zip_reader_open_storage(src_store List<int>) List<int>`：定位 EOCD（`0x06054b50`）与 Central Directory（`0x02014b50`），强制限制条目数 `<= 4096`、归档体 `<= 16 MiB`；拒绝 ZIP64、多卷、加密条目（bit 0）、除 Method 0（Stored）与 Method 8（Deflated）外的方法，以及路径穿越条目名（`..`、前导 `/` 或 `\`、NUL）。
   - 元数据查询：`zip_reader_ok(zr) bool`、`zip_reader_err(zr) int`、`zip_reader_entry_count(zr) int`、`zip_reader_entry_name(zr, idx int) Str`、`zip_reader_entry_method(zr, idx int) int`、`zip_reader_entry_comp_size(zr, idx int) int`、`zip_reader_entry_uncomp_size(zr, idx int) int`、`zip_reader_find_entry(zr, name Str) int`。
   - 提取与流式输出：`zip_reader_read_entry_bytes(zr, raw List<int>, idx int, max_bytes int, out List<int>) int` 与 `zip_reader_extract_to_writer(zr, src_store List<int>, idx int, bw List<int>, dst_store List<int>, max_bytes int) int`：核对 Local File Header，按 Method 0 直接拷贝或 Method 8 调用 `deflate_decompress_bytes`，严格执行 `max_bytes` 炸弹拦截（`-2`）与 IEEE CRC-32 校验（`-3`）。

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1232-01` | `stdlib/ace/asm/gzip.at` | 仅提供全缓冲 `gzip_decompress_bytes`，无裸 DEFLATE 入口与分片 `GzipReader` | 新增 `deflate_decompress_bytes` 与分片状态机 `GzipReader` 族（100% 保留原有导出） | `AC-1`, `AC-4` |
| `SD-1232-02` | `stdlib/ace/asm/archive.at` | ZIP 读取仅存在于依赖 `std.file` 的 `std.zip`，无 `std.streamio` 解压管道 | 新增纯 Auto `std.archive`（`gzip_stream_copy` 与 `Storage`/内存 ZIP 读取提取器） | `AC-2`, `AC-3`, `AC-4` |

*状态同步（merge 时执行）*：更新 [Design 72 §4](../design/72-ace-modular-stdlib-evolution.md) 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

测试文件：`experimental/ace/crates/av/tests/cases/decompress_archive_1232.rs`（注册于 `conformance.rs`，每个 `#[test]` Debug 运行 `<= 10.000s`）：
- **V-01（`std.gzip` 裸 DEFLATE 与分片 `GzipReader`）**：使用真实 `zlib`/`gzip` 产出的 Stored / Fixed / Dynamic Huffman 样本验证 `deflate_decompress_bytes`；对含 `FNAME`/`FEXTRA`/`FHCRC` 的 gzip 流以 1 字节、7 字节、64 字节任意切分喂入 `GzipReader` 验证字节级一致；负控覆盖截断流、超 `max_bytes`（`max_bytes + 1` 返回 `-2`）、CRC-32 篡改（`-3`）与 ISIZE 篡改（`-4`）。
- **V-02（`std.archive` 积木链与纯 Auto ZIP 读取）**：验证 `BufReader` + `gzip_stream_copy` + `BufWriter` + `TeeReader` + `std.digest_io` 端到端组合；验证同时读取 PLAN-1196 Stored ZIP 与外部 Deflated（Method 8）ZIP 的条目枚举、查找与提取；负控覆盖 `../evil` 路径穿越、加密标志、未知压缩方法、炸弹超限与 CRC 篡改。
- **V-03（三端与零 OS 门禁）**：
  - `AV`、`AC`（`build_collections_checked` + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）与 `A2R`（`rustc --edition 2021`）同源实跑一致，保持零 `sys.*` 反向依赖；
  - 执行命令：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance --features test-toolchain decompress_archive_1232 -- --test-threads=1 --nocapture` -> **5/5 PASS**（`v01_gzip_deflate_ac_pe` `2.623s`, `v01_gzip_deflate_av` `2.203s`, `v02_streamio_zip_ac_pe` `7.379s`, `v02_streamio_zip_av` `3.792s`, `v03_zero_os_and_a2r_parity` `8.163s`）；
  - 向后兼容：`archive_write_1196` **7/7 PASS**（`202.57s`）；
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture` -> **4/4 PASS**；
  - `cargo t ace-stdlib ace-a2x` -> `ace-stdlib` **2/2 PASS**、`ace-a2x` **443/443 PASS**。

## 7. 验收标准

- `AC-1`: `deflate_decompress_bytes` 与 `GzipReader` 通过 Stored/Fixed/Dynamic 任意分片流式解压与所有错误负控。
- `AC-2`: `std.archive.gzip_stream_copy` 与 `std.streamio`（`BufReader`/`BufWriter`/`TeeReader`）协同工作无半状态泄漏。
- `AC-3`: 纯 Auto ZIP 读取器支持 Method 0/8、Central Directory 校验、防炸弹与防穿越拦截。
- `AC-4`: `AV` / `AC PE` / `A2R` 三端一致，保持零 `sys.*` 反向依赖、零新增编译告警。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1232/auto-lang`（`plan-1232-dev`）及 `D:/autostack/plan-artifacts/plan-1232/`，核对 `gzip.at` 内部 `inflate_all_blocks` 与 `streamio.at` 签名。
- [x] `T-02`: (`work`) 在 `stdlib/ace/asm/gzip.at` 增量实现 `deflate_decompress_bytes` 与分片 `GzipReader`。
- [x] `T-03`: (`work`) 实现 `stdlib/ace/asm/archive.at`（`gzip_stream_copy` 与纯 Auto ZIP 读取提取器）。
- [x] `T-04`: (`work`) 在 `stdlib.rs` 与 `source-query/.../packages.rs` 注册 `std.archive`（仅 `uses_any_asm`）。
- [x] `T-05`: (`work`) 编写并跑通 `decompress_archive_1232.rs`（`AV` / `AC PE` / `A2R` 三端与零 OS 门禁，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 跑通回归 `cargo t ace-stdlib ace-a2x`、`ace-core stdlib::tests` 与 `archive_write_1196`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-streaming-decompress-and-archive-read.md`（并更新 `ace-compression-and-archive-write.md` 索引），完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` | `plan_id: PLAN-1232` | `plan_revision: 1` | `outcome: pass` | `next: work (awaiting user confirmation)`
- 基线快照：`master@52c35162de`，模块命名 `std.archive` 与既有 `std.gzip`/`std.gzipfile`/`std.zip` 零冲突。
- `stage: review+merge` | `outcome: pass` | 代码落主提交 `f951d6f9e0`（rebase 至 `d00e77d74` 后 `--ff-only` 落主）。
- 规范沉淀：`docs/specs/stdlib/design/ace-streaming-decompress-and-archive-read.md`（SHA256 `7EC6988C4965F54722ACEE1D61EAB4285583027A2D61063FD646DF4348CA3B17`）。
- 独立复审结论：`AC-1`..`AC-4` 全部满足，100% 兼容 PLAN-1196，零 `sys.*` 依赖、零新增编译告警、无 workaround；worktree `lang-1232` 经 `wt-guard.ps1` 验证 `clean` 后移除，`plan-artifacts/plan-1232` 已清理。

## 10. 待澄清事项与 Re-plan 条件

- **Re-plan if**：
  1. Debug `AV` 下 1-byte 分片喂入大样本若触发指令步数预算上限，需评估是否在测试拆分为单用例（保持 `<= 10.000s`）或优化状态机位读取缓存。
  2. 既有 `std.zip`（`stdlib/ace/sys/zip.at`）若发现与 `std.archive` 之间需要显式路径适配器，须评估是否超出本计划范围。
