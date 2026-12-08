---
id: 1302
title: "M2 P2: AV/C and AV/Rust L1 Practical APIs (Handle-Based & Bulk I/O)"
status: archived
created: 2026-12-08
owner: agent
branch: plan-1302-dev
worktree: D:/autostack/.wt/lang-1302/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - M2-stdlib-ffi-practicality
---

# PLAN-1302: M2 P2 — AV/C and AV/Rust L1 Practical APIs

## 1. Goal & Background

Following `PLAN-1300` (offline native FFI loader) and `PLAN-1301` (`sqlite` / `tls` convergence), core `AV/C` (`stdlib/ace/avc/`) and `AV/Rust` (`stdlib/ace/avrs/`) L1 modules (`fs`/`file`, `io`, `net`, `process`, `env`) still expose primarily single-byte / loopback / probe primitives.

`PLAN-1302` upgrades both `AV/C` and `AV/Rust` core L1 modules to practical, handle-based, bulk-I/O APIs with symmetric contracts across both providers, zero external crate dependencies in `avrs`, and 100% backwards compatibility with all existing symbols.

## 2. Acceptance Criteria

- **AC-1 (`AV/C` practical APIs)**:
  - `fs.{at,c.at}`: `avc_file_open`, `avc_file_write`, `avc_file_read_chunk`, `avc_file_read_buf_byte`, `avc_file_seek`, `avc_file_flush`, `avc_file_close`, `avc_file_rename`.
  - `io.{at,c.at}`: `avc_io_dir_count`.
  - `net.{at,c.at}`: `avc_net_tcp_listen`, `avc_net_tcp_local_port`, `avc_net_tcp_connect`, `avc_net_tcp_accept`, `avc_net_tcp_write`, `avc_net_tcp_read_chunk`, `avc_net_tcp_read_byte`, `avc_net_tcp_close`, `avc_net_tcp_listener_close`.
  - `process.{at,c.at}`: `avc_proc_cwd_byte`, `avc_proc_run_capture`, `avc_proc_capture_len`, `avc_proc_capture_byte`.
  - `env.{at,c.at}`: `avc_env_set`, `avc_env_remove`.
- **AC-2 (`AV/Rust` practical APIs, zero external crates)**:
  - `file.{at,rs.at}`: `avrs_file_open`, `avrs_file_write`, `avrs_file_read_chunk`, `avrs_file_read_buf_byte`, `avrs_file_seek`, `avrs_file_flush`, `avrs_file_close`, `avrs_file_rename`, `avrs_dir_mkdir`, `avrs_dir_rmdir`, `avrs_dir_is_dir`, `avrs_dir_count`.
  - `net.{at,rs.at}`: `avrs_net_tcp_listen`, `avrs_net_tcp_local_port`, `avrs_net_tcp_connect`, `avrs_net_tcp_accept`, `avrs_net_tcp_write`, `avrs_net_tcp_read_chunk`, `avrs_net_tcp_read_byte`, `avrs_net_tcp_close`, `avrs_net_tcp_listener_close`.
  - `process.{at,rs.at}`: `avrs_proc_run_capture`, `avrs_proc_capture_len`, `avrs_proc_capture_byte`.
  - `env.{at,rs.at}`: `env_get_byte`, `env_set`.
- **AC-3 (Backwards compatibility & zero-dep)**: All pre-existing `avc_*` and `avrs` symbols remain intact with identical semantics; `avrs` `provider_dep_specs` remains empty.
- **AC-4 (Tests & Docs)**: `avc_avrs_l1_practical_1302` (`p2_1302_v01`, `p2_1302_v02`), `avc_l1_full.case.ad`, `avrs_l1_full.case.ad`, `scripts/gen_ace_stdlib_api_docs.py`, `ace-six-backend-matrix.md`, and `ace-native-vs-ffi-audit.md` updated and passing.
- **AC-5 (Regression gates)**: `avc_1219`, `avrs_l1_1290`, `stdlib_autodown_ffi_1293`, `project_ffi_avc_avrs_1247`, `stdlib_matrix_audit_1235`, and `python scripts/gen_ace_stdlib_api_docs.py --check` all PASS.

## 3. Task Checklist

- [x] **T-01**: Allocate `PLAN-1302`, commit plan skeleton on `master`, create `D:/autostack/.wt/lang-1302/{auto-lang,auto-down}` and `D:/autostack/plan-artifacts/plan-1302/`.
- [x] **T-02**: Implement practical handle-based & bulk APIs in `stdlib/ace/avc/{fs,io,net,process,env}.{at,c.at}`.
- [x] **T-03**: Implement symmetric practical APIs in `stdlib/ace/avrs/{file,net,process,env}.{at,rs.at}` with zero external crates.
- [x] **T-04**: Add `avc_avrs_l1_practical_1302` conformance tests and expand `avc_l1_full.case.ad` / `avrs_l1_full.case.ad`.
- [x] **T-05**: Regenerate ACE stdlib API docs and update matrix/audit docs; run all verification gates.
- [x] **T-06**: Review, merge `--no-ff` to `master`, archive plan, clean artifacts and worktrees.

## 4. Verification & Review Record

- **Commits**: `846fa16119` on `plan-1302-dev`, merged `--no-ff` into `master`.
- **Verification Gates** (all exited 0 in `D:\autostack\.wt\lang-1302\auto-lang`):
  - `cargo build --manifest-path experimental/ace/Cargo.toml -p ace-sqlite-provider -p ace-tls-stream-provider` -> PASS
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_avrs_l1_practical_1302` -> 2 passed, 0 failed (`p2_1302_v01_avc_practical_file_tcp_proc_env`, `p2_1302_v02_avrs_practical_file_tcp_proc_env`)
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219` -> PASS
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avrs_l1_1290` -> PASS
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293` -> PASS
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance project_ffi_avc_avrs_1247` -> PASS
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235` -> 3 passed, 0 failed
  - `python scripts/gen_ace_stdlib_api_docs.py --check` -> OK (`143304 bytes`)
- **Review & Cleanup**:
  - Backwards compatibility preserved on all pre-existing `avc_*` and `avrs` symbols; `avrs` `provider_dep_specs` remains empty (zero external crates).
  - `D:/autostack/plan-artifacts/plan-1302/` deleted; `wt-guard.ps1` verified `clean` on both worktrees prior to removal.
