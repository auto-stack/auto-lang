# ACE Extended Networking, Pure-Auto Address/WS/Router, IPC, DNS & TLS Server Spec (PLAN-1242)

## 1. Scope & Module Architecture

`PLAN-1242` extends ACE's networking stack across two strict isolation tiers:

1. **Pure-Auto Zero-OS (`stdlib_assembled_files`, `std.*`)**:
   - `std.netaddr`: IPv4 & IPv6 parser/formatter (`ipv4_parse`, `ipv4_format`, `ipv4_is_loopback`, `ipv4_is_private`, `ipv4_is_link_local`, `ipv6_parse`, `ipv6_format`, `ipv6_is_loopback`, `ipv6_is_link_local`, `ipv6_is_unique_local`, `sockaddr_parse`, `sockaddr_format`, `cidr_contains_v4`, `cidr_contains_v6`).
   - `std.wsframe`: RFC 6455 WebSocket handshake (`ws_accept_key` using inline SHA-1 + Base64) and binary/text frame codec (`ws_encode_frame`, `ws_decode_frame`, `ws_is_valid_close_code`, `ws_encode_close`, `ws_close_code` with 16-bit split arithmetic avoiding `i32` overflow).
   - `std.httprouter`: `router_new`, `router_add`, `router_match` (exact, `:param`, `*wildcard`), `query_get`, `http_should_keep_alive`, `sse_format_event`, `sse_parse_data_line`.
   - Zero `sys.*`, zero `platform.*`, `<= 512 KiB` bare-metal PE, full AV / AC / A2R parity.

2. **Opt-in Network Extension (`stdlib_netx_files`, `std.sysplat_netx`, `std.udp`, `std.ipc`, `std.dns`) & `std.httpserver` extensions**:
   - Only assembled when consumer names `std.udp`, `std.ipc`, `std.dns`, or `std.sysplat_netx` (preserving `MAX_PLATFORM_IMPORTS = 16` per `MirModule`; `sysplat_netx.at` uses exactly 11 `platform.net.*` imports).
   - `std.udp`: IPv4/IPv6 UDP sockets (`udp_bind`, `udp_local_port`, `udp_send_bytes`, `udp_recv_bytes`, `udp_set_broadcast`, `udp_set_reuseaddr`, `udp_close`).
   - `std.ipc`: Local IPC (`ipc_listen`, `ipc_accept`, `ipc_connect`, `ipc_read_bytes`, `ipc_write_bytes`, `ipc_close`), backed by Win32 Named Pipes (`\\.\pipe\<name>`) and Linux `AF_UNIX` (`SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC`, `/tmp/<name>`).
   - `std.dns`: `dns_resolve(host, family_hint)` and socket options (`tcp_set_nodelay`, `tcp_set_reuseaddr`, `tcp_shutdown`) plus TLS server/mTLS/ALPN (`tls_server_open`, `tls_server_port`, `tls_server_accept`, `tls_server_close`).
   - `std.httpserver`: `http_send_keep_alive`, `http_send_sse_chunk`, `http_ws_upgrade_response`.

## 2. Capability & PE Import Gate

- Ordinary programs never inherit `platform.net.*` or `ws2_32.dll` / `advapi32.dll` / `bcrypt.dll` / `kernel32` Named Pipe imports.
- Opt-in AC PE binaries are audited by `audit_ordinary_netx_pe_imports`, extending `ALLOWED_ORDINARY_WS2_32_IMPORTS` with `sendto`, `recvfrom`, `getsockname`, `setsockopt`, `shutdown`, `getaddrinfo`, `freeaddrinfo`, `inet_ntop`.
