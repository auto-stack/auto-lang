---
plan_id: PLAN-1279
status: executing                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave9c-protobuf-http2-compressx-jwt-totp
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/protobuf
  - stdlib/asm/hpack
  - stdlib/asm/http2
  - stdlib/asm/lz4
  - stdlib/asm/zstd
  - stdlib/asm/jwt
  - stdlib/asm/totp
touched_goals:
  - ace-m2-stdlib-wave9
affects:
  - stdlib/ace/asm/protobuf.at
  - stdlib/ace/asm/hpack.at
  - stdlib/ace/asm/http2.at
  - stdlib/ace/asm/lz4.at
  - stdlib/ace/asm/zstd.at
  - stdlib/ace/asm/jwt.at
  - stdlib/ace/asm/totp.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave9c_protocols_1279.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 1
total_steps: 7
---

# [PLAN-1279] Wave 9-C：`std.protobuf` + `std.hpack` + `std.http2` + `std.lz4` + `std.zstd` + `std.jwt` + `std.totp`

## 0. 变更摘要

围绕 [Design 75 §1 Wave 9-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-四波演进总览与优先级wave-8--wave-11)，新增 7 个纯 Auto 零 OS 标准库模块（`stdlib_assembled_files` `62 → 69`，全库 `107 → 114`）：
1. `std.protobuf`（Protobuf v3 线编码与字段解析）
2. `std.hpack`（RFC 7541 HPACK 静态表/动态表/前缀整数编解码）
3. `std.http2`（RFC 9113 HTTP/2 帧编解码、连接前言、控制帧构造与流状态机）
4. `std.lz4`（LZ4 Block 与标准 `0x184D2204` Frame 压缩/解压）
5. `std.zstd`（RFC 8878 Zstandard `0xFD2FB528` Frame + Raw/RLE Block 压缩/解压）
6. `std.jwt`（RFC 7519 JWT HS256 & EdDSA 签名/验签/解码与 `exp` 过期检查）
7. `std.totp`（RFC 4226 HOTP & RFC 6238 TOTP SHA-1/SHA-256，含官方 RFC 向量验证）

## 1. 目标

1. 全部 7 个模块零 OS/平台依赖、仅依赖纯 Auto 基础模块。
2. 全部 7 个模块在 **AV / AC 裸机 PE（`<= 512 KiB`，零额外 OS DLL）/ A2R / A2PY / A2C / A2TS** 六端同 oracle 实跑通过。
3. 同步更新 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1`、`stdlib_a2c_a2ts_1256.rs` 与 `gen_ace_stdlib_api_docs.py --check`。

## 2. 验收标准

- `AC-1`: `wave9c_protocols_1279` 六端实跑全绿，AC 裸机 PE `<= 512 KiB` 且零 OS DLL。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=114`）与 `gen_ace_stdlib_api_docs.py --check` 全绿。
- `AC-3`: `ace-core stdlib::tests` 与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1279/auto-lang`（分支 `plan-1279-dev`）及 `D:/autostack/plan-artifacts/plan-1279/`。
- [ ] `T-02`: (`work`) 实现 `stdlib/ace/asm/{protobuf,hpack,http2,lz4,zstd,jwt,totp}.at`。
- [ ] `T-03`: (`work`) 接入 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1` 与 `stdlib_a2c_a2ts_1256.rs`，重生成 API 文档并校验 `--check`。
- [ ] `T-04`: (`work`) 编写 `wave9c_protocols_1279.rs` 覆盖六端实跑与裸机 PE 门禁。
- [ ] `T-05`: (`work`) 跑通 `ace-core stdlib::tests`、`wave9c_protocols_1279`、`stdlib_matrix_audit_1235`、`stdlib_1256_all_` 与 `cargo t ace-stdlib`。
- [ ] `T-06`: (`review`) 独立复审。
- [ ] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1279`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1279`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1279` | `plan_revision: 1` | `outcome: pass`
