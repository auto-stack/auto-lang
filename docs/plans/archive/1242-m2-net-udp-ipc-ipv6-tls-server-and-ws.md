---
plan_id: PLAN-1242
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-net-udp-ipc-ipv6-tls-server-and-ws
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-net-extended.md
  - docs/specs/stdlib/design/ace-host-services.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/netaddr
  - stdlib/asm/wsframe
  - stdlib/asm/httprouter
  - stdlib/sys/udp
  - stdlib/sys/ipc
  - stdlib/sys/dns
touched_goals:
  - ace-m2-stdlib-wave6
  - ace-m2-net-full-stack
affects:
  - experimental/ace/crates/av-core/src/platform_io.rs
  - experimental/ace/crates/native/src/platform_io.rs
  - experimental/ace/crates/collections-runtime/src/pio_net.rs
  - experimental/ace/crates/collections-runtime/src/pio_linux_net.rs
  - experimental/ace/crates/tls-stream-provider/src/lib.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - stdlib/ace/asm/netaddr.at
  - stdlib/ace/asm/wsframe.at
  - stdlib/ace/asm/httprouter.at
  - stdlib/ace/sys/sysplat_netx.at
  - stdlib/ace/sys/udp.at
  - stdlib/ace/sys/ipc.at
  - stdlib/ace/sys/dns.at
  - stdlib/ace/sys/httpserver.at
  - docs/specs/stdlib/design/ace-net-extended.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1242] M2 网络全家桶：UDP、本机 IPC、IPv6/DNS、TLS 服务端与 WebSocket/HTTP 路由（Wave 6-B）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 6-B](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 补齐 ACE 全功能网络栈：
1. **纯 Auto L0/L2 零 OS 积木**（注册于 `stdlib_assembled_files()`，支持 AV / AC PE / A2R 三端）：`std.netaddr`（IPv4/IPv6 解析格式化、SocketAddr、CIDR）、`std.wsframe`（RFC 6455 WebSocket 握手与帧编解码）、`std.httprouter`（路由匹配、路径参数/通配符、SSE 帧与 Keep-Alive 辅助）；
2. **Opt-in L1 OS 网络扩展**（隔离于 `sysplat_netx.at` + `stdlib_netx_files()`，不污染非网络及 `bare-metal` / `cli-tool` PE）：`std.udp`（IPv4/IPv6 UDP 数据报）、`std.ipc`（Linux `AF_UNIX` UDS / Windows Named Pipe）、`std.dns`（本机/主机解析与 `TCP_NODELAY`/`SO_REUSEADDR`/`shutdown`/IPv6 TCP loopback），以及 `tls-stream-provider` 服务端证书/mTLS/ALPN 缝合与 `std.httpserver` 路由/SSE/WebSocket 升级集成。

## 1. 目标

1. 新增纯 Auto 零 OS 模块 `stdlib/ace/asm/{netaddr,wsframe,httprouter}.at` 并接入 `stdlib_assembled_files()`。
2. 在 `av-core` / `native` / `collections-runtime`（`pio_net.rs` & `pio_linux_net.rs`）与 `tls-stream-provider` 实现 `platform.net.udp`、`platform.net.ipc`、`platform.net.dns`、`platform.net.tls_server` 原语及 Socket 选项，并封装为 `stdlib/ace/sys/{sysplat_netx,udp,ipc,dns}.at`（`stdlib_netx_files()`）及 `httpserver.at` 增量能力。
3. 编写 `docs/specs/stdlib/design/ace-net-extended.md`，同步 `ace-six-backend-matrix.md`、`stdlib_matrix_audit_1235.rs` 与 `gen_ace_stdlib_api_docs.py`。
4. 完成 Windows（AV + AC PE + A2R + 本地自签证书离线 TLS/mTLS/WS loopback）与 Linux VM（`visus@192.168.29.131` IPv4/IPv6 UDP + `AF_UNIX` UDS 探针）双端闭环验证。

## 2. 架构方案

- **分层与零污染**：`std.netaddr` / `std.wsframe` / `std.httprouter` 零 `sys.*` 依赖；OS 网络扩展按 `stdlib_netx_files()` 按需注入，受 `CAP_NET_UDP`、`CAP_NET_IPC`、`CAP_NET_DNS`、`CAP_NET_TLS_SERVER` 独立闸门控制。`MAX_TOTAL_HOST_IMPORTS = 64`、`audit_ordinary_pe_imports` 与 `audit_ordinary_net_pe_imports` 保持全绿。
- **跨平台 IPC 统一抽象**：Linux 使用直接 syscall（`SYS_SOCKET(AF_UNIX, SOCK_STREAM)` / `SYS_BIND` / `SYS_LISTEN` / `SYS_ACCEPT` / `SYS_CONNECT`），Windows 使用 `kernel32.dll` Named Pipe（`CreateNamedPipeW` / `ConnectNamedPipe` / `CreateFileW`），对上层暴露一致的 `ipc_listen` / `ipc_accept` / `ipc_connect` / `ipc_read` / `ipc_write` / `ipc_close` 句柄契约。
- **离线确定性测试**：DNS 测试优先覆盖 `localhost` / IPv4 / IPv6 loopback 解析，TLS 服务端/mTLS 测试使用进程内临时自签测试证书与本地 CA，绝不依赖外网。

## 3. 详细设计

### 3.1 纯 Auto 零 OS 模块（`stdlib/ace/asm/`）

1. **`std.netaddr`（`netaddr.at`）**：IPv4 与 IPv6（RFC 4291/5952 `::` 零压缩、`::ffff:a.b.c.d`）解析与规范格式化、`SocketAddr`（`ip:port` / `[ipv6]:port`）、CIDR 前缀匹配（`cidr_contains_v4` / `cidr_contains_v6`）及 loopback/private/link-local 判定。
2. **`std.wsframe`（`wsframe.at`）**：RFC 6455 `Sec-WebSocket-Accept` 计算、客户端掩码帧/服务端非掩码帧编解码（`TEXT`/`BINARY`/`CLOSE`/`PING`/`PONG`、7/16/64 位长度、close code 验证）。
3. **`std.httprouter`（`httprouter.at`）**：HTTP method + path 路由表（静态段、`:param` 捕获、`*wildcard` 后缀与 query 参数解析）、SSE 事件编码（`event:`/`id:`/`data:`/`retry:`）与 Keep-Alive 头处理。

### 3.2 Opt-in L1 OS 网络模块（`stdlib/ace/sys/`）

1. **`std.udp`（`udp.at`，`CAP_NET_UDP = "platform.net.udp"`）**：`udp_bind`（IPv4/IPv6）、`udp_local_port`、`udp_send_to`、`udp_recv_from`、`udp_set_opt`、`udp_close`。
2. **`std.ipc`（`ipc.at`，`CAP_NET_IPC = "platform.net.ipc"`）**：`ipc_listen`、`ipc_accept`、`ipc_connect`、`ipc_read`、`ipc_write`、`ipc_close`。
3. **`std.dns` & Socket 选项（`dns.at`，`CAP_NET_DNS = "platform.net.dns"`）**：`dns_resolve(host, family_hint, out_addrs)`、`tcp_set_nodelay`、`tcp_set_reuseaddr`、`tcp_shutdown` 与 IPv6 TCP loopback。
4. **TLS 服务端/mTLS/ALPN 与 `std.httpserver`**：在 `tls-stream-provider` 增加服务端 acceptor（PEM 证书/私钥、可选客户端 CA mTLS 校验、ALPN `http/1.1` 协商），并在 `httpserver.at` 接通 Keep-Alive、路由分发、SSE 推流与 WebSocket 升级辅助。

## 4. 验收标准

- `AC-1`: `std.netaddr`、`std.wsframe`、`std.httprouter` 在 AV、原生 AC PE（`<= 512 KiB`、零额外 DLL、零 `sys.*`）与 A2R（`rustc --edition 2021`）三端一致通过。
- `AC-2`: `std.udp`（IPv4 & IPv6 loopback 收发与对端地址回读、超时）与 `std.ipc`（Windows Named Pipe 双向收发与超时）在 AV 与 AC PE 通过，缺 `platform.net.udp` / `platform.net.ipc` 权限时稳定拒绝。
- `AC-3`: `std.dns` loopback/IPv4/IPv6 解析、TCP `TCP_NODELAY`/`SO_REUSEADDR`/`shutdown`、离线自签证书 TLS 服务端/mTLS/ALPN 握手与 HTTP 路由/SSE/WebSocket loopback 往返在 AV 与 AC PE 通过；`audit_ordinary_pe_imports`、`audit_ordinary_net_pe_imports` 与 `stdlib_matrix_audit_1235` 全绿。
- `AC-4`: Linux `collections-runtime` 在 `x86_64-unknown-linux-musl`（`panic="abort"`）零告警编译，并在 `visus@192.168.29.131` 实跑验证 Linux IPv4/IPv6 UDP loopback 与 `AF_UNIX` UDS 双向通信（不放入 Windows 默认 `cargo t`）。
- `AC-5`: 完成 `docs/specs/stdlib/design/ace-net-extended.md`，同步 `ace-six-backend-matrix.md` 与 `gen_ace_stdlib_api_docs.py --check`（exit 0），`ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x` 全绿，新增单测均 `<= 10.0s`。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1242/auto-lang`（分支 `plan-1242-dev`）及 `D:/autostack/plan-artifacts/plan-1242/`。
- [x] `T-02`: (`work`) 实现纯 Auto 零 OS 模块 `stdlib/ace/asm/{netaddr,wsframe,httprouter}.at` 并接入 `stdlib_assembled_files()`。
- [x] `T-03`: (`work`) 在 `av-core` / `native` / `collections-runtime`（`pio_net.rs` & `pio_linux_net.rs`）与 `tls-stream-provider` 实现 UDP、IPC（Named Pipe / `AF_UNIX`）、DNS、Socket 选项与 TLS 服务端/mTLS/ALPN。
- [x] `T-04`: (`work`) 实现 `stdlib/ace/sys/{sysplat_netx,udp,ipc,dns}.at`（`stdlib_netx_files()`）并扩展 `httpserver.at`；编写 `ace-net-extended.md`、更新六端矩阵与 `stdlib_matrix_audit_1235.rs` 并重生成 API 手册。
- [x] `T-05`: (`work`) 编写并跑通 `experimental/ace/crates/av/tests/cases/net_extended_1242.rs`（AV + AC PE + A2R + 权限负控）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 验证 `x86_64-unknown-linux-musl` 零告警编译并在 `visus@192.168.29.131` 实跑 Linux UDP/UDS 探针，跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1242` 并同步 Design 74 & Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1242` | `plan_revision: 1` | `outcome: pass`
- `stage: review+merge` | `commit: fcf46c68b8bf20e9af77eec9f4c91739b4cc92dd` | `outcome: pass`
  - `cargo test -p ace-tls-stream-provider`: `1 passed; 0 failed` (`tls_server_alpn_and_mtls_roundtrip`).
  - `net_extended_1242`: V-01 (`AV+AC+A2R PASS pe_bytes=418816 elapsed=4.594s`), V-02 (`AV+denial+AC PE PASS pe_bytes=191488 elapsed=2.229s`), V-03 (`TLS server + SSE/WS loopback PASS elapsed=2.684s`).
  - `stdlib_matrix_audit_1235`: V-01/V-02/V-03 PASS (`modules=80`), `ace-core stdlib::tests`: `4 passed; 0 failed`.
  - `gen_ace_stdlib_api_docs.py --check`: exit 0 (`84076 bytes`).
  - `x86_64-unknown-linux-musl` (`panic="abort"`): 0 warnings; `probe_1242` (SHA256 `B1A992CD39807C9C777C577CD56530845EC199753448811EB6B93E22EEC8F738`) on `visus@192.168.29.131` -> `NETX_LINUX_1242_OK udp4=PING4 udp6=PING6 uds=UDS_OK dns4=127.0.0.1 dns6=::1` (`RC=0`).
  - `cargo t ace-stdlib ace-a2x`: `PASS: ace-stdlib`; `ace-a2x`: `443 passed, 15 skipped` (`exit: 0`, MSVC `vctip.exe` telemetry daemon `descendants live after workload exit` environment attribution).
  - Spec SHA256: `ace-net-extended.md` = `FA2348643FB89023409854D89B4AEE03DA2B2B6462FD3F781A8D6B8BEC9557D4`; `ace-six-backend-matrix.md` = `01F65D23FA8D609F3CCABB17EC4AA75222C112B0109663CF5BC2CCE18C8FB302`; `ace-stdlib-api-reference.md` = `51090E41D4F3587439CF2937BF6ADEFD8010452754DF6DE49F052C2F61D463AA`.
