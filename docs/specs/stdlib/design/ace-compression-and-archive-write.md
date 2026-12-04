---
spec_id: ace-compression-and-archive-write
title: ACE 流式压缩与归档写入（std.gzip / std.gzipfile / std.zip 写入）
status: active
plan: PLAN-1196
updated_at: 2026-12-03
---

# ACE 流式压缩与归档写入

## 1. 范围与模块分层

- `std.gzip`（`stdlib/ace/asm/gzip.at`，纯 Auto 装配集 `stdlib_assembled_files`）：RFC 1952（gzip）与 RFC 1951（DEFLATE）流式编码与有界解码。纯 `i32` 算术，无 OS 或外部 C/Rust 依赖，复用 `std.digest` IEEE CRC-32。（裸 DEFLATE 与分片 `GzipReader`、`std.archive` 流式解压及纯 Auto ZIP 读取见 [ace-streaming-decompress-and-archive-read.md](ace-streaming-decompress-and-archive-read.md)。）
- `std.gzipfile`（`stdlib/ace/sys/gzipfile.at`，系统库装配集 `stdlib_sys_files`）：原子文件级 gzip 压缩与有界解压包装，复用 `std.file` 原子替换（`.acegz.tmp` + `replace_atomic`）。
- `std.zip`（`stdlib/ace/sys/zip.at`，系统库装配集 `stdlib_sys_files`）：在既有 `list_json` / `read_text` / `extract_entry` 读取接口基础上，提供 ZIP Stored（Method 0）构建与原子落盘接口。

## 2. `std.gzip` 公开接口与合同

### 流式编码器

- `gzip_writer_new() List<int>`：初始化带有标准 RFC 1952 10 字节头（`1f 8b 08 00 00 00 00 00 00 ff`）与初始 CRC-32 / ISIZE 状态的写入器。
- `gzip_writer_write_range(w List<int>, data List<int>, off int, len int) int`：
  - 先校验未完成（否则 `-1`）、合法区间（否则 `-2`）及全部字节在 `0..=255`（否则 `-3`），任一校验失败均不推进状态。
  - 零长度写入为无操作（返回 `0`）。
  - 按每块最大 `65535` 字节切分为 RFC 1951 Stored 块（`BFINAL=0, BTYPE=00`）并同步推进 IEEE CRC-32 与 ISIZE（mod 2³²）。
- `gzip_writer_write(w List<int>, data List<int>) int`：等价于全区间写入。
- `gzip_writer_finish(w List<int>, out List<int>) int`：写入末块（`BFINAL=1, BTYPE=00, LEN=0`）及 8 字节小端序尾标（4B CRC-32 + 4B ISIZE），清空并写入 `out`。完成后再次写入或再次 `finish` 均返回 `-1`。
- `gzip_compress_bytes(data List<int>, out List<int>) int`：一次性压缩入口。

### 有界解码器

- `gzip_decompress_bytes(raw List<int>, max_bytes int, out List<int>) int`：
  - 校验魔数 `1f 8b`、CM=`8`、保留标志位 `FLG & 0xE0 == 0`；按规范跳过 `FEXTRA`、`FNAME`、`FCOMMENT` 并校验 `FHCRC`（`FLG & 0x02`）。
  - 解码 RFC 1951 `BTYPE=00/01/10` 流并检查精确字节结束位置。
  - 硬性 `max_bytes` 上限：`out.len() == max_bytes` 允许，`max_bytes + 1` 立即中止并返回 `-2`。
  - 尾端核对 `std.digest.crc32_verify`（不匹配返回 `-3`）与 ISIZE（不匹配返回 `-4`）。
  - 任意失败均清空 `out`，不返回部分解压结果。

## 3. `std.gzipfile` 原子文件接口

- `gzip_compress_file(src_path Str, dest_path Str, max_bytes int) int`
- `gzip_decompress_file(src_path Str, dest_path Str, max_bytes int) int`
- 拒绝对目录目标写盘；超出 `max_bytes` 或输入损坏时返回负码（`-2` / `-1` / `-3` / `-4`），不创建或破坏既有 `dest_path`，并清理 `.acegz.tmp` 临时文件。

## 4. `std.zip` Stored（Method 0）写入接口

- `zip_writer_new() List<int>`
- `zip_writer_add_stored_bytes(w List<int>, entry_name Str, data List<int>) int`
- `zip_writer_add_stored_text(w List<int>, entry_name Str, text Str) int`
- `zip_writer_finish_bytes(w List<int>, out List<int>) int`
- `zip_writer_write_file(w List<int>, dest_path Str) int`
- 约束：
  - 拒绝空条目名、`/` 或 `\` 开头、`\` 分隔、`..` 路径段、NUL 字节（`-2`）；拒绝重名条目（`-3`）；拒绝非法字节值（`-4`）；拒绝超过 `ZIP_MAX_CD_ENTRIES()`（4096）或 `ZIP_MAX_ARCHIVE_BYTES()`（16 MiB）（`-5`）；`finish` 后再次调用返回 `-1`。
  - 使用 UTF-8 标志位 `0x0800` 与 `std.digest` IEEE CRC-32，生成标准 Local File Header、Central Directory 与 EOCD。
  - `zip_writer_write_file` 拒绝目录目标并采用 `.acezip.tmp` + `replace_atomic`，失败清理临时文件。

## 5. 四端与平台覆盖

- Windows：`std.gzip` 在 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源实跑通过；`std.gzipfile` 与 `std.zip`（沿用 `std.file` / `PLAN-1064` 读取器的 `i64` 转换）在 AV、A2R、A2PY 三端同源实跑通过；与 Python `gzip` 及 `zipfile.ZipFile` 双向互读通过。
- Linux：按 `PLAN-1063` 移交专用 Linux 环境执行，当前记为 `NOT_RUN`。
