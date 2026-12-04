---
plan_id: PLAN-1229
status: archived               # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-csprng-hmac-hkdf-and-aead
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-digests-and-checksums.md
  - docs/specs/stdlib/design/ace-crypto.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/sys/rand-bytes
  - stdlib/asm/crypto
touched_goals:
  - ace-m2-stdlib-wave2
  - ace-m2-crypto-foundation
affects:
  - docs/specs/stdlib/design/ace-digests-and-checksums.md
current_step: 7
total_steps: 7
---

# [PLAN-1229] M2 密码学安全随机（CSPRNG）、HMAC-SHA256、HKDF 与 ChaCha20-Poly1305 AEAD

## 0. 变更摘要

补齐 `std.rand` 的原始 CSPRNG 字节接口（`secure_bytes`，零破坏保留 `secure_hex`/`last_error`），并在纯 Auto L3 算法层新增 `stdlib/ace/asm/crypto.at`（`std.crypto`），基于 `std.digest` 交付恒定时间字节比较、HMAC-SHA256（RFC 2104/4231）、HKDF-SHA256（RFC 5869）与纯 `i32` ChaCha20-Poly1305 AEAD（RFC 8439），覆盖 `AV`、`AC`（独立 PE）与 `A2R` 三端官方向量与篡改负控验收。

## 1. 目标

1. 在 `stdlib/ace/sys/rand.at` 增量交付 `secure_bytes(n, out)` 与 `secure_u32_pair(out)`，使密钥与 nonce 生成不再绕道 hex 解码。
2. 在 `stdlib/ace/asm/crypto.at`（`std.crypto`）交付纯 Auto（零 OS 导入）恒定时间比较、HMAC-SHA256、HKDF-SHA256 与 ChaCha20-Poly1305 AEAD。
3. 严守密码学边界：认证先于解密（authenticate-then-decrypt），任意 1-bit 密文/标签/AAD 篡改返回确定性 `CRYPTO_ERR_AUTH_FAILED()` 且零明文泄漏。

## 2. 架构方案

- **分层解耦**：
  - L1 `std.rand`（`stdlib/ace/sys/rand.at`）：仅做平台 CSPRNG 字节填充（复用既有 `pf_rand_fill`，单次上限 32 KiB）。
  - L3 `std.crypto`（`stdlib/ace/asm/crypto.at`）：仅导入 `std.digest` 与 `std.bytes`，**零 OS/平台依赖**，纯 `i32` `(hi16, lo16)` 拆半 ARX 与 Poly1305 130-bit limb 算术，确保 `bare-metal` / `AV` / `AC PE` / `A2R` 单源共享。

## 3. 技术栈与分层边界

- **实现语言**：ACE 纯 Auto（纯 `i32` 算术，复用 `std.digest` 的 `xor4`/查表模式避开中缀位运算限制）。
- **边界约束**：`std.crypto` 绝不反向导入 `std.rand` 或 `std.sys*`，保证无 OS 环境下仍可独立验证签名/AEAD 解密。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §2 G6 / §3 L3 / §4 Wave 2](../design/72-ace-modular-stdlib-evolution.md)、[ace-digests-and-checksums.md](../specs/stdlib/design/ace-digests-and-checksums.md)。
- **已观察基线**：
  - `stdlib/ace/sys/rand.at`（PLAN-973）仅提供 `secure_hex(n) Str` 与 `last_error() Str`，缺少直接输出 `List<int>` 字节的接口。
  - `stdlib/ace/asm/digest.at`（PLAN-1186）已交付纯 Auto FIPS 180-4 SHA-256（`sha256_new`/`update_range`/`finalize_bytes`）与 IEEE CRC-32，但尚无 HMAC、HKDF、AEAD 与恒定时间比较。
- **授权与并发边界**：本阶段仅完成 `drafting` 建档；后续执行须在独立 worktree `D:/autostack/.wt/lang-1229/auto-lang`（分支 `plan-1229-dev`）进行。

## 5. 详细设计

### 5.1 `std.rand` 增量扩展（`stdlib/ace/sys/rand.at`）

- `pub fn secure_bytes(n int, out List<int>) int`：校验 `0 <= n <= 32768`，经 `buf_alloc(n)` + `pf_rand_fill(region, 0, n)` 读取原始随机字节并写入 `out`，失败释放缓冲返回负错误码，成功返回 `n`。
- `pub fn secure_u32_pair(out List<int>) int`：生成 8 字节（拆分为四个 16-bit 或两个 32-bit 单元供随机数种子/nonce 构造）。
- 既有 `secure_hex(n)` 与 `last_error()` 签名和行为逐字节保持兼容。

### 5.2 `std.crypto`（`stdlib/ace/asm/crypto.at`）

1. **错误码常量**：`CRYPTO_OK() -> 0`、`CRYPTO_ERR_INVALID_ARG() -> -3`、`CRYPTO_ERR_OUT_OF_BOUNDS() -> -4`、`CRYPTO_ERR_AUTH_FAILED() -> -16`、`CRYPTO_ERR_OUTPUT_TOO_LONG() -> -17`。
2. **恒定时间比较**：`ct_eq_bytes(a List<int>, b List<int>) bool`、`ct_eq_range(a List<int>, a_off int, b List<int>, b_off int, n int) bool`（无早退分支，逐字节累加异或差值）。
3. **HMAC-SHA256（RFC 2104 / RFC 4231）**：`hmac_sha256_bytes(key, msg)`、`hmac_sha256_hex(key, msg)`、`hmac_sha256_verify(key, msg, expected_tag)`（经 `ct_eq_bytes` 校验）。
4. **HKDF-SHA256（RFC 5869）**：`hkdf_sha256_extract(salt, ikm)`、`hkdf_sha256_expand(prk, info, okm_len)`（限制 `okm_len <= 255 * 32`）、`hkdf_sha256(salt, ikm, info, okm_len)`。
5. **ChaCha20-Poly1305 AEAD（RFC 8439）**：
   - `chacha20_xor(key32, nonce12, counter, input, out) int`
   - `poly1305_mac(key32, msg, out_tag16) int`（130-bit 素数 `2^130 - 5` 多 limb 无符号归约）
   - `aead_chacha20_poly1305_seal(key32, nonce12, aad, plaintext, out_ct, out_tag16) int`
   - `aead_chacha20_poly1305_open(key32, nonce12, aad, ciphertext, tag16, out_pt) int`（先验 Poly1305 tag 再解密，校验失败清空/不写 `out_pt` 并返回 `CRYPTO_ERR_AUTH_FAILED()`）。

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1229-01` | `stdlib/ace/sys/rand.at` | 仅提供 `secure_hex` 与 `last_error` | 增量导出 `secure_bytes` / `secure_u32_pair`，不破坏旧 API | `AC-1` |
| `SD-1229-02` | `stdlib/ace/asm/crypto.at` | 无纯 Auto HMAC / HKDF / AEAD 与恒定时间比较 | 新增 `std.crypto`（`ct_eq_*`、HMAC-SHA256、HKDF-SHA256、ChaCha20-Poly1305 AEAD） | `AC-2`, `AC-3` |

*状态同步（merge 时执行）*：更新 [Design 72](../design/72-ace-modular-stdlib-evolution.md) §4 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

测试文件：`experimental/ace/crates/av/tests/cases/crypto_1229.rs`（注册于 `conformance.rs`）。
- **V-01（RFC 官方向量与篡改负控）**: 覆盖 RFC 4231（HMAC-SHA256 Test Cases 1–4）、RFC 5869（HKDF-SHA256 Test Cases 1–3）与 RFC 8439 §2.8.2（AEAD ChaCha20-Poly1305 官方向量），外加 1-bit 篡改密文 / AAD / Tag 负控（必须返回 `CRYPTO_ERR_AUTH_FAILED()` 且 `out_pt.len() == 0`）。
- **V-02（CSPRNG 实时闭环）**: `std.rand.secure_bytes` 生成随机密钥与 12 字节 nonce -> `hkdf_sha256` 派生子密钥 -> `aead_chacha20_poly1305_seal` / `open` 往返。
- **V-03（三端与零 OS 门禁）**: `std.crypto` 单独编译时零 `sys.*` 依赖，`AC` 独立 PE 通过 `audit_ordinary_pe_imports`（零 `ws2_32.dll`），`AV` / `AC PE` / `A2R` 三端一致；单用例 `<= 10.000s`，回归 `digest_1186` 与 `cargo t ace-stdlib ace-a2x`。（当前均未执行）

## 7. 验收标准

- `AC-1`: `std.rand.secure_bytes` 在 `AV` / `AC` / `A2R` 生成指定长度非零熵字节并保持 `secure_hex` 兼容。
- `AC-2`: HMAC-SHA256、HKDF-SHA256 与 ChaCha20-Poly1305 100% 匹配 RFC 4231 / 5869 / 8439 官方测试向量，篡改检验零明文泄漏。
- `AC-3`: `std.crypto` 零 OS 导入，三端结果一致。
- `AC-4`: 零新增编译告警，无临时 workaround。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1229/auto-lang`（`plan-1229-dev`）及 `D:/autostack/plan-artifacts/plan-1229/`，核对 `std.rand` 与 `std.digest` 边界。
- [x] `T-02`: (`work`) 在 `stdlib/ace/sys/rand.at` 增量实现 `secure_bytes` 与 `secure_u32_pair`。
- [x] `T-03`: (`work`) 实现 `stdlib/ace/asm/crypto.at` 的恒定时间比较、HMAC-SHA256 与 HKDF-SHA256。
- [x] `T-04`: (`work`) 实现 `stdlib/ace/asm/crypto.at` 的 ChaCha20、Poly1305 与 AEAD `seal`/`open`。
- [x] `T-05`: (`work`) 在 `experimental/ace/crates/core/src/source/packages/stdlib.rs` 与 `experimental/ace/crates/source-query/src/modules/packages.rs` 注册 `std.crypto`（仅 `uses_any_asm`）。
- [x] `T-06`: (`work`) 编写并跑通 `crypto_1229.rs`（V-01/V-02/V-03 三端与零 OS 门禁，单用例 `<= 10.000s`）及回归测试。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-crypto.md` 与 `ace-digests-and-checksums.md`，完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` (2026-12-04): `plan_id: PLAN-1229`, `plan_revision: 1`, `outcome: pass`, `next: work` — 基于 `std.digest`（PLAN-1186）与 `std.rand`（PLAN-973）完成 Wave 2 密码学基石建档。
- `stage: goal` (2026-12-04): started in D:/autostack/.wt/lang-1229/auto-lang (plan-1229-dev).
- `stage: reviewed` (2026-12-04): independent planner review APPROVED (`3381ccdb82`, `crypto_1229` 5/5 PASS: `v01_ac_pe` `2.633s`, `v01a_av` `6.506s`, `v01b_av` `1.236s`, `v02_csprng_av` `3.367s`, `v03_a2r` `2.272s`; `ace-stdlib` + `ace-a2x` PASS; `ace-core stdlib::tests` 4/4 PASS `0.52s`; `ace-crypto.md` SHA256 `A1F3CD8CE8DA7644E15DB46A3BF1680EEAFEF62C596BA14F23D5D6D557F5E026`, `ace-digests-and-checksums.md` SHA256 `71921B252AC8E458D98FBDF34031910F1FC038F825096800EB1FF92FA72B4CF5`).
- `stage: merged` (2026-12-04): landed on master via --ff-only (`3381ccdb82a9bfd93c6a88162ebbfd56fbceabef`), archived to `docs/plans/archive/1229-m2-csprng-hmac-hkdf-and-aead.md`.
- `stage: cleaned` (2026-12-04): wt-guard.ps1 clean; removed D:/autostack/.wt/lang-1229/auto-lang, D:/autostack/.wt/lang-1229, branch plan-1229-dev, and D:/autostack/plan-artifacts/plan-1229/.

## 10. 待澄清事项与 Re-plan 条件

- 待澄清事项：无（RFC 8439/5869/4231 为固定标准向量）。
- **Re-plan if**: Poly1305 130-bit 多 limb 乘法在纯 `i32` 下超出 `AV` 默认步数或单用例超过 `10.000s` 需要进一步分块优化。
