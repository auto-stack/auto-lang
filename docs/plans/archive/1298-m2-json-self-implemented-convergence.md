---
plan_id: PLAN-1298
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-json-self-implemented-convergence
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ace-m2-stdlib-json-self-implemented

affects:
  - stdlib/ace/avrs/json.at
  - stdlib/ace/avrs/json.rs.at
  - crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad
  - experimental/ace/crates/abi/tests/cases/stdlib_autodown_ffi_1293.rs
  - experimental/ace/crates/abi/tests/cases/avrs_stdlib_1114.rs
  - docs/specs/stdlib/design/av-rust-provider-coverage.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/ace-native-vs-ffi-audit.md
current_step: 5
total_steps: 5
---

# [PLAN-1298] Plan A：AV/Rust 标准库 JSON 统一收口自研（零外部 crate 依赖）

## 变更摘要

围绕 [标准库原生 FFI 依赖分发与本地加载架构](../design/stdlib/stdlib-native-ffi-distribution.md) §1/§5（Plan A）：
1. 将 `stdlib/ace/avrs/json.rs.at` 从 `// auto-ffi dep serde_json =1.0.151` 改写为**零外部依赖的纯 Rust RFC 8259 递归下降解析器**，保持 `json_is_valid` / `json_sum_ints` 公共签名、符号名与错误哨兵（`-1`）完全不变。
2. 将 `json` 纳入 `crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad` 的零外部依赖 `avrs` 实跑集（22→23 模块），并在 `stdlib_autodown_ffi_1293` 与 `avrs_stdlib_1114` 中机械断言 `provider_dep_specs(&json_rs_src)` 为空。
3. 保留 `experimental/ace/crates/abi/rustside/f0_json.rs`（`f0_t15` / `f0_t16_mix07`）独立证明 `// auto-ffi dep serde_json =1.0.151` 外库机制，不因标准库收口破坏外库构建回归覆盖。

## 目标

标准库全面剥离对 `serde_json` 外部 crate 的依赖，`stdlib/ace/avrs/json.rs.at` 走快速 `rustc` 零依赖链路，且完整通过 RFC 8259 严格语法与边界用例。

## 验收标准

- `AC-1`: `stdlib/ace/avrs/json.rs.at` 不含 `// auto-ffi dep`，`provider_dep_specs` 返回空；`json.at` 公共签名保持不变。
- `AC-2`: `avrs_stdlib_1114`（含前导零/尾逗号/代理对/重复键/非对象根边界）与 `f0_t15` 全绿。
- `AC-3`: `stdlib_autodown_ffi_1293`（20 AV/C + 23 零依赖 AV/Rust 实跑 + `tls`）与 `wave13b_avrs_l1_1290` 全绿。
- `AC-4`: `cargo t ace-stdlib-full` 与 `python scripts/gen_ace_stdlib_api_docs.py --check` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 分配 `PLAN-1298`，提交 `.next-id` 与计划骨架，创建 `D:/autostack/.wt/lang-1298/auto-lang`（`plan-1298-dev`）及 `D:/autostack/plan-artifacts/plan-1298/`。
- [x] `T-02`: (`work`) 更新 `stdlib/ace/avrs/json.at` 与 `stdlib/ace/avrs/json.rs.at` 为零外部依赖纯 Rust RFC 8259 自研实现。
- [x] `T-03`: (`work`) 更新 `avrs_l1_full.case.ad`、`stdlib_autodown_ffi_1293.rs`、`avrs_stdlib_1114.rs`。
- [x] `T-04`: (`work`) 运行 `avrs_stdlib_1114`、`stdlib_autodown_ffi_1293`、`wave13b_avrs_l1_1290`、`f0_t15`、`ace-stdlib-full`（nextest）与 `gen_ace_stdlib_api_docs.py --check`。
- [x] `T-05`: (`review`+`merge`) 独立复审、合并回 `master`、同步文档账本、归档 `PLAN-1298` 并清理 worktree/artifacts。

## §7 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avrs_stdlib_1114`：PASS（含 `provider_dep_specs(&json_rs).is_empty()`、前导零 `01`、尾逗号 `[1,]`、UTF-16 代理对与孤立代理、重复键覆盖、非对象根 `-1`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293`：PASS（`AV/C` 20 模块 + `AV/Rust` 23 零依赖模块实跑 + `tls` + `json` 零依赖断言）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance wave13b_avrs_l1_1290`：PASS（24 模块清单保持）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance f0_t15`：PASS（3 passed，确认 `serde_json` 外库机制回归样例不受影响）。
- `python scripts/gen_ace_stdlib_api_docs.py --check`：exit 0（`137689 bytes`）。
- `cargo nextest run -p ace-stdlib-conformance -p ace-av -p ace-abi --test conformance --config-file ../../.config/nextest-full.toml -E "((package(ace-stdlib-conformance)) or (package(ace-av) and (test(/stdlib_autodown_/) or test(/stdlib_matrix_audit_1235/))) or (package(ace-abi) and (test(/avc_1219/) or test(/wave13/) or test(/stdlib_autodown_ffi_1293/)))) and not test(/(^|::)performance::/)"`：15 passed, 2463 skipped（986.144s，含 `stdlib_autodown_1286_run_universal_corpus` 84/84 纯 Auto 六端实跑）。
- `avrs_tls_1123`：本机 `target/debug/avrs-stdlib` 无预构建 closure（`prepared.missing`），属独立 `prepare-avrs-tls` 车道。

## §9 复审记录与清理核对

- **复审**：diff 仅涉及 5 个目标源码/测试文件（+416/-42 行），零临时 workaround、零新增编译告警、`AC-1..AC-4` 全部满足。
- **清理**：合并回 `master` 后删除 `D:/autostack/plan-artifacts/plan-1298/`，对 `.wt/lang-1298-win` 与 `.wt/lang-1298` 执行 `wt-guard.ps1`（均 `clean`）后移除 worktree、分支 `plan-1298-dev` 与空组目录。
