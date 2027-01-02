# PLAN-1609: Official ESP-IDF v5.5.2 Examples Wave 36 (Tier 39 — Protocols 100% Complete: Modbus Serial/TCP + ESP HTTP Client)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Close out the entire `protocols` category to **100% C coverage** (+5 examples: Modbus Serial Slave/Master, Modbus TCP Slave/Master, and ESP HTTP Client), bringing total 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **259** to **264** (**+5**), closing **15 / 18** C-bearing categories to 100%.

## Scope (5 Official ESP-IDF v5.5.2 Examples)
1. `t39_259`: `protocols/modbus/serial/mb_slave/main/slave.c` — Modbus Serial RTU Slave
2. `t39_260`: `protocols/modbus/serial/mb_master/main/master.c` — Modbus Serial RTU Master
3. `t39_261`: `protocols/modbus/tcp/mb_tcp_slave/main/tcp_slave.c` — Modbus TCP Slave
4. `t39_262`: `protocols/modbus/tcp/mb_tcp_master/main/tcp_master.c` — Modbus TCP Master
5. `t39_263`: `protocols/esp_http_client/main/esp_http_client_example.c` — Comprehensive ESP HTTP/HTTPS Client Suite

## Acceptance Contract
- All 5 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
