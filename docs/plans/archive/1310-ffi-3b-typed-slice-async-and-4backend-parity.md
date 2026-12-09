---
id: 1310
title: "FFI-3B: Typed Slice Views, Controlled Ptr<T>, Async FFI Completion, and 4-Backend Parity"
status: archived
created: 2026-12-09
owner: agent
branch: plan-1310-ffi-3b
worktree: D:/autostack/.wt/lang-1310/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-3B
---

# PLAN-1310: FFI-3B — Typed Slice Views (`&[T]`/`&mut [T]`), Controlled `Ptr<T>`, Async FFI Completion, and 4-Backend Parity

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gaps `G-09`, `G-10`), `PLAN-1310` (`FFI-3B`) completes the final phase of the ACE FFI completion roadmap:
1. **`G-09` Typed Slice Views & Controlled `Ptr<T>`**: Add `SliceElem`, `ResKind::TypedSlice { elem, role }` (2-word `(ptr, elem_len)` ABI over scalars & flat `#[repr(C)]` records with error-branch rollback on `&mut [T]`), and `ResKind::RawPtr { elem, mutable }` (gated by `UNSAFE_RAW_PTR_CAP`).
2. **`G-10` Async FFI (`CompletionPorts` <-> `async`/`await` + `CancelScope`)**: Add `ASYNC_FFI_CAP = "foreign.async"` and `ResourceSig::async_completion` bridging OS worker completion callbacks to `CompletionPorts` (AV) and `SRWLOCK`/`CONDITION_VARIABLE` port slots (AC `collections-runtime`), with clean cancellation (`Registered -> Cancelled -> Released -> LateDropped`, UAF-safe) and deadline bounds.
3. **`G-10` 4-Backend Uniform Parity (`AV`/`AC`/`A2R`/`A2C`)**: Extend `auto-bindgen` (`c_import`, `c_auto_import`, `rust_import`), `ace-a2x-rust`, and `ace-a2x-c` for wide scalars, `ViewBytes`, `TypedSlice`, `RawPtr`, `RecVal`/`RecPtr`/`CEnum`, `TypedHandle`, and owned `Str`/`Bytes`, verified by an end-to-end 4-backend same-source conformance suite (`ffi_3b_slice_async_parity_1310`).

## 2. Acceptance Criteria

- **AC-1 (`ace-foreign-contract`)**: `ASYNC_FFI_CAP`, `SliceElem`, `ResKind::TypedSlice`, `ResKind::RawPtr`, `ResourceSig::typed_slices`, and `ResourceSig::async_completion` validate cleanly across all callers.
- **AC-2 (`ace-core` / `mir_verify` / `ace-av`)**: Foreign declarations project `TypedSlice` (`List<T>`), `RawPtr` (`u64` + `UNSAFE_RAW_PTR_CAP`), and `async_completion` (`ASYNC_FFI_CAP`).
- **AC-3 (`AV` & `AC` Runtimes)**: Zero-copy/contiguous element marshaling + error rollback for `&[T]`/`&mut [T]` (`f32`, `i32`, `repr(C)` structs), controlled `RawPtr`, and UAF-free OS-thread async completion + cancellation across both `AV` and `AC` Win64 PE.
- **AC-4 (`auto-bindgen`, `A2R`, `A2C`)**: C & Rust importers recognize typed slices, raw ptrs, and `async=true`; `A2R` (`rustc`) and `A2C` (`cl.exe`) execute shared foreign programs matching `AV`/`AC` identically.
- **AC-5 (End-to-End Parity & Gates)**: `ffi_3b_slice_async_parity_1310` (`v01..v05`) and all 17 sequential regression gates pass with 0 failures and 0 new warnings.

## 3. Task Checklist

- [✅] **T-01**: Provision `PLAN-1310`, worktree group `D:/autostack/.wt/lang-1310/{auto-lang,auto-down}`, and `D:/autostack/plan-artifacts/plan-1310/`.
- [✅] **T-02**: Extend `ace-foreign-contract` (`ASYNC_FFI_CAP`, `SliceElem`, `ResKind::TypedSlice`, `ResKind::RawPtr`, `typed_slices`, `async_completion`).
- [✅] **T-03**: Wire `TypedSlice`, `RawPtr`, and `async_completion` in `ace-core`, `ace-av-core::mir_verify`, `ace-av`, and `ace-native::foreign_lower`.
- [✅] **T-04**: Implement `AV` runtime support (`foreign_exec.rs` + `av.rs`) for `TypedSlice`, `RawPtr`, and `AsyncPortWaiter` (`CompletionPorts` + cancel/late-drop).
- [✅] **T-05**: Implement `AC` runtime (`collections-runtime` slice/async port primitives + `ace-native` lowering).
- [✅] **T-06**: Extend `auto-bindgen`, `ace-a2x-rust`, and `ace-a2x-c` for 4-backend FFI parity.
- [✅] **T-07**: Add `ffi_3b_slice_async_parity_1310.rs` (`v01..v05`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [✅] **T-08**: Run all 17 verification gates sequentially, audit, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

Executed sequentially (`--offline`, 1 `cargo` invocation at a time) on final merged worktree commit `f1ca31f4fd` (merged onto `master` as `6c0d745f24`):

| # | Command | Result |
|---|---------|--------|
| 1 | `cargo test -q --offline --manifest-path Cargo.toml -p auto-bindgen` | **45 passed; 0 failed** |
| 2 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract` | **68 passed (65 lib + 3 integration); 0 failed** |
| 3 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-core foreign_resources` | **8 passed; 0 failed** |
| 4 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-av-core --lib` | **131 passed; 0 failed** |
| 5 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-native --lib` | **34 passed; 0 failed** |
| 6 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust` | **165 passed; 0 failed; 8 ignored** |
| 7 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-a2x-c` | **14 passed (11 lib + 3 integration); 0 failed** |
| 8 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_3b_slice_async_parity_1310 -- --test-threads=1` | **5 passed; 0 failed** (`v01..v05`, AV/AC/A2R/A2C 4-backend parity = `116`) |
| 9 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_3a_general_callback_1309` | **5 passed; 0 failed** |
| 10 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2c_auto_bindgen_1308` | **4 passed; 0 failed** |
| 11 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2b_typed_handle_raii_result_1307` | **5 passed; 0 failed** |
| 12 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2a_repr_c_struct_enum_1306` | **4 passed; 0 failed** |
| 13 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1c_owned_str_bytes_1305` | **3 passed; 0 failed** |
| 14 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b_wide_scalars_1304` | **2 passed; 0 failed** |
| 15 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303` | **2 passed; 0 failed** |
| 16 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance f0_async` | **2 passed; 0 failed** |
| 17 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance f0_axr` | **2 passed; 0 failed** |
| 18 | `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_event_ports --test p1007_foreign_views --test p1007_event_provider_threads` | **30 passed (18 + 5 + 7); 0 failed** |

## §9 复审记录 (Independent Review Record)

- **Checklist & Acceptance Criteria**: All AC-1..AC-5 and T-01..T-08 verified against implementation and observed test runs. `G-09` (`TypedSlice` + `RawPtr`) and `G-10` (`async_completion` + 4-backend uniform parity across AV/AC/A2R/A2C) are closed in `docs/specs/auto-abi/ffi-capability-gap-audit.md` and `docs/design/strategy/ace-ffi-completion-roadmap.md`.
- **Race/Edge-Case Fixes Caught During Verification**:
  - `av-core/src/foreign_exec.rs` (`async_done_trampoline`): holds `entry.waiter.result.lock()` across `entry.ports.complete` and result write to prevent fast completion from racing `!ports.is_pending(port)`.
  - `av-core/src/callback_bridge.rs` (`RegistryState::pool_sessions`): records `pool_sessions[pi]` so revoked pool trampolines attribute late rejections to the owning session instead of global `next_back()` during parallel test execution.
  - `crates/auto-bindgen/src/c_auto_import.rs`: checks `generate_cstr_shims` before `TypedSlicePair`, excludes 1-byte C `char` from 4-byte `SliceElem::Char`, and casts `len` to exact `len_c_ty` (`int`/`unsigned int`/`size_t`) for zero `/WX` C4244 warnings on unmodified `sqlite3.h`.
  - `a2x-c/src/{foreign.rs, seed_coll.rs, coll_table.rs, lower_coll.rs}`: admits `HirDomain::Closures` and `I8`/`U8`/`U32`/`U64`/`F32`/`Char` in `SeedCollTy` for A2C collections parity.
- **Health & Hygiene**: Diff scanned for stray `eprintln!`/`dbg!`/`todo!`/`unimplemented!` (0 hits), zero new compiler warnings in modified files, `PLAN-1007` merge conflicts resolved cleanly (`03861a6482` + `f1ca31f4fd`). `D:/autostack/plan-artifacts/plan-1310/` deleted and worktree group verified `clean` before removal.
