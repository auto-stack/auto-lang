# ACE M2 公共流式摘要与校验规范（`std.digest` / `std.filedigest`）

> Status: verified Windows (PLAN-1186)；Linux 代码臂 deferred → [PLAN-1063](../../plans/1063-ace-stdlib-linux-deferred-validation.md) (`NOT_RUN`)。
> 依据：[PLAN-1186](../../plans/1186-m2-streaming-digests-and-checksums.md)、[M2 核心库](../../ace-migration/m2-stdlib-core.md)、[AAC 摘要与编解码 profile](../../auto-ac/aac-digest-codec-profile.md)。

## 1. 模块与装配身份

- **`std.digest`**（`stdlib/ace/asm/digest.at`）：随 `stdlib_assembled_files()` 与 `is_frozen_std_assembled_module` 冻结。纯 Auto、零 OS 导入、纯 i32 `(hi16, lo16)` 与 4-bit nibble 表算术，AV / AC PE / A2R / A2PY / AAC 共享同一算法源。
- **`std.filedigest`**（`stdlib/ace/sys/filedigest.at`）：随 `stdlib_sys_files()` 与 `is_frozen_std_sys_module` 冻结。通过 4 KiB 单一可复用缓冲分块读取平台文件并流式喂入 `std.digest`，O(1) 内存占用。

## 2. 公开 API 与不变量

- **SHA-256（FIPS 180-4）**：
  - 增量：`sha256_new() List<int>`、`sha256_update_range(st, data, off, len) int`、`sha256_update(st, data) int`、`sha256_update_str(st, s) int`、`sha256_finalize_bytes(st) List<int>`（32 原始字节）、`sha256_finalize_hex(st) Str`（64 位小写 hex）。
  - 一次性：`sha256_bytes`、`sha256_hex_bytes`、`sha256_hex`、`sha256_bytes_str`。
- **IEEE CRC-32（`0xEDB88320`，ZIP / ISO 3309）**：
  - 增量：`crc32_new() List<int>`、`crc32_update_range(st, data, off, len) int`、`crc32_update(st, data) int`、`crc32_update_str(st, s) int`、`crc32_finalize_hex(st) Str`、`crc32_finalize_hi(st) int`、`crc32_peek_lo(st) int`。
  - 一次性：`crc32_hex_bytes`、`crc32_hex`、`crc32_verify(bs, want_hi, want_lo) bool`。
- **预校验与终止态**：`update*` 在修改状态前校验：已关闭 `-1`、越界区间 `-2`、非 `0..=255` 字节 `-3`，失败后状态保持原样可继续合法更新；零长度更新为合法空操作返回 `0`；finalize 后再次 finalize 返回空（`""` / `[]`）。
- **流式文件摘要（`std.filedigest`）**：`FileDigestResult { ok, err, os_err, hex, bytes_read }`、`file_sha256_stream(path, max_bytes)`、`file_crc32_stream(path, max_bytes)`、兼容包装 `file_sha256(path)`。
  - 默认 `max_bytes = 1_048_576`；显式传入 `max_bytes > 1_048_576` 时在读取前进入 `transfer_begin(max_bytes)` 并在所有退出路径配对 `transfer_end()`，同时在正常与异常分支释放缓冲和文件句柄。
  - 仅在正常 EOF 后发射摘要；缺失、I/O 失败或超限（`budget_exceeded`）返回 `ok: false, hex: ""`。

## 3. 消费者共享

- **AAC**（`experimental/ace/aac/support/digest.at`）：移除重复 SHA-256 常量与压缩轮，直接调用 `std.digest`，保留 `sha256_hex` / `sha256_hex_bytes` / `sha256_hex_parts` 既有签名及 BLAKE3/帧业务。
- **ZIP**（`stdlib/ace/sys/zip.at`）：移除重复 CRC-32 表与更新循环，`verify_crc32` 直接调用 `std.digest.crc32_verify`，保留现有解压、坏 CRC 负控与预算行为。
- **Crypto（PLAN-1229）**：`std.crypto`（`stdlib/ace/asm/crypto.at`）消费 `std.digest` 提供 HMAC-SHA256、HKDF-SHA256 与 ChaCha20-Poly1305 AEAD，详见 [ace-crypto.md](ace-crypto.md)。
