# PLAN-1608: Official ESP-IDF v5.5.2 Examples Wave 35 (Tier 38 — Wi-Fi 100% Complete + Protocols UDP Multicast & SMTP)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Close out the entire `wifi` category to **100% C coverage** (+3 examples: `roaming/roaming_11kvr`, `wifi_aware/nan_console`, `ftm`) and advance `protocols` (+2 examples: `sockets/udp_multicast`, `smtp_client`), bringing total 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **254** to **259** (**+5**).

## Scope (5 Official ESP-IDF v5.5.2 Examples)
1. `t38_254`: `wifi/roaming/roaming_11kvr/main/roaming_example.c` — 802.11k/v/r Roaming (RRM Neighbor Report + WNM BTM Query + RSSI Low Trigger)
2. `t38_255`: `wifi/wifi_aware/nan_console/main/nan_main.c` — Wi-Fi Aware (NAN) Discovery, Follow-up, Datapath & Ping Console REPL
3. `t38_256`: `wifi/ftm/main/ftm_main.c` — Wi-Fi Fine Timing Measurement (FTM) Initiator/Responder Console REPL
4. `t38_257`: `protocols/sockets/udp_multicast/main/udp_multicast_example_main.c` — IPv4/IPv6 UDP Multicast Send/Receive Socket Loop
5. `t38_258`: `protocols/smtp_client/main/smtp_client_example_main.c` — mbedTLS STARTTLS SMTP Email Client with Base64 Attachment

## Acceptance Contract
- All 5 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
