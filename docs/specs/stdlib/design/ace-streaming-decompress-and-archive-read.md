---
spec_id: ace-streaming-decompress-and-archive-read
title: ACE 流式解压与纯 Auto ZIP 归档读取（std.gzip / std.archive）
status: active
plan: PLAN-1232
updated_at: 2026-12-04
---

# ACE 流式解压与纯 Auto ZIP 归档读取

## 1. 范围与模块分层

- `std.gzip`（`stdlib/ace/asm/gzip.at`，L3 纯 Auto 装配集）：在保留 PLAN-1196 全部分组/一次性压缩与解压接口的基础上，增量交付裸 RFC 1951 `deflate_decompress_bytes` 与任意分片喂入的状态机 `GzipReader`。
- `std.archive`（`stdlib/ace/asm/archive.at`，L3 纯 Auto 装配集）：仅依赖 `std.gzip`、`std.digest`、`std.streamio`、`std.memstorage` 与 `std.bytes`，**零 `sys.*` / `std.file` 反向依赖**，提供 `BufReader`/`BufWriter` 流式 Gzip 解压管道与纯内存/`Storage` ZIP 归档读取提取器。
- 文件系统侧 `std.gzipfile` 与 `std.zip`（PLAN-1064/1196）保持 100% 向后兼容，详见 [ace-compression-and-archive-write.md](ace-compression-and-archive-write.md)。

## 2. `std.gzip` 增量接口

- `deflate_decompress_bytes(raw List<int>, max_bytes int, out List<int>) int`：解码 RFC 1951 `BTYPE=00/01/10` 流并核对精确字节结束；超 `max_bytes` 返回 `-2`，损坏返回 `-1`，失败清空 `out`。
- `GzipReader` 分片状态机：
  - `gzip_reader_new(max_bytes int) List<int>`
  - `gzip_reader_feed(r List<int>, chunk List<int>, off int, len int) int`（支持 1B/7B/64B 任意切分；4 字节头就绪即快速校验魔数 `1f 8b 08` 与保留标志位）
  - `gzip_reader_finish(r List<int>) int`（核对完整 DEFLATE 结尾、IEEE CRC-32 `-3`、ISIZE `-4`；截断流 `-1`；超 `max_bytes` `-2`）
  - `gzip_reader_read(r List<int>, out List<int>, max_n int) int`、`gzip_reader_eof(r List<int>) bool`、`gzip_reader_total_out(r List<int>) int`。

## 3. `std.archive` 公开接口

- 流式解压管道：`gzip_stream_copy(br, r, src_store, rbuf, bw, w, dst_store, wbuf, max_bytes) int` 与 `gzip_decompress_storage(src_store, dst_store, max_bytes) int`，无缝接入 `std.streamio`（PLAN-1220）`BufReader` / `BufWriter` / `LimitReader` / `TeeReader`。
- 纯 Auto ZIP 读取与提取：
  - 错误码：`ZIP_OK()=0`、`ZIP_ERR_CORRUPT()=-1`、`ZIP_ERR_OVER_LIMIT()=-2`、`ZIP_ERR_CRC_MISMATCH()=-3`、`ZIP_ERR_UNSUPPORTED()=-4`、`ZIP_ERR_UNSAFE_PATH()=-5`、`ZIP_ERR_NOT_FOUND()=-6`、`ZIP_ERR_INVALID_ARG()=-7`。
  - 打开与元数据：`zip_reader_open_bytes`、`zip_reader_open_storage`、`zip_reader_ok`、`zip_reader_err`、`zip_reader_entry_count`、`zip_reader_entry_name`、`zip_reader_entry_method`、`zip_reader_entry_comp_size`、`zip_reader_entry_uncomp_size`、`zip_reader_find_entry`。
  - 安全性：限制条目数 `<= 4096` 与归档体 `<= 16 MiB`；拒绝 ZIP64、多卷、加密条目（bit 0）、除 Method 0（Stored）与 Method 8（Deflated）外的方法、路径穿越（`..`、前导 `/` 或 `\`、NUL）。
  - 提取：`zip_reader_read_entry_bytes` 与 `zip_reader_extract_to_writer`（均强制 `max_bytes` 炸弹拦截与 `std.digest.crc32_verify` 校验）。

## 4. 三端与兼容验证

- Windows：`decompress_archive_1232` 5/5 PASS（AV `2.574s`/`3.586s`，AC PE `4.151s`/`7.332s` + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`，A2R `rustc --edition 2021` `6.785s` + 零 `sys.*`）；`archive_write_1196` 7/7 PASS（`202.57s`）；`ace-stdlib` 2/2、`ace-a2x` 443/443、`ace-core stdlib::tests` 4/4 全绿。
