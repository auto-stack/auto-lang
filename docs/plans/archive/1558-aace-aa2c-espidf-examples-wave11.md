# PLAN-1558: Official ESP-IDF v5.5.2 Examples Wave 11 (Tier 14 — High-Value New Categories: ESP-NOW, Native HTTPS OTA, HMAC NVS Encryption, Zigbee 3.0 Gateway, OpenThread CLI, Ethernet 802.1Q VLAN & Wi-Fi Mesh)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **73 → 80** verified official examples (opening **5 new ESP-IDF categories**: `zigbee`, `openthread`, `network`, `mesh`, and HMAC NVS security!) by adding **7 Tier 14 high-value examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave11.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 73 | `wifi/espnow/main/espnow_example_main.c` | ESP-NOW peer-to-peer wireless: NVS retry, LR Wi-Fi, CRC16 prepare/parse, broadcast→peer-add→magic-number master election→unicast countdown & deinit |
| 74 | `system/ota/native_ota_example/main/native_ota_example.c` | Native chunked HTTPS OTA: SHA-256 hex dumps, `PENDING_VERIFY` GPIO diagnostic → cancel rollback, chunked read, version & invalid-app check, `ota_begin`/`write`/`end`/`set_boot`/`restart` |
| 75 | `security/nvs_encryption_hmac/main/main.c` | Hardware HMAC-protected NVS encryption: default security scheme, `read_security_cfg_v2`, `secure_init_partition("custom_nvs")`, typed R/W (`u8`/`i8`/`u16`/`u32`/`i32`/`str`) & encrypted partition hexdump |
| 76 | `zigbee/esp_zigbee_gateway/main/esp_zigbee_gateway.c` | Zigbee 3.0 Coordinator/Gateway (`zigbee/`): Wi-Fi+802.15.4 coexist, HA Basic+Identify clusters, full BDB/ZDO signal state machine (`SKIP_STARTUP`, `FIRST_START`, `FORMATION`, `STEERING`, `DEVICE_ANNCE`, `PERMIT_JOIN`, `PRODUCTION_CONFIG`) |
| 77 | `openthread/ot_cli/main/esp_ot_cli.c` | OpenThread IEEE 802.15.4 CLI (`openthread/`): `eventfd` (`max_fds=3`), console start, native radio/host/port stack start, CLI extension & network auto-start |
| 78 | `network/vlan_support/main/vlan_support_main.c` | Ethernet 802.1Q Multi-VLAN + NAPT (`network/`): untagged (`0xFFF`) + VLAN 100 + extra VLAN 200 static IP netifs, VLAN event-group sync (`VLAN_IF_UP_BIT \| EXTRA_VLAN_IF_UP_BIT`) & NAPT enable |
| 79 | `mesh/manual_networking/main/mesh_main.c` | ESP-WIFI-MESH Manual Networking (`mesh/`): pure-Auto AP-scan parent selection (`ie_len`, `layer_cap`, `assoc`, `rssi > -70`, `NODE`/`LEAF`/`ROOT`), 12-way `mesh_event_handler` & `ASSOC_TOOMANY` re-scan |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–11 regression passes cleanly (**82/82 tests** covering **80 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1558.md`, plan archived to `docs/plans/archive/1558-aace-aa2c-espidf-examples-wave11.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
