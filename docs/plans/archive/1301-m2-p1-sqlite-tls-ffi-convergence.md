---
plan_id: PLAN-1301
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: m2-p1-sqlite-tls-ffi-convergence
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components:
  - stdlib/sys-sqlite
  - stdlib/avc-tls
  - stdlib/avrs-sqlite
touched_goals:
  - ace-m2-stdlib-native-ffi-distribution
  - ace-m2-stdlib-ffi-convergence

affects:
  - stdlib/ace/sys/sysplat_sqlite.at
  - stdlib/ace/sys/sqlite.at
  - stdlib/ace/avc/sqlite_c.at
  - stdlib/ace/avc/sqlite_c.c.at
  - stdlib/ace/avc/tls.at
  - stdlib/ace/avc/tls.c.at
  - stdlib/ace/avrs/sqlite.at
  - stdlib/ace/avrs/sqlite.rs.at
  - experimental/ace/crates/core/src/source/platform_io.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/core/src/source/packages.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av-core/src/platform_io.rs
  - experimental/ace/crates/av-core/src/mir_verify/mod.rs
  - experimental/ace/crates/collections-runtime/src/lib.rs
  - experimental/ace/crates/collections-runtime/src/pio_sqlite.rs
  - experimental/ace/crates/collections-runtime/src/pio_linux_sysx.rs
  - experimental/ace/crates/native/src/platform_io.rs
  - experimental/ace/crates/native/src/closures_driver.rs
  - experimental/ace/crates/a2x-rust/src/**
  - experimental/ace/crates/a2x-python/src/**
  - experimental/ace/crates/av/tests/**
  - experimental/ace/crates/abi/tests/**
  - crates/auto-lang/test/cases/stdlib/ffi/**
current_step: 6
total_steps: 6
---

# [PLAN-1301] P1：统一外部 FFI 能力闭环（`std.sqlite` 四端打通与 `AV/C`、`AV/Rust` SQLite/TLS 收口）

## 变更摘要

在 [PLAN-1300](archive/1300-m2-stdlib-native-ffi-offline-loader.md) 交付 `ace-stdlib-native` 与 `ace_std_sqlite` 基础上完成 P1 收口：
1. 新增 `CAP_SQLITE = "platform.sqlite"`、15 个 `platform.sqlite.*` 平台操作与按需 opt-in 集合 `stdlib_sqlite_files()`（`std.sysplat_sqlite` + `std.sqlite`），贯通 `AV`、`AC`、`A2R`、`A2PY` 四端；运行时零配置经 `stdlib-native`（同级清单 / `AUTO_STDLIB_NATIVE_DIR` / 四级缓存）加载真实 `ace_std_sqlite.dll`（`A2PY` 接入 Python `sqlite3`）。
2. 收口 `stdlib/ace/avc/sqlite_c`：删除 141 行 C11 内存表原型，改为通过 `stdlib-native` 加载真实 `ace_std_sqlite.dll` 的多句柄参数化 C-ABI（同时兼容既有 `avc_sqlite_open`/`exec`/`query_i32`/`close`）。
3. 新增 `stdlib/ace/avc/tls`（`AV/C` 20 → 21 模块，共享 `ace_tls_stream_provider.dll`）与 `stdlib/ace/avrs/sqlite`（`AV/Rust` 24 → 25 模块，零外部 crate 依赖加载 `ace_std_sqlite.dll`），同步更新 `avc_1219`、`avrs_l1_1290`、`stdlib_autodown_ffi_1293`、`sqlite_1301`、`stdlib_matrix_audit_1235` 与 API/矩阵文档。

## 验收标准

- `AC-1`: `std.sqlite` 在 `AV`、`AC`、`A2R`、`A2PY` 四端支持多连接句柄隔离、`bind_int`/`bind_text`/`bind_null` 参数化绑定、多行游标与 `sqlite_column_text`、事务回滚/提交、文件持久化，以及无 Provider 返回 `-99` 与无 `CAP_SQLITE` 授权拒绝 `host.unauthorized`。
- `AC-2`: `AC` 独立可执行产物支持 `stage_for_app_output` 后的同级零环境变量运行，`stdlib_matrix_audit_1235` 裸机 `PE <= 512 KiB` 与零额外 OS DLL 门禁不退化。
- `AC-3`: `avc/sqlite_c` 彻底替换假内存表为真实 `ace_std_sqlite.dll`；`avc/tls`（21 模块）与 `avrs/sqlite`（25 模块、零外部 crate 依赖）在 `avc_1219`、`avrs_l1_1290`、`stdlib_autodown_ffi_1293` 全绿。
- `AC-4`: `python scripts/gen_ace_stdlib_api_docs.py --check` 零漂移通过，`ace-six-backend-matrix.md` 与 `ace-native-vs-ffi-audit.md` 同步更新。
- `AC-5`: 既有回归（`db_975`、`https_scraper_1218`、`a2x-rust`、`a2x-python`）全绿。

## 执行步骤

- [x] `T-01`: (`work`) 分配 `PLAN-1301`，提交 `.next-id` 与计划骨架，创建 Windows 原生 worktree `D:/autostack/.wt/lang-1301/` 与 `D:/autostack/plan-artifacts/plan-1301/`。
- [x] `T-02`: (`work`) 实现 `CAP_SQLITE`、15 个 `platform.sqlite.*` op、`std.sysplat_sqlite`/`std.sqlite` 与 `AV`/`AC`/`A2R`/`A2PY` 四端接线。
- [x] `T-03`: (`work`) 收口 `avc/sqlite_c`、新增 `avc/tls` 与 `avrs/sqlite`，同步更新 FFI 用例与 AutoDown 语料。
- [x] `T-04`: (`work`) 新增四端 `sqlite_1301` 一致性测试，更新 `stdlib_matrix_audit_1235` 与 API/设计矩阵文档。
- [x] `T-05`: (`work`) 跑通全量编译与一致性验证门禁。
- [x] `T-06`: (`review`+`merge`) 独立复审、合并回 `master`、归档 `PLAN-1301` 并清理 worktree/artifacts。

## §7 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib`：`6 passed; 0 failed`（0.31s，172/172 `PLATFORM_SOURCE_OPS` 齐平）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-python --lib`：`5 passed; 0 failed`（0.01s，172/172 `PLATFORM_SOURCE_OPS` 齐平）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance sqlite_1301`：`3 passed; 0 failed`（3.99s，覆盖 `AV`、`AC PE` 零环境变量 `AppSibling` / `AUTO_STDLIB_NATIVE_DIR`、`A2R`、`A2PY`，含多连接隔离、参数化绑定防注入、`BEGIN`/`ROLLBACK`/`COMMIT`、持久化与 `-99` / `host.unauthorized` 负控）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235`：`3 passed; 0 failed`（2.11s，全量矩阵对齐与裸机 `PE <= 512 KiB` 零额外 DLL）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance https_scraper_1218`：`5 passed; 0 failed`（5.87s）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219`：`3 passed; 0 failed`（1.00s，21 模块含真实 `sqlite_c` 与 `tls`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avrs_l1_1290`：`2 passed; 0 failed`（1.19s，25 模块含零外部依赖 `sqlite`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293`：`1 passed; 0 failed`（1.83s，`AV/C` 21/21 + `AV/Rust` 24 零依赖模块实跑 + `tls` 共 25/25 校验）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance db_975`：`4 passed; 0 failed`（7.76s，`pio_sqlite_*` 底层 callee 命名消除与旧 `stdlib/ace/std/sqlite.at` 的绑定冲突）。
- `python scripts/gen_ace_stdlib_api_docs.py --check`：`OK: docs/specs/stdlib/reference/ace-stdlib-api-reference.md is up to date (141501 bytes)`。

## §9 复审与收尾记录

- **独立复审结论**：`AC-1`..`AC-5` 全部满足；`pio_sqlite_*` 底层原语命名与 `std.sqlite` 公共 API 隔离，不干扰旧 `use.c p967_sqlite`；`ALLOWED_ORDINARY_SYSX_DL_KERNEL32_IMPORTS` 补充 `LoadLibraryW` 仅限 sysx/dl/sqlite 通道，不影响裸机 PE 审计。
- **合并与清理**：`plan-1301-dev`（`f05cea5b81`）已 `--no-ff` 合入 `master`，计划归档至 `docs/plans/archive/1301-m2-p1-sqlite-tls-ffi-convergence.md`；`D:/autostack/plan-artifacts/plan-1301/` 与 `D:/autostack/.wt/lang-1301/` 经 `wt-guard.ps1` 验证 `clean` 后移除。
