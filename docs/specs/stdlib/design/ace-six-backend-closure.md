# ACE Six-Backend Stdlib Closure & Generic Spec Contracts

Status: **Implemented (PLAN-1247, Wave 7-C)**

## 1. Six-Backend Closure Matrix

Wave 5 through Wave 7 close the ACE standard library across all six target surfaces:

| Surface | Role | Gate / Verification |
|---|---|---|
| **AV** | Reference VM execution | `PackageAvTarget::cold` + `ExecLimits` |
| **AC PE** | Bare-metal Windows x86_64 PE | `MnDriver::build_collections_checked`, `<= 512 KiB`, zero OS DLLs (`ws2_32`/`advapi32`/`bcrypt` excluded) |
| **A2R** | Rust 2021 transpile + `rustc` | `RustTargetProvider::v1()` + `rustc --edition 2021` |
| **A2PY** | Python 3 transpile + CPython run | `PythonTargetProvider` + `ace_a2x_worker::pyrun` |
| **AV/C** | C ABI foreign provider (`use.c avc`) | 7 modules (`env`, `fs`, `io`, `net`, `process`, `rand`, `time`), Windows DLL & Linux musl ELF (`verify_linux_1219.py`) |
| **AV/Rust** | Rust ABI foreign provider (`use.rs avrs`) | 7 modules (`str`, `math`, `file`, `env`, `time`, `process`, `entropy`), Windows & Linux musl ELF |

## 2. Opt-In Project-Level `use.rs` / `use.c` Contract

By default, multi-module package compilation (`compile_assembled_aggregates_inputs`) **rejects** `use.rs` / `use.c` with diagnostic code `source.use-rs.surface`, preserving the pure-Auto package boundary.

When a host explicitly admits an `AdmittedForeign` provider (`compile_assembled_aggregates_inputs_with_foreign` -> `bind_packages_assembled_aggregates_with_foreign` -> `resolve_aggregates_with_foreign` -> `verify_foreign_closures`):
1. Multi-module packages (`app::main`, helper modules, and `std.*` aggregates such as `std.text`, `std.ffi_frame`) can declare `use.rs <provider>` or `use.c <provider>`.
2. The provider name and family (`rust/` vs `c/`) must match the admitted `AdmittedForeign` manifest (`source.use-rs.provider` on mismatch).
3. At most one foreign provider is permitted per package (`source.use-rs.duplicate` on conflict).
4. Foreign callees declared in `AdmittedForeign` pass through unmangled only inside modules that explicitly declare `use.rs`/`use.c`.

## 3. Seven Standard `spec` Contracts & `std.specs`

### 3.1 Generic `spec` Layer (`CompileLane::Instances`)

Seven canonical capability contracts compile and monomorphize via `spec ... { ... }`, `type ... as ...`, and `<T has ...>` under `CompileLane::Instances` (`INSTANCES_CAPABILITY`):

1. `ByteReader`: `fn read_byte() int`, `fn remaining() int`
2. `ByteWriter`: `fn write_byte(b int) int`, `fn written_len() int`
3. `ByteSeek`: `fn seek(offset int, whence int) int`, `fn cursor_pos() int`
4. `ByteStream`: `fn stream_step(max_bytes int) int`
5. `Container`: `fn len() int`, `fn is_empty() bool`
6. `KeyValue`: `fn has_key(key_id int) bool`, `fn get_val(key_id int, fallback int) int`
7. `StorageBackend`: `fn get_entry(slot int) int`, `fn put_entry(slot int, val int) int`

Negative controls:
- Passing a type without `as <Spec>` to `<T has <Spec>>` fails with `source.instances-bound`.
- Declaring `type ... as <Spec>` without implementing a required method fails with a diagnostic naming the missing method.

### 3.2 Concrete Pure-Auto Package Adapter Module (`std.specs`)

For multi-module package graphs (`PackagesFace::AggregatesCt`, covering AV, AC PE, A2R, and A2PY), `stdlib/ace/asm/specs.at` provides zero-OS handle-based adapters:
- `MemByteReader` (`mem_reader_new`, `mem_reader_len`, `mem_reader_pos`, `mem_reader_remaining`, `mem_reader_peek`, `mem_reader_read_byte`, `mem_reader_seek`, `mem_reader_read_n`)
- `MemByteWriter` (`mem_writer_new`, `mem_writer_write_byte`, `mem_writer_write_bytes`, `mem_writer_len`, `mem_writer_byte_at`, `mem_writer_clear`)
- `stream_copy_mem`
- `IntSeqBox` (`int_seq_new`, `int_seq_len`, `int_seq_is_empty`, `int_seq_push`, `int_seq_get`, `int_seq_clear`)
- `StrIntKvBox` (`kv_box_new`, `kv_box_len`, `kv_box_has`, `kv_box_get`, `kv_box_set`, `kv_box_remove`)
