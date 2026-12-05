# ACE 标准库现代归档、二进制编码、JSON Writer 与 `std.db` 规范（PLAN-1246）

> **状态**：`active` · **所属计划**：PLAN-1246（Wave 7-B） · **层**：L3 纯 Auto 零 OS 模块

## 1. 模块清单

| 模块 | 源文件 | 核心能力 | 互操作 / 边界 |
| --- | --- | --- | --- |
| `std.tar` | `stdlib/ace/asm/tar.at` | POSIX USTAR 读写、`..`/绝对路径拒绝、`.tar.gz` 组合 | 复用 `std.gzip` |
| `std.zipwrite` | `stdlib/ace/asm/zipwrite.at` | ZIP Method 0 Stored + Method 8 Deflated（LZ77 + Fixed Huffman） | `std.archive.zip_reader_open_bytes` 双向往返 |
| `std.binenc` | `stdlib/ace/asm/binenc.at` | Base32（RFC 4648）、Base64URL（RFC 4648 §5）、CBOR（RFC 8949）、MessagePack | 截断/非法输入具名负错误码 |
| `std.jsonwriter` | `stdlib/ace/asm/jsonwriter.at` | 紧凑与缩进流式 JSON 状态机、`jw_raw_num` 语法校验 | 与 `std.jsonstream` 双向往返 |
| `std.db` | `stdlib/ace/asm/db.at` | 参数/值/线编码契约 + 纯 Auto 内存关系引擎（DDL/CRUD/WHERE/ORDER BY/LIMIT/PK/TX） | `DB_ERR_CONSTRAINT`、`BEGIN`/`COMMIT`/`ROLLBACK` |

## 2. 验证门槛

- `archive_binenc_db_1246` 在 AV、AC bare-metal PE（`<= 512 KiB`、零额外 OS DLL）与 A2R（`rustc --edition 2021`）三端全部通过。
