# ACE Advanced Filesystem, Host Info, Dynamic Loading & Timezone Spec (PLAN-1243)

## 1. Pure-Auto Zero-OS `std.tz` (`stdlib/ace/asm/tz.at`)

- `tz_fixed(offset_sec, out)`: fixed UTC offset in `[-86400, +86400]` seconds.
- `tz_parse_posix(spec, out)`: POSIX TZ rule parser (`UTC0`, `CST-8`, `EST5EDT,M3.2.0,M11.1.0`, `CET-1CEST,M3.5.0,M10.5.0/3`, etc.) with DST transition computation.
- `tz_from_iana(name, out)`: built-in IANA aliases (`UTC`, `Etc/UTC`, `GMT`, `Asia/Shanghai`, `Asia/Hong_Kong`, `Asia/Taipei`, `Asia/Singapore`, `Asia/Tokyo`, `Asia/Seoul`, `America/New_York`, `America/Chicago`, `America/Denver`, `America/Los_Angeles`, `Europe/London`, `Europe/Berlin`, `Europe/Paris`, `Europe/Rome`).
- `tz_is_dst_utc`, `tz_offset_at_utc`, `tz_utc_to_local`, `tz_local_to_utc`: UTC <-> local civil conversion.
- `tz_format_rfc3339`, `tz_parse_rfc3339`, `tz_strftime`, `tz_strptime`: RFC 3339 with offset and `strftime`/`strptime` subset (`%Y/%m/%d/%H/%M/%S/%z/%Z/%j/%w/%%`).
- Zero `sys.*`, zero `platform.*`, `<= 512 KiB` bare-metal PE, full AV / AC / A2R parity.

## 2. Opt-in L1 OS Primitives (`stdlib_sysx_files()` & `stdlib_dl_files()`)

- **`std.fsx` (`CAP_FILE` + `CAP_FS_ADV = "platform.file.advanced"`)**:
  - `hard_link`, `symlink`, `read_link`, `lstat_kind` (`LSTAT_MISSING`/`LSTAT_FILE`/`LSTAT_DIR`/`LSTAT_SYMLINK`)
  - `set_readonly`, `chmod_mode`, `set_mtime_epoch_ms`
  - `file_lock(fh, exclusive, nonblocking)` / `file_unlock(fh)`
  - `mmap_open_ro`, `mmap_len`, `mmap_read_bytes`, `mmap_close`
  - `dir_watch_open`, `dir_watch_poll`, `dir_watch_close`
- **`std.info` (`CAP_SYS_INFO = "platform.sys.info"`)**:
  - `sys_os_name`, `sys_arch_name`, `sys_hostname`, `current_exe_path`, `env_list_keys`, `sys_cpu_count`, `sys_page_size`, `sys_local_tz_offset_sec`.
- **`std.dl` (`CAP_DL = "platform.dl"`, isolated in `stdlib_dl_files()`)**:
  - `dl_open_lib`, `dl_find_sym`, `dl_call_0`, `dl_call_1`, `dl_close_lib`.
  - Audited by `audit_ordinary_sysx_dl_pe_imports` on AC PE; ordinary and non-`std.dl` PEs never admit `LoadLibraryA`/`GetProcAddress`/`FreeLibrary`.
