---
id: 1305
title: "FFI-1C: Owned Str & Raw Binary Bytes Direct Pass/Return + avc/avrs Dogfooding"
status: archived
created: 2026-12-08
owner: agent
branch: plan-1305-dev
worktree: D:/autostack/.wt/lang-1305/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-1C
---

# PLAN-1305: FFI-1C — Owned `Str` & Raw Binary `Bytes`/`List<u8>` Direct Pass/Return + `avc`/`avrs` Dogfooding

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-02`), `use.c` / `use.rs` cannot yet return owned `Str` or raw binary `List<u8>`/`Bytes` directly across the FFI boundary or pass raw non-UTF-8 byte slices containing `0x00`/`0xFF`/`0xFE`, forcing stdlib providers (`avc`/`avrs`) to rely on stateful internal chunk buffers and single-byte readers.

`PLAN-1305` (`FFI-1C`) introduces a zero-leak `AceOwnedBuf` FFI transfer ABI and `ResKind::ViewBytes` (`&[u8]` / `List<u8>`) + `ResOut::{OwnedStr, OwnedBytes}` across `foreign-contract`, `core`, `av-core`, `text-runtime`, `collections-runtime`, `native` (Cranelift), `auto-bindgen`, and additive ergonomic dogfooding on `stdlib/ace/{avc,avrs}`.

## 2. Acceptance Criteria

- **AC-1 (`foreign-contract` & `core`)**: `ResKind::ViewBytes`, `ResOut::{OwnedStr, OwnedBytes}`, `SourceResultKind::{OwnedStr, OwnedBytes}`, and opt-in `ResourceSig::owned_bytes` added while keeping 937 `LaneKind` frozen and legacy manifests byte-identical. `core` (`foreign_resources.rs`, `typecheck.rs`, `adapter.rs`) admits `ViewBytes` (`List<u8>`), `OwnedStr` (`Str`), `OwnedBytes` (`List<u8>`), and passing owned `Str` seamlessly to `ViewText` (`str`) parameters.
- **AC-2 (`AV` Zero-Leak Dynamic Dispatch)**: `foreign_exec::dispatch_dynamic` & `av.rs` support `ViewBytes` (raw binary, allowing `\0` and non-UTF-8 bytes, budget-checked) and `OwnedStr`/`OwnedBytes` via trailing `AceOwnedBuf*` out-pointer with RAII `drop_fn` guaranteed to run on EVERY exit path (success, fallible status, budget/null failure, invalid UTF-8 `"foreign.utf8"` rejection), leaving host & provider counters balanced (0 leaks, `arena.live() == 0`).
- **AC-3 (`AC` Cranelift Native Parity)**: `text-runtime` (`ace_foreign_owned_str_adopt`, `ace_foreign_owned_buf_drop`), `collections-runtime` (`ace_foreign_bytes_from_list`, `ace_foreign_bytes_release`, `ace_foreign_owned_bytes_adopt`), `foreign_lower.rs`, and `lower.rs` lower `ViewBytes`/`OwnedStr`/`OwnedBytes` into real Windows x64 PE executables with 0-leak buffer lifecycle.
- **AC-4 (`auto-bindgen` & `avc`/`avrs` Dogfooding)**: `c_import.rs` and `rust_import.rs` import `ViewBytes` (`const ace_byte_t*, uint64_t` / `&[u8]`) and `OwnedStr`/`OwnedBytes` (`AceOwnedBuf*` / `String`/`Vec<u8>`/`Option<String>`/`Option<Vec<u8>>`). `stdlib/ace/avc/fs` and `stdlib/ace/avrs/file` add 2-arg `rename2`, `read_str -> Str`, `write_bytes`, and `read_bytes -> List<u8>` without breaking any legacy `PLAN-1302` symbol.
- **AC-5 (Conformance & Regression Gates)**: `ffi_1c_owned_str_bytes_1305` (V-01 AV/C, V-02 AV/Rust, V-03 AC native PE, V-04 `avc`/`avrs` dogfooding) plus `auto-bindgen`, `ace-foreign-contract`, `ace-av-core foreign_exec`, `ffi_1a`, `ffi_1b`, `avc_avrs_l1_practical_1302`, `c_import`, `rust_f0`, `source_resources`, `stdlib_autodown_ffi_1293` all PASS.

## 3. Task Checklist

- [x] **T-01**: Allocate `PLAN-1305` on `master` and create worktree group `D:/autostack/.wt/lang-1305/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1305/`.
- [x] **T-02**: Extend `foreign-contract` and `core` (`foreign_resources`, `resolve`, `decl_env`, `typecheck`, `adapter`, `verify`).
- [x] **T-03**: Implement `AV` `ViewBytes` / `OwnedStr` / `OwnedBytes` in `av-core` (`mir_verify`, `foreign_exec`, `av`) and `av` (`foreign_source`).
- [x] **T-04**: Implement `AC` native helpers & lowering in `text-runtime`, `collections-runtime`, `native` (`foreign_lower`, `lower`, `emit`).
- [x] **T-05**: Update `auto-bindgen` (`c_import`, `rust_import`), downstream exhaustive matches, and `stdlib/ace/{avc,avrs}` dogfooding.
- [x] **T-06**: Add `ffi_1c_owned_str_bytes_1305.rs`, update audit/roadmap docs, verify all gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

Executed post-edit in worktree `D:/autostack/.wt/lang-1305/auto-lang` (`plan-1305-dev` commit `538a1944e3`):

- `cargo test -q --offline -p auto-bindgen` (followed by `git checkout -- Cargo.lock`) -> **22 passed, 0 failed** (covers `imports_owned_str_bytes_rust_and_c_and_preserves_legacy_flags`).
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract` -> **57 unit + 3 conformance = 60 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-core foreign_resources` -> **5 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-av-core foreign_exec` -> **17 passed, 0 failed** (covers `ffi_1c_owned_str_bytes_zero_leak_and_utf8_reject` including `arena.live() == 0` & drop-on-rejection).
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1c_owned_str_bytes_1305` -> **3 passed, 0 failed** (`v01_and_v03_c_owned_str_bytes_av_and_native_pe`, `v02_av_rust_owned_str_and_bytes`, `v04_avc_and_avrs_dogfooding_fs_ops`; covers `AV/C` `total_allocs == 5 == total_drops` with invalid UTF-8 `"foreign.utf8"` negative drop, `AV/Rust`, `AC` Cranelift Win64 PE exiting `1305`, and `avc`/`avrs` dogfooding).
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b_wide_scalars_1304` -> **2 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303` -> **2 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_avrs_l1_practical_1302` -> **2 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219` -> **3 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance c_import` -> **4 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0` -> **8 passed, 0 failed**.
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293` -> **1 passed, 0 failed** (after `cargo build -q -p ace-sqlite-provider -p ace-tls-stream-provider`).
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test source_resources -- --test-threads=1` -> **64/65 passed**; `source_foreign::source_crt_compile_uses_the_shared_capture_budget_and_releases_it_after_real_execution` fails in-process when an earlier test populates the process-wide SDK-query cache (`allocations: 2` vs `4`) and passes **1 passed, 0 failed** when run isolated (`-- --exact source_foreign::source_crt_compile_uses_the_shared_capture_budget_and_releases_it_after_real_execution`).

## §9 复审记录 (Independent Review Record)

- **Checklist & AC Audit**: AC-1..AC-5 all verified directly against committed diff and test outputs; `G-02` and `FFI-1C` marked complete in [ffi-capability-gap-audit.md](../specs/auto-abi/ffi-capability-gap-audit.md) and [ace-ffi-completion-roadmap.md](../design/strategy/ace-ffi-completion-roadmap.md).
- **Compatibility & Cleanliness**: 937 `LaneKind` untouched; legacy `ResourceSig::owned_bytes` defaults to `false` and skips serialization when false; `rust_import::generate_shim` emits `AceOwnedBuf` / `__f0_bytes` conditionally so legacy shim digests are preserved byte-for-byte; all 14 legacy `avc/fs` and `avrs/file` symbols remain intact alongside the 4 additive FFI-1C APIs. Zero leaks (`g_allocs == g_drops` across normal, fallible trap, and invalid UTF-8 paths). No workarounds or stray files left in repo or `D:/autostack/plan-artifacts/plan-1305/` (removed on merge).
- **Verdict**: `PASS` (reviewed & archived after merge to `master`).
