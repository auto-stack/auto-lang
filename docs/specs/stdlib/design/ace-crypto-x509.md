# ACE 高级密码学、KDF、Curve25519 与 X.509 规范（PLAN-1245）

> **状态**：已交付基线（PLAN-1245）；纯 Auto 零 OS 依赖，在 AV、AC PE（`<= 512 KiB`、零额外 DLL）与 A2R（`rustc --edition 2021`）三端验证通过。

## 1. 模块组成（`stdlib/ace/asm/`）

| 模块 | 层级 | 核心能力 | 对标标准 |
|---|---|---|---|
| `std.cryptox` | L3 | `sha512_*`/`sha384_*`/`hmac_sha512_*`、`blake3_hash`/`blake3_keyed_hash`/`blake3_derive_key`、`aes_gcm_seal`/`aes_gcm_open` | FIPS 180-4、BLAKE3、FIPS 197、NIST SP 800-38D |
| `std.kdf` | L3 | `blake2b_512_*`/`blake2b_var_bytes`、`pbkdf2_sha256_*`/`pbkdf2_sha512_*`、`argon2id_hash` | RFC 7693、RFC 2898 / 6070、RFC 9106 |
| `std.ecc` | L3 | `x25519_scalarmult`/`x25519_public_key`、`ed25519_public_key`/`ed25519_sign`/`ed25519_verify` | RFC 7748、RFC 8032 |
| `std.x509` | L3 | `pem_encode`/`pem_decode`、`der_read_tlv`/`der_decode_oid`/`der_read_int_hex`/`der_read_str`、`x509_parse_der`/`x509_parse_pem`/`x509_verify_ed25519_self_signed` | RFC 7468、X.690 DER、RFC 5280、RFC 8410 |

## 2. 安全与数值约束

- **零 OS 依赖**：四个模块仅依赖纯 Auto `stdlib/ace/asm/*`，无 `sys.*` 导入。
- **溢出安全**：64 位字采用 `4 × 16-bit` 肢元，32 位字采用 `2 × 16-bit` 肢元，Curve25519 有限域采用 `16 × 16-bit` 肢元配 `i64` 累加。
- **常数时间比较**：AES-GCM 标签校验复用 `std.crypto.ct_eq_range`。
- **严格边界拒绝**：PEM 非法头尾/填充、DER 非规范长度/前导零/截断、Argon2id 非法参数、X25519 全零共享密钥、Ed25519 非规范标量/点或篡改签名均返回确定性负错误码。
