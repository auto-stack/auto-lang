# PLAN-1607: Official ESP-IDF v5.5.2 Examples Wave 34 (Tier 37, Examples #246–#253 — 250-Example Milestone!)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1607-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1607/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1607`

## Goal

Expand 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 coverage from **246** to **254** verified official examples (**+8**, crossing the **250-Example Milestone**!), covering 7 `protocols` HTTP/HTTPS/WSS/ICMPv6 examples plus `wifi/itwt`, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example.

## Wave 34 Roster (Tier 37 — Examples #246–#253)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 246 | `t37_246` | `protocols` | `protocols/http_server/file_serving/main/main.c` | HTTP File Server Startup (`/data` mount + server start) |
| 247 | `t37_247` | `protocols` | `protocols/http_server/advanced_tests/main/main.c` | HTTP Server Advanced Tests (Wi-Fi connect/disconnect start/stop) |
| 248 | `t37_248` | `protocols` | `protocols/http_server/restful_server/main/esp_rest_main.c` | RESTful Server (mDNS + NetBIOS + SPIFFS web mount + REST server) |
| 249 | `t37_249` | `protocols` | `protocols/https_server/wss_server/main/wss_server_example.c` | WSS Echo Server (SSL cert/key, keep-alive engine, WS frames & async broadcast) |
| 250 | `t37_250` | `protocols` | `protocols/https_request/main/https_request_example_main.c` | HTTPS Request (NVS time sync, CRT bundle, CA cert buf, global CA store, ciphersuites) |
| 251 | `t37_251` | `protocols` | `protocols/http_server/async_handlers/main/main.c` | HTTP Async Request Handlers (worker pool, counting sem, `/`, `/long`, `/quick`) |
| 252 | `t37_252` | `protocols` | `protocols/sockets/icmpv6_ping/main/icmpv6_ping.c` | Raw ICMPv6 Ping (`getaddrinfo`, `sendmsg`/`recvmsg` hop limit, IPv6 scope matching) |
| 253 | `t37_253` | `wifi` | `wifi/itwt/main/itwt_main.c` | Wi-Fi 6 Individual TWT (11ax HE20 setup/teardown/suspend/probe + console REPL) |
