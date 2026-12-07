---
plan_id: PLAN-1285
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave11c-db-drivers-standalone-readiness
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/ace-domain-migration-readiness.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/pgwire
  - stdlib/avc-sqlite
touched_goals:
  - ace-m2-stdlib-wave11
affects:
  - stdlib/ace/asm/pgwire.at
  - stdlib/ace/avc/sqlite_c.at
  - stdlib/ace/avc/sqlite_c.c.at
  - crates/auto-lang-core/src/stdlib_assembly/loader.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave11c_db_standalone_1285.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/ace-domain-migration-readiness.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 1
total_steps: 7
---

# [PLAN-1285] Wave 11-C：真实数据库驱动与仓外独立发行就绪（`std.pgwire` / `avc/sqlite_c` / `loader.rs`）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 11-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13) 完成 Wave 11 收官：
1. `std.pgwire`（`stdlib/ace/asm/pgwire.at`，纯 Auto 零 OS 依赖，`128 → 129`）：PostgreSQL v3 协议编码/解析（`StartupMessage` 196608、SCRAM-SHA-256 `client-first`/`server-first`/`client-final` 基于 `std.crypto`/`std.base64` PBKDF2-HMAC-SHA256 与 HMAC-SHA256、`Query`/`Terminate`/`ReadyForQuery`/`CommandComplete`/`DataRow`/`ErrorResponse`）。
2. `stdlib/ace/avc/sqlite_c.{at,c.at}`：`AV/C` C-FFI SQLite/关系表引擎桥接（通过 `open_delivered_avc_session` 实编译真实 C DLL 并实跑 `open`/`exec`/`query_i32`/`close`）。
3. 仓外独立发行就绪（`crates/auto-lang-core/src/stdlib_assembly/loader.rs` + [ace-domain-migration-readiness.md §4](../specs/stdlib/design/ace-domain-migration-readiness.md#4-cte-cap-与发行接管阻塞v-04)）：在 `CARGO_MANIFEST_DIR` 之前优先检查可执行文件同级 `stdlib/auto`、为开发仓 `env!("CARGO_MANIFEST_DIR")` 回退提供 `AUTO_STDLIB_NO_DEV_FALLBACK` 门控并增加洁净 `SCRUB` 仓外 CWD 重定位单测，如实更新就绪合同状态。

## 1. 目标

1. `std.pgwire` 四位一体接线并通过 6 端同源实跑（`AV`/`AC PE <= 512 KiB`/`A2R`/`A2PY`/`A2C`/`A2TS`）。
2. `avc/sqlite_c` 通过 `ace-abi` 真实 C DLL 编译与执行验证。
3. `auto-lang-core` `stdlib_assembly::loader` 仓外重定位单测通过并更新 `ace-domain-migration-readiness.md §4`。

## 2. 验收标准

- `AC-1`: `wave11c_db_standalone_1285`（6 端 `std.pgwire`）、`ace-abi` `avc_1219` + `sqlite_c`、`auto-lang-core` `stdlib_assembly::loader` 仓外重定位单测全绿。
- `AC-2`: `gen_ace_stdlib_api_docs.py --check`、`ace-core stdlib::tests`、`stdlib_matrix_audit_1235`（`modules=129`）、`stdlib_1256_all_`（`84/84`）、`cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1285/auto-lang`（分支 `plan-1285-dev`）及 `D:/autostack/plan-artifacts/plan-1285/`。
- [x] `T-02`: (`work`) 编写 `stdlib/ace/asm/pgwire.at` 与 `stdlib/ace/avc/sqlite_c.{at,c.at}`。
- [x] `T-03`: (`work`) 接线 `stdlib.rs`、`source-query`、`ace-six-backend-matrix.md`、`stdlib_a2c_a2ts_1256.rs`，并运行 `gen_ace_stdlib_api_docs.py`。
- [x] `T-04`: (`work`) 改造 `crates/auto-lang-core/src/stdlib_assembly/loader.rs` 增加 `exe` 同级 `stdlib/auto` 优先与 `AUTO_STDLIB_NO_DEV_FALLBACK` 门控及仓外重定位单测，更新 `ace-domain-migration-readiness.md §4`。
- [x] `T-05`: (`work`) 编写 `wave11c_db_standalone_1285.rs` 并跑通全量验证门禁。
- [x] `T-06`: (`review`) 独立复审。
- [x] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1285`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1285`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1285` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review/merge` | 代码提交 `54973ea95e`（rebase 后 `--ff-only` 合入 `master`）：
  - `gen_ace_stdlib_api_docs.py --check`：OK（`134224 bytes`）。
  - `cargo test -p auto-lang-core stdlib_assembly::loader`：PASS。
  - `cargo test -p ace-core stdlib::tests`：4/4 PASS。
  - `cargo test -p ace-abi --test conformance avc_1219`：PASS（13 个 AV/C 模块含 `sqlite_c` 实编 Windows DLL 并实跑 `CREATE/INSERT/SELECT/CLOSE`）。
  - `wave11c_db_standalone_1285`：PASS（`wave11c_pgwire AC PE_BYTES=518144 <= 524288`，`AV`/`AC`/`A2R`/`A2PY`/`A2C`/`A2TS` 六端全绿，零 OS DLL）。
  - `stdlib_matrix_audit_1235`：3/3 PASS（`modules=129`）。
  - `stdlib_1256_all_`：PASS（`84/84` `stdlib_assembled_files`）。
  - `cargo t ace-stdlib`：PASS。
