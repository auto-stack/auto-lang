---
plan_id: PLAN-1246
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-tar-zipwrite-binenc-jsonwriter-and-db
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-archive-binenc-db.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/tar
  - stdlib/asm/zipwrite
  - stdlib/asm/binenc
  - stdlib/asm/jsonwriter
  - stdlib/asm/db
touched_goals:
  - ace-m2-stdlib-wave7
  - ace-m2-archive-binenc-db
affects:
  - stdlib/ace/asm/tar.at
  - stdlib/ace/asm/zipwrite.at
  - stdlib/ace/asm/binenc.at
  - stdlib/ace/asm/jsonwriter.at
  - stdlib/ace/asm/db.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/archive_binenc_db_1246.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-archive-binenc-db.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1246] M2 现代归档、二进制编码、JSON Writer 与 `std.db` 契约（Wave 7-B）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 7-B](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 关闭 D5（数据与归档闭环），新增 5 个纯 Auto 零 OS 模块：
1. `std.tar`（`stdlib/ace/asm/tar.at`）：POSIX USTAR 读写、路径遍历安全校验与 `.tar.gz` 组合流。
2. `std.zipwrite`（`stdlib/ace/asm/zipwrite.at`）：纯 Auto ZIP 归档写入（Method 0 Stored + Method 8 Deflated LZ77/Fixed Huffman 压缩），与 `std.archive` / `std.gzip` 双向闭环。
3. `std.binenc`（`stdlib/ace/asm/binenc.at`）：Base32（RFC 4648）、Base64URL（RFC 4648 §5）、CBOR（RFC 8949）与 MessagePack 编解码器。
4. `std.jsonwriter`（`stdlib/ace/asm/jsonwriter.at`）：流式严格状态机 JSON 序列化器（紧凑与缩进排版），与 `std.jsonstream` 往返闭环。
5. `std.db`（`stdlib/ace/asm/db.at`）：标准数据库错误/值/参数契约、外部驱动参数线编码及纯 Auto 内存关系引擎（DDL/CRUD/WHERE/ORDER BY/LIMIT/主键约束/事务回滚）。

## 1. 目标

1. 新增 5 个纯 Auto 零 OS 模块 `tar.at`、`zipwrite.at`、`binenc.at`、`jsonwriter.at`、`db.at` 并接入 `stdlib_assembled_files()` 与 `source-query`。
2. 编写 `docs/specs/stdlib/design/ace-archive-binenc-db.md`，同步 `ace-six-backend-matrix.md` 与 `ace-stdlib-api-reference.md`。
3. 编写并跑通 `archive_binenc_db_1246.rs`，在 AV、AC PE（`<= 512 KiB`、零额外 DLL）与 A2R 三端通过，每例耗时 `<= 10.0s`。

## 2. 架构方案

- **双向互操作闭环**：`std.tar` 复用 `std.gzip`、`std.zipwrite` 写入的归档由 `std.archive.zip_open` 直接解包核验、`std.jsonwriter` 输出由 `std.jsonstream` 校验解析。
- **`std.db` 契约 + 内存引擎双轨**：提供标准参数绑定与线编码协议供外部数据库驱动复用，同时内置纯 Auto 内存关系引擎实现零 OS SQL 子集执行与事务快照回滚。

## 3. 详细设计

- `std.tar`: `tar_writer_*`、`tar_open`/`tar_entry_*`、`targz_compress`/`targz_decompress`。
- `std.zipwrite`: `zipw_new`/`zipw_add_stored`/`zipw_add_deflated`/`zipw_finish`（含 RFC 1951 固定霍夫曼 Deflate 压缩器）。
- `std.binenc`: `base32_*`、`base64url_*`、`cbor_enc_*`/`cbor_dec_*`、`msgpack_enc_*`/`msgpack_dec_*`。
- `std.jsonwriter`: `jw_new`/`jw_new_pretty`/`jw_begin_*`/`jw_end_*`/`jw_key`/`jw_str`/`jw_int`/`jw_bool`/`jw_null`/`jw_raw_num`/`jw_finish`/`jw_last_err`。
- `std.db`: `db_params_*`/`db_encode_params`/`db_decode_row`、`db_open_mem`/`db_exec`/`db_query`/`db_row_*`/`db_begin`/`db_commit`/`db_rollback`/`db_close`。

## 4. 验收标准

- `AC-1`: `std.tar`（USTAR + `.tar.gz` + 路径穿越拒绝）与 `std.zipwrite`（Stored + Deflated 压缩率验证并与 `std.archive` 往返）在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-2`: `std.binenc`（Base32/Base64URL/CBOR/MessagePack）与 `std.jsonwriter`（紧凑/缩进 + 状态机错误拒绝 + `std.jsonstream` 往返）在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-3`: `std.db`（DDL/参数化 CRUD/ORDER BY/LIMIT/主键冲突 `DB_ERR_CONSTRAINT`/事务 `COMMIT`/`ROLLBACK` 与线编码往返）在 AV、AC PE（`<= 512 KiB`、零 OS DLL）与 A2R 三端通过。
- `AC-4`: `stdlib_matrix_audit_1235` 全绿，`ace-core stdlib::tests` 全绿，`gen_ace_stdlib_api_docs.py --check` exit 0。
- `AC-5`: `cargo t ace-stdlib` 全绿，新增单测均 `<= 10.0s`。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1246/auto-lang`（分支 `plan-1246-dev`）及 `D:/autostack/plan-artifacts/plan-1246/`。
- [x] `T-02`: (`work`) 实现纯 Auto 模块 `tar.at` 与 `zipwrite.at` 并接入 `stdlib_assembled_files()` / `source-query`。
- [x] `T-03`: (`work`) 实现纯 Auto 模块 `binenc.at`、`jsonwriter.at` 与 `db.at` 并接入 `stdlib_assembled_files()` / `source-query`。
- [x] `T-04`: (`work`) 编写 `docs/specs/stdlib/design/ace-archive-binenc-db.md`，同步 `ace-six-backend-matrix.md` 并重生成 `ace-stdlib-api-reference.md`。
- [x] `T-05`: (`work`) 编写并跑通 `experimental/ace/crates/av/tests/cases/archive_binenc_db_1246.rs`（AV + AC PE + A2R）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1246` 并同步 Design 74 & Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1246` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1246` | `outcome: pass` | 5 模块（`std.tar`/`std.zipwrite`/`std.binenc`/`std.jsonwriter`/`std.db`）全部纯 Auto 零 OS 实现，AV / AC PE（全部 `<= 414,720 B < 512 KiB`，零 OS DLL） / A2R 三端 5/5 通过；`stdlib_matrix_audit_1235`（3/3）、`ace-core stdlib::tests`（4/4）、`gen_ace_stdlib_api_docs.py --check`、`cargo t ace-stdlib` 全绿。
- Spec hashes:
  - `docs/specs/stdlib/design/ace-archive-binenc-db.md`: `FA61C2CA53FF230AA5F623A16559127A0FB432CF8F72399622EDEB178AC1FED7`
  - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `1BA31F7BF827DA0CBAC7816BA5C8424B8EE900539A537E66613ABEE16CB7D91B`
  - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `63ABF21BC7C8340ED792CBF9204946FD787560CDFCF4BB537CF88B3C2B22BF2A`

## 7. 验证记录

- `python scripts/gen_ace_stdlib_api_docs.py --check`: exit 0 (`97910 bytes`)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance archive_binenc_db_1246 -- --nocapture --test-threads=1`: **5 passed, 0 failed** (`70.99s`):
  - `v01_tar_targz`: AV+AC(`pe_bytes=379392`)+A2R PASS (`12.628s`)
  - `v02_zipwrite`: AV+AC(`pe_bytes=414720`)+A2R PASS (`20.947s`)
  - `v03_binenc`: AV+AC(`pe_bytes=250880`)+A2R PASS (`8.346s`)
  - `v04_jsonwriter`: AV+AC(`pe_bytes=262144`)+A2R PASS (`10.537s`)
  - `v05_db`: AV+AC(`pe_bytes=359424`)+A2R PASS (`18.207s`)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`: **3 passed, 0 failed** (`9.32s`)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests`: **4 passed, 0 failed** (`0.36s`)
- `cargo t ace-stdlib`: PASS (`PASS: ace-stdlib`)
