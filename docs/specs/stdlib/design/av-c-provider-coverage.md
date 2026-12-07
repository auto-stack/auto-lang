# AV/C 标准库来源覆盖矩阵（av-c-provider-coverage）

> Status: **PLAN-1219**（2026-12-04）交付 L0 `FFI Frame` 契约（`stdlib/ace/asm/ffi_frame.at`）与 `stdlib/ace/avc/` 7 模块骨架；**PLAN-1257**（2026-12-07）扩展至 **12 模块**（新增 `thread`、`udp`、`ipc`、`dns`、`dl`），完成 Windows MSVC（`cl /EP` + `cl /LD` + AV `ForeignStubTable`）与 Linux `x86_64-unknown-linux-musl`（`zig cc` + `visus@192.168.29.131` 实跑）双端对齐。

## 1. L0 `FFI Frame` 边界契约（`stdlib/ace/asm/ffi_frame.at`）

| 原语 / 函数 | 定位 | 冻结语义与错误码 |
|---|---|---|
| `CView` / `cview_new` / `cview_validate` / `cview_subslice` | 借用只读切片描述符 | `off < 0 \|\| len < 0 \|\| cap < 0` → `-2`；`len > 0 && ptr_id <= 0` → `-1`；`off > cap \|\| len > cap - off` → `-4`；`subslice` 越界返回无效描述符 |
| `CMutView` / `cmutview_new` / `cmutview_validate` / `cmutview_check_write` / `cmutview_advance` | 借用可写输出缓冲描述符 | `!writable` → `-4`；写前核验 `0 <= written <= cap - off` |
| `CResult` / `cresult_ok` / `cresult_err` / `cresult_is_ok` / `cresult_unwrap_or` | 跨界状态与值包装 | `status == 0` 为成功，非零为确定性负错误码 |
| `OpaqueHandle` / `handle_new` / `handle_is_live` / `handle_check` / `handle_close_status` / `handle_mark_closed` | 代次绑定不透明句柄 | 关闭/过期/跨代/类型不匹配 → `-6`（`FFI_ERR_STALE_HANDLE`） |
| `ffi_check_cstr_path(path, max_bytes)` | 有界 NUL 结尾 C 路径校验 | 空串或 `max_bytes <= 1` → `-2`；内嵌 NUL → `-7`；UTF-8 字节数 `>= max_bytes`（预留 `\0`）→ `-9`（禁止静默截断） |
| `ffi_normalize_posix_errno` / `ffi_normalize_win32_error` | OS 错误码归一化 | `0` → `0`；IO/权限/缺失 → `-8`；无效参数/路径 → `-7`；路径过长 → `-9`；超时 → `-11` |

- **纯 Auto 零依赖**：`std.ffi_frame` 仅依赖 `std.bytes.utf8_len`，零 OS/平台 import；Windows AV 与 native AC PE（`audit_ordinary_pe_imports` 零额外系统 DLL 导入）通过 `ffi_1219_v01_asm_ffi_frame_av_and_ac_pe`。

## 2. `IF-ACE-AV-C-STDLIB/1`（`stdlib/ace/avc/`）

| 面 | 冻结内容 |
|---|---|
| 源树 | `stdlib/ace/avc/<module>.at`（`pub spec fn` 公共契约面）+ `<module>.c.at`（`// --- HEADER ---` 为 `// auto-ffi-c fn` 注解与独立头文件声明；`// --- IMPL ---` 为 `#ifdef _WIN32` / `#else` POSIX 栈上固定缓冲实现） |
| 组合与会话 | `compose_avc_provider` / `open_delivered_avc_session`（`experimental/ace/crates/abi/src/rust_provider.rs`）：组合 `avc.h` + `avc.c` + `avc_impl.c`，经 `open_c_provider`（`cl /EP`）与 `build_c_dll_with`（`cl /LD`）装载进 AV `ForeignStubTable` |
| 重复导出守卫 | 跨模块重复导出名以 `avc.duplicate-fn` 具名拒绝 |
| 边界守卫 | `avc_copy_cstr` / `avc_copy_env_name` 在局部 `char[4096]` 栈帧完成：空输入 `-2`、内嵌 NUL（或环境变量含 `=`）`-7`、超长 `>= 4096` `-9`，无全局可变暂存区 |

### 逐操作覆盖矩阵（12 模块：`env` / `fs` / `io` / `net` / `process` / `rand` / `time` / `thread` / `udp` / `ipc` / `dns` / `dl`）

| 模块 | 操作 | 平台实跑 | 归一化返回 / 哨兵 |
|---|---|---|---|
| `env` | `avc_env_has` / `avc_env_get_len` / `avc_env_get_byte` | W + L | `-203` 未设置、`-7` 非法名（空/NUL/`=`/超长）、`-1` 越界 |
| `fs` | `avc_file_write_byte` / `avc_file_append_byte` / `avc_file_read_len` / `avc_file_read_byte` / `avc_file_exists` / `avc_file_remove` | W + L | `0` 成功、`-1` EOF、`-2` 空路径、`-7` NUL、`-8` 缺路径/IO 失败、`-9` 超长 |
| `io` | `avc_io_mkdir` / `avc_io_rmdir` / `avc_io_is_dir` | W + L | `0` 成功、`-2` 空路径、`-7` NUL、`-8` IO 失败、`-9` 超长 |
| `net` | `avc_net_parse_ipv4_ok` / `avc_net_ipv4_octet` / `avc_net_tcp_probe_closed` | W + L | IPv4 解析校验、`connect` 探测（`0` 连通 / `-8` 拒连 / `-2` 非法端口或地址） |
| `process` | `avc_proc_pid` / `avc_proc_env_len` / `avc_proc_env_has` / `avc_proc_cwd_len` / `avc_proc_exit_normalize` | W + L | `-203` 环境变量未设置、`-7` 非法名（空/NUL/`=`）、`exit_normalize` 归约至 `0..255` |
| `rand` | `avc_rand_u31` / `avc_rand_range` | W + L | OS CSPRNG（Win32 `BCryptGenRandom` / POSIX `/dev/urandom`），`bound <= 0` 返回 `-2` |
| `time` | `avc_time_mono_ms_lo` / `avc_time_mono_ms_hi` / `avc_time_unix_ms_lo` / `avc_time_unix_ms_hi` | W + L | Win32 `QPC`/`FileTime` 与 POSIX `clock_gettime(CLOCK_MONOTONIC/REALTIME)` 64 位拆高低 32 位 |
| `thread` | `avc_thread_cpu_count` / `avc_thread_yield_now` / `avc_thread_sleep_ms` | W + L | CPU 核心数（`>= 1`）、线程让出（`0`）、毫秒休眠（`ms < 0` → `-22`） |
| `udp` | `avc_udp_loopback_probe` | W + L | Win32 Winsock2 / POSIX `AF_INET` UDP `127.0.0.1` 回环发收探测（成功返回 `4`，非法端口 `-2`，OS 错 `-8`） |
| `ipc` | `avc_ipc_pipe_roundtrip` | W + L | Win32 `CreatePipe` / POSIX `pipe()` 匿名管道写读回环（返回原整数值，失败 `-8`） |
| `dns` | `avc_dns_localhost_ok` | W + L | `getaddrinfo` `AF_INET` 解析校验（成功 `1`、空 `-2`、NUL `-7`、失败 `-8`） |
| `dl` | `avc_dl_self_open_ok` | W + L | Win32 `GetModuleHandleA(NULL)` 返回 `1`；POSIX `dlopen(NULL, RTLD_LAZY)` 返回 `1`（静态 musl 返回 `-8`） |

- Windows 验证：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219_v01`
- Linux 验证：`python scripts/verify_linux_1219.py`（`x86_64-linux-musl` `zig cc -Wall -Wextra -Werror` 交叉编译并赴 `visus@192.168.29.131` 实跑 `AVC_LINUX_1219 PASS`；不混入 Windows 默认 `cargo t`）。
