---
plan_id: PLAN-1243
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-fs-advanced-info-dl-and-timezone
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-fs-advanced-info-dl-tz.md
  - docs/specs/stdlib/design/ace-host-services.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/tz
  - stdlib/sys/fsx
  - stdlib/sys/info
  - stdlib/sys/dl
touched_goals:
  - ace-m2-stdlib-wave6
  - ace-m2-os-primitives-complete
affects:
  - experimental/ace/crates/av-core/src/platform_io.rs
  - experimental/ace/crates/native/src/platform_io.rs
  - experimental/ace/crates/collections-runtime/src/pio_1147.rs
  - experimental/ace/crates/collections-runtime/src/pio_linux.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - stdlib/ace/asm/tz.at
  - stdlib/ace/sys/sysplat_sysx.at
  - stdlib/ace/sys/fsx.at
  - stdlib/ace/sys/info.at
  - stdlib/ace/sys/dl.at
  - stdlib/ace/sys/env.at
  - docs/specs/stdlib/design/ace-fs-advanced-info-dl-tz.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1243] M2 sys.fs 高级原语、sys.info、sys.dl 与本地时区 std.tz（Wave 6-C）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 6-C](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 收官 D4（OS 系统能力完备）：
1. **纯 Auto 零 OS 时区库 `std.tz`（`stdlib/ace/asm/tz.at`）**：在不修改已冻结 `datetime.at` 的前提下，交付固定偏移、POSIX TZ 规则与夏令时（DST）跃迁计算、常用 IANA 时区别名表及 `strftime`/`strptime` 格式化解析（支持 AV / AC PE / A2R 三端）；
2. **Opt-in L1 OS 系统能力扩展**（隔离于 `sysplat_sysx.at` + `stdlib_sysx_files()` 与独立 `stdlib_dl_files()`，零污染普通/裸机 PE）：
   - `std.fsx`：硬链接/符号链接/`lstat`、`set_readonly`/`chmod`、`set_mtime`、劝告式文件锁 `flock`/`LockFileEx`、有界只读 `mmap`/`MapViewOfFile` 与目录变更轮询监听；
   - `std.env` 增量 + `std.info`：`env_list_keys`、`current_exe_path`、OS/架构/CPU 核数/页大小/主机名与本地 UTC 时区偏移桥接；
   - `std.dl`：严格受限于 `CAP_DL = "platform.dl"` 的受控动态库加载与窄 C-ABI `i32` 符号调用缝合，默认拒绝且绝不注入非 `std.dl` 消费者。

## 1. 目标

1. 新增纯 Auto 零 OS 模块 `stdlib/ace/asm/tz.at` 并接入 `stdlib_assembled_files()`。
2. 在 `av-core` / `native` / `collections-runtime`（Win32 & Linux）实现 `CAP_FS_ADV = "platform.file.advanced"`、`CAP_SYS_INFO = "platform.sys.info"` 与 `CAP_DL = "platform.dl"` 原语，并在 `stdlib/ace/sys/` 交付 `sysplat_sysx.at`、`fsx.at`、`info.at`、`dl.at`（独立 `stdlib_sysx_files()` 与 `stdlib_dl_files()`）及 `env.at` 增量入口。
3. 编写 `docs/specs/stdlib/design/ace-fs-advanced-info-dl-tz.md`，同步 `ace-six-backend-matrix.md`、`stdlib_matrix_audit_1235.rs` 与 `gen_ace_stdlib_api_docs.py`。
4. 完成 Windows（AV + AC PE + A2R `std.tz` + 权限负控）与 Linux VM（`visus@192.168.29.131` `symlink`/`lstat`/`chmod`/`utimensat`/`flock`/`mmap`/`inotify`/`sys.info`/`dlopen` 探针）双端闭环验证。

## 2. 架构方案

- **分层与安全隔离**：
  - `std.tz` 保持纯 Auto 零 OS 依赖；本地系统时区偏移由 `std.info.sys_local_tz_offset_sec()` 读取后显式传入 `std.tz`。
  - `std.fsx` / `std.info` 归 `stdlib_sysx_files()`，`std.dl` 单独归 `stdlib_dl_files()`，避免普通 `cli-tool` 或 `bare-metal` 程序被注入 `platform.dl` 或超出 `MAX_TOTAL_HOST_IMPORTS = 64`。
- **平台兼容边界**：
  - Windows 非管理员环境下创建符号链接可能返回权限拒绝，设计中区分 `hard_link`（无特权必绿）与 `symlink`（Linux 必绿、Windows 受控测试无权限时显式校验 `ERR_OS_FAILED` 而非静默忽略）。
  - `std.dl` 不向 guest 暴露裸函数指针，仅提供 `dl_open` / `dl_has_symbol` / `dl_call_i32_0` / `dl_call_i32_1` / `dl_close` 句柄化窄调用，并受 `MAX_LEDGER_HANDLES` 与 `CAP_DL` 双重约束。

## 3. 详细设计

### 3.1 纯 Auto 零 OS `std.tz`（`stdlib/ace/asm/tz.at`）

- 固定偏移构造与校验（`[-86400, +86400]` 秒）。
- POSIX TZ 规则解析（如 `EST5EDT,M3.2.0,M11.1.0`、`CET-1CEST,M3.5.0,M10.5.0/3`、`CST-8`、`UTC0`）及 DST 春跳/秋回计算，内建常用 IANA 时区别名（`UTC`、`Asia/Shanghai`、`Asia/Tokyo`、`America/New_York`、`America/Los_Angeles`、`Europe/London`、`Europe/Berlin` 等）。
- UTC <-> 本地民用时间互转、RFC 3339 带偏移格式化/解析，以及 `strftime`/`strptime` 子集（`%Y/%m/%d/%H/%M/%S/%z/%Z/%j/%w/%%`）。

### 3.2 Opt-in L1 OS 原语（`stdlib/ace/sys/`）

1. **`std.fsx`（`fsx.at`，`CAP_FILE` + `CAP_FS_ADV`）**：`hard_link`、`symlink`、`read_link`、`lstat_kind`、`set_readonly`、`chmod_mode`、`set_mtime_epoch_ms`、`file_lock(fh, exclusive, nonblocking)` / `file_unlock`、`mmap_open_ro` / `mmap_len` / `mmap_read_bytes` / `mmap_close`（上限受 `MAX_OS_REGION_BYTES` 约束）、`dir_watch_open` / `dir_watch_poll` / `dir_watch_close`。
2. **`std.env` 增量 + `std.info`（`info.at`，`CAP_ENV` + `CAP_SYS_INFO`）**：`env_list_keys`、`current_exe_path`、`sys_os_name`、`sys_arch_name`、`sys_cpu_count`、`sys_page_size`、`sys_hostname`、`sys_local_tz_offset_sec`。
3. **`std.dl`（`dl.at`，`CAP_DL = "platform.dl"`）**：`dl_open`、`dl_has_symbol`、`dl_call_i32_0`、`dl_call_i32_1`、`dl_close`。

## 4. 验收标准

- `AC-1`: `std.tz`（固定偏移、POSIX TZ DST 春跳/秋回、IANA 别名、`strftime`/`strptime`）在 AV、原生 AC PE（`<= 512 KiB`、零额外 DLL、零 `sys.*`）与 A2R（`rustc --edition 2021`）三端通过。
- `AC-2`: `std.fsx`（`hard_link`、`lstat_kind`、`set_mtime_epoch_ms`、`set_readonly`、非阻塞 `file_lock`/`file_unlock` 争用检测、`mmap_open_ro`/`mmap_read_bytes`/`mmap_close` 与 `dir_watch` 创建文件通知）在 AV 与 AC PE 通过，缺 `platform.file.advanced` 权限拒绝。
- `AC-3`: `std.info`（`os_name`、`arch_name`、`cpu_count >= 1`、`page_size >= 4096`、`hostname`、`current_exe_path`、`env_list_keys`、`sys_local_tz_offset_sec`）与 `std.dl`（无 `platform.dl` 拒绝；授权后加载 `kernel32.dll` 解析并调用 `GetCurrentProcessId` 并关闭）在 AV 与 AC PE 通过；`stdlib_matrix_audit_1235` 全绿。
- `AC-4`: Linux `collections-runtime` 在 `x86_64-unknown-linux-musl`（`panic="abort"`）零告警编译，并在 `visus@192.168.29.131` 实跑验证 `symlink`/`read_link`/`lstat`、`chmod`/`utimensat`、`flock`、`mmap`、`inotify`、`sys.info` 与 `dlopen`/`dlsym`（不放入 Windows 默认 `cargo t`）。
- `AC-5`: 完成 `docs/specs/stdlib/design/ace-fs-advanced-info-dl-tz.md`，同步 `ace-six-backend-matrix.md` 与 `gen_ace_stdlib_api_docs.py --check`（exit 0），`ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x` 全绿，新增单测均 `<= 10.0s`。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1243/auto-lang`（分支 `plan-1243-dev`）及 `D:/autostack/plan-artifacts/plan-1243/`。
- [x] `T-02`: (`work`) 实现纯 Auto 零 OS 模块 `stdlib/ace/asm/tz.at` 并接入 `stdlib_assembled_files()`。
- [x] `T-03`: (`work`) 在 `av-core` / `native` / `collections-runtime`（Win32 & Linux）实现 `fs.advanced`、`sys.info`、`env_list_keys`/`current_exe` 与 `sys.dl` 原语。
- [x] `T-04`: (`work`) 实现 `stdlib/ace/sys/{sysplat_sysx,fsx,info,dl}.at` 与 `env.at` 增量并注册 `stdlib_sysx_files()` / `stdlib_dl_files()`；编写 `ace-fs-advanced-info-dl-tz.md`、更新六端矩阵与 `stdlib_matrix_audit_1235.rs` 并重生成 API 手册。
- [x] `T-05`: (`work`) 编写并跑通 `experimental/ace/crates/av/tests/cases/fs_info_dl_tz_1243.rs`（AV + AC PE + A2R + 权限负控）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 验证 `x86_64-unknown-linux-musl` 零告警编译并在 `visus@192.168.29.131` 实跑 Linux 探针，跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1243` 并同步 Design 74 & Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1243` | `plan_revision: 1` | `outcome: pass`
- `stage: review+merge` | `commit: ca4884a069` | `outcome: pass`
  - `fs_info_dl_tz_1243`（V-01 纯 Auto `std.tz` AV+AC+A2R `pe_bytes=336896` `4.141s`、V-02 `std.fsx` AV+AC+权限负控 `pe_bytes=206848` `3.365s`、V-03 `std.info`+`std.dl` AV+AC+权限负控 `pe_bytes=152064` `2.909s`）全绿。
  - `stdlib_matrix_audit_1235`（V-01 `sizes=[77824, 121856, 86016]`、V-02、V-03 `modules=87`）全绿；`ace-core stdlib::tests` `4 passed; 0 failed`。
  - Linux VM（`visus@192.168.29.131`）实跑 `x86_64-unknown-linux-musl`（`panic="abort"` 零告警）探针 `probe_1243`（SHA256 `E0F360B102EB3C6633B32764EB1D891F15C6696AB7DCFC579A17C586DD0D5732`）：`SYSX_LINUX_1243_OK link=ok lstat=1/2/3 flock=-10 mmap=15 inotify=changed info=linux/x86_64`（exit 0，已清理远端临时文件）。
  - `python scripts/gen_ace_stdlib_api_docs.py --check` -> `OK (87794 bytes)`；`cargo t ace-stdlib` -> `PASS`；`cargo t ace-a2x` -> `443 passed, 15 skipped`（`exit: 0`，仅 MSVC `vctip.exe` 遥测残留进程触发外层 `descendants live after workload exit` 环境归因）。
  - 规范 SHA256：
    - `docs/specs/stdlib/design/ace-fs-advanced-info-dl-tz.md`: `604704617F7B627FAEADA31949E6F323371D56DC26DF5FCF2CFCB4F0FF5A294E`
    - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `E5FA2EBAA5FDD5CBAFD9BB60423FF8AE38A98DF872EC6DEB7F6E0968A51D15A4`
    - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `91BF15F53B334B4FBE987C533DD670D26F1896D2EB305275D31C99F494E5B9F6`
