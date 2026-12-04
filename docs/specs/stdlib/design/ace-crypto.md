# ACE 密码学原语与安全随机规范（`std.crypto` / `std.rand.secure_bytes`）

> 路径：共享纯 Auto `stdlib/ace/asm/crypto.at`（零 OS 导入）、L1 系统库 `stdlib/ace/sys/rand.at`
> 状态：active（PLAN-1229 交付）

## 1. `std.rand` 原始 CSPRNG 字节接口（`stdlib/ace/sys/rand.at`）

- `secure_bytes(n int, out List<int>) int`：在 `0 <= n <= 32768` 内经 `pf_rand_fill` 写入原始 CSPRNG 字节至 `out`，成功返回 `n`，越界返回 `-3`，失败释放缓冲返回负码。
- `secure_u32_pair(out List<int>) int`：`secure_bytes(8, out)` 便捷包装。
- 既有 `secure_hex(n)` 与 `last_error()` 保持逐字节向后兼容。

## 2. `std.crypto` 纯 Auto 密码学原语（`stdlib/ace/asm/crypto.at`）

仅导入 `std.digest`（零 `std.rand` / `sys.*` 反向依赖），纯 `i32` 算术，兼容 `AV`、`AC`（独立 PE）与 `A2R`：

- **恒定时间比较**：`ct_eq_range(a, a_off, b, b_off, n) bool`、`ct_eq_bytes(a, b) bool`（无早退分支）。
- **HMAC-SHA256（RFC 2104 / RFC 4231）**：`hmac_sha256_bytes`、`hmac_sha256_hex`、`hmac_sha256_verify`（支持任意长度密钥，超 64 字节先哈希）。
- **HKDF-SHA256（RFC 5869）**：`hkdf_sha256_extract(salt, ikm)`、`hkdf_sha256_expand(prk, info, okm_len)`（`okm_len <= 8160`）、`hkdf_sha256`。
- **ChaCha20-Poly1305 AEAD（RFC 8439）**：
  - `chacha20_block`、`chacha20_xor`（`(hi16, lo16)` 32-bit 字对）
  - `poly1305_mac`（26 limb base-32 精确 `2^130 - 5` 归约）
  - `aead_chacha20_poly1305_seal` / `aead_chacha20_poly1305_open`（先验 Poly1305 Tag 再解密，任何 1-bit 密文/AAD/Tag 篡改返回 `CRYPTO_ERR_AUTH_FAILED() = -16` 且零明文写入）。

## 3. 验证指针

- `experimental/ace/crates/av/tests/cases/crypto_1229.rs`
- `cargo t ace-stdlib ace-a2x`
