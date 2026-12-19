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

## 4. PLAN-1377 r3 Regenerated x86-64 Stdlib Baseline (2026-12-18)

The original PLAN-1063 `SpecDoc` JSON (claimed 36 unique cases / 130 backend cells) was not
recoverable. By the 2026-12-18 user ruling and PLAN-1377 revision r3, the 36/130 row set is no
longer an exact-recovery acceptance gate. The following new baseline is generated from current
tracked `stdlib/ace/**`, tracked tests and the actual `ace-linux-stdlib-prep`/`ace_linux_suite`
schema; expectations come from original tests or hand-computable contracts, never from a new run.
The historical W5 receipts above are left unchanged.

| Case | Declared backends | Independent basis | Result on Aunix x86-64 |
|---|---|---|---|
| `core_conv_972` | av, a2r, a2py | original `FROM_INT_MAIN`, assertion 1111511 | PASS 3/3 |
| `core_math_i32` | av, a2r, a2py | current public `square(7)=49`, `cube(3)=27` self-check | PASS 3/3 |
| `core_text_i32` | av, a2r, a2py | original `TEXT_MAIN` assertion 83343165 self-check | PASS 3/3 |
| `core_file_ops` | av, ac-direct, a2r, a2py | original `sys973_dirs_and_replace` chain + missing-parent failure control | PASS 4/4 |
| `net_http_loopback` | av, ac-direct, a2r, a2py | `std.httpclient` GET against real suite `http_canned` peer (`AUTO_TEST_PORT`) | PASS 4/4 |

- Prepared `/4` manifest SHA-256: `32907873f7564d1e1c645cfc7c3300d98f1e3be7b9b3614e3102a41caf3d3502`
  (17/17 ready), executed on Aunix 26.05 / Linux 6.18.57 x86-64 as **17/17 PASS**, `work_leftovers=[]`.
- Named capability boundaries: AC-direct rejects `std.math` (I64) and `std.text` (Char); those
  Cases declare only av/a2r/a2py and do not count AC as PASS. JSON data-format probing (current
  `std.json` import/`auto-std`/inline legacy `for` syntax) did not produce a valid multi-backend
  source and is not included in this baseline. No unsupported combination is counted as PASS.
- The old ledger's 32 named cases/115 inferable cells and the 4 unknown cases/15 cells (sys
  27/28 inconsistency) remain historical gaps. 54 old VM-only `legacy.18_ffi.*` cases from
  PLAN-1269 are not mixed into this baseline.
- PLAN-1377 §9 preserves the historical receipt. Its temporary generator and JSON were
  retired. Admission checks declared artifacts, the source digest, summary counts, unique
  `(id, backend)` pairs and the loopback peer where required.

### Rebuild the five-case baseline on Windows and Spark (PLAN-1397 SD-02)

Run in a frozen checkout with a new output file in the registered plan directory.

```bash
python3 -B scripts/ace_linux_inputs.py --stdlib --out "$P/stdlib.json"
```

The [generator](../../../../scripts/ace_linux_inputs.py) reads conversion and text fixtures
from `stdlib_asm_972.rs`, reconstructs the arithmetic check, binds file and HTTP capabilities
to the tracked tests, and records the expected response for the local peer. The compact
UTF-8 document with final LF has SHA-256
`e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85` for this baseline.
Review source or expectation changes before accepting a new digest.

Use the [two-host preparation instructions](../../../guides/m35-spark-execution.md#s4d)
with `--stdlib-spec` as the only selector. Run both independently prepared /4 bundles on
the same Aunix x86-64 generation. Verify all 17 cells, including a failed replacement with
the old file preserved, a subsequent successful replacement, and four real HTTP GETs.
The offline comparison verifies individual outcomes and peer observations. The /4 run
adds no language-stage or ARM64 execution coverage.

---

## 4. Spark ARM64 Linux（`aarch64-unknown-linux-gnu`）基线与原生标准库验证（PLAN-1384）

依据 [PLAN-1384](../../../plans/archive/1384-m35-arm64-stdlib-baseline.md)（交付报告 [plan-1384](../../../reports/plan-1384.md)），ARM64 Linux 宿主（DGX Spark / Ubuntu 24.04.3 LTS / `aarch64-unknown-linux-gnu`）与既有 `PLAN-1063`（`x86_64-unknown-linux-musl`）明确分层、互不覆盖：

1. **打包三元组策略保留与 ELF 架构硬门禁**：
   - `crates/stdlib-native/src/manifest.rs::host_target_triple()` 对 Linux AArch64 仍返回 `"aarch64-unknown-linux-musl"`（维持既有发行包策略）；在 GNU 开发宿主使用显式 `--target aarch64-unknown-linux-gnu` 离线包。
   - `crates/stdlib-native/src/manifest.rs::verify_library_binary_target()` 已并入 `verify_manifest_library()` 与 `crates/stdlib-native/src/pack.rs::import_offline_pack_dir()`：对任何声明 `linux-*` 的离线包库强制校验 ELF64 header 与 `e_machine`（`aarch64` → `183`，`x86_64` → `62`），拒绝 `MZ`（Windows PE/COFF）及错架构二进制（即便重新计算并签写 manifest SHA-256 亦被 `StdlibNativeError::TargetMismatch` 拦截）。
   - `scripts/test-governance/prepare_tools.py` 在非 Windows 环境将工具清单中的 `*.dll` 映射为 `lib<stem>.so`。
2. **原生动态库实构与 `libloading` 加载**：
   - `ace-sqlite-provider`（`libace_std_sqlite.so`，6,728,144 B）与 `ace-tls-stream-provider`（`libace_tls_stream_provider.so`，10,020,888 B）在 `aarch64-unknown-linux-gnu` 原生构建为 `ELF64` `DYN` `AArch64`（区别于 `x86_64-unknown-linux-musl` 上 `NOT_RUN` 的静态构建限制），并经 `crates/stdlib-native/tests/conformance.rs::real_sqlite_and_tls_providers_via_offline_pack` 实测 `libloading` ABI 往返与资源释放。
3. **纯 Auto 数据、`LinuxPlatformIo` 文件与回环 HTTP 双端一致性**：
   - `crates/auto-test-cases/src/{ac_av,sema,ac_mn,abi,ac_cte}.rs` 修复以硬编码 `'\\'` 拼接宿主工作目录的问题（改用 `std::path::MAIN_SEPARATOR_STR`），避免 Linux 运行在仓库根目录残留字面 `\tmp\...`  目录。
   - 固定组 `ace-spark-stdlib`（`scripts/test-groups.toml`，`all = false`、`domain = "ace"`、`tools = ["sqlite-provider", "tls-stream-provider"]`）覆盖 13 项实测：`ace-stdlib-native`（5 项含 `plan1384_wrong_elf_arch_and_byte_tamper_rejected` 与真实 provider 加载）、`plan1124_json_csv::plan1368_*`（4 项 JSON/CSV 重复键、分隔符、包装配与 UTF-8 字节边界）、[crates/av/tests/spark_stdlib_1384.rs](../../../../crates/av/tests/spark_stdlib_1384.rs)（4 项 AV `LinuxPlatformIo` + 真实 `rustc` A2R 同源实跑：含中文空格路径 + 6 字节 `A中\0Z`、原子替换失败保旧与恢复、独占 `127.0.0.1:0` 9 场景 HTTP 回环与未授权零请求恢复）。
   - `auto-case run` 对 `av.parity.1124.json-csv-packages`、`av.parity.1368.json-dup-type-and-recovery`、`av.parity.1368.csv-delimiters-bytes-and-recovery` 在 `--target av` 与 `--target a2r` 双端全通过（A2R 产物均确认为 `ELF64` `AArch64`）。
4. **明确未验 / 延后边界**：
   - Direct AC ARM64 目标归 [PLAN-1385](../../../plans/archive/1385-m35-ac-native-target-identity.md)（本案未运行 `ac-direct` PE 或 ARM64 AC 原生代码生成）。
   - `std.sqlite` / `std.tls` / C-ABI 通用 FFI 回调经 Auto 语言层端到端接线归 S4 外部库专项；本案仅签署 `ace-stdlib-native` 加载、SHA-256/ELF 准入与 C-ABI 符号探针，以及纯 Auto + `LinuxPlatformIo` + A2R 后端基线。
   - `stdlib.rs` 其余非本批验证模块（`netpoll`、`signal`、`thread`/`atomic`、`udp`/`ipc`/`dns`、`dl` 等）保留未在 Spark 实跑标记，待后续专项覆盖。
