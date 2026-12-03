# ACE Stdlib Linux Validation Ledger (`PLAN-1063`)

## 1. Scope & Frozen Evidence Binding

- **Plan**: `PLAN-1063` (`docs/plans/archive/1063-ace-stdlib-linux-deferred-validation.md`)
- **Clean Committed Revision**: `fc09f69366a5a37c67fe482597c542e43be54e30` (`plan-1063-dev`)
- **Frozen Bundle Schema**: `ace-linux-bundle/4` + `ace-linux-stdlib-plan/1` (`bundle-frozen`)
- **Frozen `manifest.json` SHA-256**: `06242db3404b652e69e70981f2babe56c64a4ed2958646607d9e757b053bc539`
- **Target ABI**: `x86_64-unknown-linux-musl` (cross-compiled from Windows via `zig 0.15.1` + `GNU ld 2.46`)
- **Execution Host**: Aunix `26.05 (Yarara)` (`NixOS 26.05`, Linux `6.18.57` x86_64, `ssh visus@192.168.29.131`), Python `3.13.15` (`-I -B`).

## 2. Frozen Combined Bundle Results (`bundle-frozen`)

| Stage | Outcome | Counts | Wall Time | Leftovers |
|---|---|---|---|---|
| `--stage hello` | PASS | 4/4 (`av`, `ac`, `a2r`, `a2c`) | `0.352s` | `[]` |
| `--stage tests` | PASS | 2/2 REPL + 11/11 `linux::` | `4.034s` | `[]` |
| `--stage stdlib` | PASS | **130/130 PASS, 0 FAIL** (36 unique cases) | `310.603s` | `[]` |

### Per-Bucket Coverage (36 Cases / 130 Backend Cells)

1. **`T-02-core-asm` (Core & Pure-Auto `stdlib/ace/asm/*.at`)**:
   - Covered modules: `math`, `text`, `char`, `conv`, `hash`, `bytes`, `list`, `map`, `url`, `digest`, `gzip`, `datetime`, `unicode`, `jsonstream`, `csvstream`, `regex` (`core_math_972`, `core_text_972`, `core_conv_972`, `core_bytes_hash_list_map_972`, `asm_url_digest_gzip_972`, `asm_datetime_unicode_regex_972`, `asm_json_csv_stream_972`).
   - Boundary: `core_conv_972` runs on `av`, `a2r`, `a2py` (`ac-direct` closures lowering rejects `MirInstr::Conv` on this slice).
2. **`T-03-sys` (File, FS, Bytestream, Env, Time, Rand, Process)**:
   - 27/27 cells PASS across `av`, `ac-direct`, `a2r`, `a2py`: `sys_file_rw_seek_973`, `sys_fs_dir_meta_973`, `sys_bytestream_973`, `sys_env_time_rand_973`, `sys_process_spawn_973`, `sys_stdio_973`, `sys_storage_973`.
   - Verified raw-syscall `av-core::LinuxPlatformIo` (`FSYNC=74`, `S_IFLNK`, `/proc/self/fd` canonicalization, `getdents64` `dir_next_w16`, `env_overrides`, `file_publish_w16`, deadline I/O, `proc_spawn` + `reaped_pids`), `collections-runtime::pio_linux` (`#![no_std]` Linux x86-64 syscalls), `native::platform_io_linux::emit_platform_shim_elf_for_packages`, and `a2x-rust`/`a2x-python` Linux parity.
3. **`T-04-net` (Networking, HTTP, SSE)**:
   - Loopback peers hosted by `ace_linux_suite.py` (`tcp_echo`, `http_canned`, `http_chunked`, `sse_stream`, `redis_mock`):
   - `net_tcp_974`, `httpclient_canned_1184`, `httpclient_chunked_1184`, `httpfile_1147`, `httpserver_1195`, and `sse_stream_1195` all **4/4 PASS** (`av`, `ac-direct`, `a2r`, `a2py`).
4. **`T-05-data` (Data Formats, RESP2 Redis, Digests/Archives)**:
   - `json_975`: PASS on `av`, `a2r`, `a2py` (`python_oracle` verified).
   - `csv_975`: PASS on `av`, `a2r` (`python_oracle` verified; `ac-direct` excludes `StrView` ABI, `a2py` excludes non-whole-local list operand in `csv.at`).
   - `redis_975` (`stdlib/ace/std/redis.at` RESP2 over `platform.net/1` against Aunix loopback `redis_mock`): **4/4 PASS** (`av`, `ac-direct`, `a2r`, `a2py`).
   - `sys_archive_digest_1186` (`filedigest`, `gzipfile`, `zip`): PASS on `av`, `a2r`, `a2py` (`ac-direct` closures `MirInstr::Conv` boundary).
5. **`T-05-py977` (A2PY Parity Family)**:
   - All 8 cases (`py_977_01_arith_binop` .. `py_977_08_tcp_client`): **24/24 PASS** across `av`, `a2r`, `a2py` on Aunix Python `3.13.15 -I -B`.

## 3. Honest `NOT_RUN` & Boundary Accounting

- **`std.tls` / `ace-tls-stream-provider` (`rustls` + `ring`)**: **`NOT_RUN`** on `x86_64-unknown-linux-musl`.
  - Exact diagnostic: `error: cannot produce cdylib for ace-tls-stream-provider as the target x86_64-unknown-linux-musl does not support these crate types`.
  - Requires a GNU/dynamic Linux toolchain (`x86_64-unknown-linux-gnu`) or static-linked provider integration in a follow-up plan.
- **`std.sqlite` (`stdlib/ace/std/sqlite.at`, `use.c p967_sqlite`)**: **`NOT_RUN`** on `x86_64-unknown-linux-musl`.
  - Foreign `cdylib` (`sqlite3`) cannot link under the static `x86_64-unknown-linux-musl` bundle target.
- **V-05 Bundle Relocation**: Verified by copying `bundle-t05` (`3bd37996...`) to `/tmp/v05-reloc-1063` outside `/home/visus/plan-artifacts` and executing `json_975` (`3/3 PASS`, `work_leftovers: []`).
- **Negative Admission Controls**: Covered in `scripts/tests/test_fixed_groups.py::AceLinuxBundleAdmissionControls` (manifest SHA-256 drift, missing stdlib artifact, wrong target / non-ELF COFF bytes, and mutated stdlib oracle).
