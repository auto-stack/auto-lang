---
plan_id: PLAN-1245
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-advanced-crypto-kdf-ecc-and-x509
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-crypto-x509.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/cryptox
  - stdlib/asm/kdf
  - stdlib/asm/ecc
  - stdlib/asm/x509
touched_goals:
  - ace-m2-stdlib-wave7
  - ace-m2-crypto-x509
affects:
  - stdlib/ace/asm/cryptox.at
  - stdlib/ace/asm/kdf.at
  - stdlib/ace/asm/ecc.at
  - stdlib/ace/asm/x509.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/crypto_x509_1245.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-crypto-x509.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1245] M2 高级密码学、KDF、Curve25519 椭圆曲线与 X.509 证书（Wave 7-A）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 7-A](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 推进 D5（现代安全生态），在保持现有 `digest.at` / `crypto.at` 字节冻结的前提下，新增 4 个纯 Auto 零 OS 模块：
1. `std.cryptox`（`stdlib/ace/asm/cryptox.at`）：SHA-512 / SHA-384 / HMAC-SHA512、BLAKE3（含 keyed hash 与 derive_key）、AES-128-GCM / AES-256-GCM（AEAD）。
2. `std.kdf`（`stdlib/ace/asm/kdf.at`）：BLAKE2b-512 / 变长 BLAKE2b、PBKDF2-HMAC-SHA256 / PBKDF2-HMAC-SHA512、Argon2id（RFC 9106）。
3. `std.ecc`（`stdlib/ace/asm/ecc.at`）：基于安全肢元算术的 Curve25519 有限域与 X25519（RFC 7748）ECDH、Ed25519（RFC 8032）签名与验签。
4. `std.x509`（`stdlib/ace/asm/x509.at`）：PEM（RFC 7468）编解码、ASN.1 DER TLV/OID 解析、X.509 v3 证书解析与 Ed25519 自签名证书端到端验签。

## 1. 目标

1. 新增 4 个纯 Auto 零 OS 模块 `cryptox.at`、`kdf.at`、`ecc.at`、`x509.at` 并接入 `stdlib_assembled_files()` 与 `source-query`。
2. 编写 `docs/specs/stdlib/design/ace-crypto-x509.md`，同步 `ace-six-backend-matrix.md` 与 `ace-stdlib-api-reference.md`。
3. 编写并跑通 `crypto_x509_1245.rs`，覆盖官方标准测试向量（FIPS 180-4、BLAKE3、NIST AES-GCM、RFC 6070、RFC 9106、RFC 7748、RFC 8032、RFC 5280），并在 AV、AC PE（`<= 512 KiB`、零额外 DLL）与 A2R（`rustc --edition 2021`）三端通过，每例耗时 `<= 10.0s`。

## 2. 架构方案

- **溢出安全肢元算术**：64 位运算（SHA-512、BLAKE2b、Argon2id）使用 `4 × 16-bit` 肢元，32 位运算（BLAKE3、AES-GCM）使用 `2 × 16-bit` 肢元，Curve25519 有限域运算采用安全肢元进位与 `i64` 累加，避免有符号 32 位溢出。
- **正交零依赖**：全部仅依赖 `stdlib/ace/asm/*` 纯 Auto 模块（`crypto.ct_eq_range`、`digest`、`bits`、`conv`、`bytes`），零 `sys.*` 导入。

## 3. 详细设计

- `std.cryptox`: `sha512_bytes`/`sha512_hex`/`sha384_bytes`/`sha384_hex`/`hmac_sha512_bytes`/`hmac_sha512_hex`、`blake3_hash`/`blake3_hex`/`blake3_keyed_hash`/`blake3_derive_key`、`aes_gcm_seal`/`aes_gcm_open`。
- `std.kdf`: `blake2b_512_bytes`/`blake2b_var_bytes`、`pbkdf2_sha256_bytes`/`pbkdf2_sha256_hex`/`pbkdf2_sha512_bytes`/`pbkdf2_sha512_hex`、`argon2id_hash`。
- `std.ecc`: `x25519_scalarmult`/`x25519_public_key`、`ed25519_public_key`/`ed25519_sign`/`ed25519_verify`。
- `std.x509`: `pem_decode`/`pem_encode`、`der_read_tlv`/`der_decode_oid`/`der_read_int_hex`/`der_read_str`、`x509_parse_der`/`x509_parse_pem`/`x509_verify_ed25519_self_signed`。

## 4. 验收标准

- `AC-1`: `std.cryptox`（SHA-512/384、HMAC-SHA512、BLAKE3、AES-128/256-GCM 加解密与篡改拒绝）通过 FIPS/NIST/BLAKE3 标准向量，并在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-2`: `std.kdf`（BLAKE2b、PBKDF2-SHA256/512、Argon2id）与 `std.ecc`（X25519、Ed25519）通过 RFC 6070/9106/7748/8032 标准向量与篡改负控，并在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-3`: `std.x509`（PEM、DER TLV/OID、X.509 v3 字段/SAN 提取及 Ed25519 自签名证书验签）在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-4`: `stdlib_matrix_audit_1235` 全绿，`ace-core stdlib::tests` 全绿，`gen_ace_stdlib_api_docs.py --check` exit 0。
- `AC-5`: `cargo t ace-stdlib` 全绿，新增单测均 `<= 10.0s`。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1245/auto-lang`（分支 `plan-1245-dev`）及 `D:/autostack/plan-artifacts/plan-1245/`。
- [x] `T-02`: (`work`) 实现纯 Auto 模块 `cryptox.at` 与 `kdf.at` 并接入 `stdlib_assembled_files()` / `source-query`。
- [x] `T-03`: (`work`) 实现纯 Auto 模块 `ecc.at` 与 `x509.at` 并接入 `stdlib_assembled_files()` / `source-query`。
- [x] `T-04`: (`work`) 编写 `docs/specs/stdlib/design/ace-crypto-x509.md`，同步 `ace-six-backend-matrix.md` 并重生成 `ace-stdlib-api-reference.md`。
- [x] `T-05`: (`work`) 编写并跑通 `experimental/ace/crates/av/tests/cases/crypto_x509_1245.rs`（AV + AC PE + A2R）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1245` 并同步 Design 74 & Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1245` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1245` | `outcome: pass` | 4 模块（`std.cryptox`/`std.kdf`/`std.ecc`/`std.x509`）全部纯 Auto 零 OS 实现，AV / AC PE（全部 `<= 418,816 B < 512 KiB`，零 OS DLL） / A2R 三端 10/10 通过；`stdlib_matrix_audit_1235`、`ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check`、`cargo t ace-stdlib` 全绿。
- Spec hashes:
  - `docs/specs/stdlib/design/ace-crypto-x509.md`: `076A84E0C6760A6378B38A4BE1F28B2D58FB2A3572C4622B160BB3F9823DBA5D`
  - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `A2BF69FBA37B43A13345B6CDF0281243D9511A289DE8B06F298FD41BD2375F9B`
  - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `C0DF4B4C20CAFC4E0143A122222652DDD25EEB05EF58FE6A323F418936332D9B`

## 7. 验证记录

- `python scripts/gen_ace_stdlib_api_docs.py --check`: exit 0 (`91802 bytes`)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance crypto_x509_1245 -- --nocapture --test-threads=1`: **10 passed, 0 failed** (`244.27s`):
  - `v01a_sha512_blake3`: AV+AC(`pe_bytes=296448`)+A2R PASS (`15.961s`)
  - `v01b_aes_gcm`: AV+AC(`pe_bytes=233472`)+A2R PASS (`18.431s`)
  - `v02a1_argon2id`: AV+AC(`pe_bytes=274432`)+A2R PASS (`33.213s`)
  - `v02a2_pbkdf2_512`: AV+AC(`pe_bytes=370176`)+A2R PASS (`19.065s`)
  - `v02a3_pbkdf2_256`: AV+AC(`pe_bytes=370176`)+A2R PASS (`14.767s`)
  - `v02b_x25519`: AV+AC(`pe_bytes=166400`)+A2R PASS (`24.999s`)
  - `v03a_ed25519_sign`: AV+AC(`pe_bytes=349184`)+A2R PASS (`29.236s`)
  - `v03b_ed25519_verify`: AV+AC(`pe_bytes=352256`)+A2R PASS (`35.990s`)
  - `v04a_x509_parse`: AV+AC(`pe_bytes=336896`)+A2R PASS (`12.581s`)
  - `v04b_x509_verify`: AV+AC(`pe_bytes=418816`)+A2R PASS (`39.573s`)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`: PASS
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests`: 4 passed, 0 failed
- `cargo t ace-stdlib`: PASS (2/2 executed in `ace-stdlib-conformance`, `6.63s`)
