# PLAN-1616: Official ESP-IDF v5.5.2 Examples Wave 43 (Tier 46 — Bluetooth NimBLE Finale, 19 Examples, Closes NimBLE to 100%)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **344** to **363** (**+19**), **closing ALL 41/41 official NimBLE examples to 100%** (leaving only 16 `esp_ble_mesh` + 45 `bluedroid`/HCI/HID/Blufi = 61 Bluetooth examples!).

## Scope (Final 19 Official ESP-IDF v5.5.2 NimBLE Examples)
1. `t46_344`: `bluetooth/nimble/ble_pawr_adv/ble_pawr_sync/main/main.c`
2. `t46_345`: `bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_adv_conn/main/main.c`
3. `t46_346`: `bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_sync_conn/main/main.c`
4. `t46_347`: `bluetooth/nimble/ble_periodic_adv/main/main.c`
5. `t46_348`: `bluetooth/nimble/ble_periodic_sync/main/main.c`
6. `t46_349`: `bluetooth/nimble/ble_phy/phy_cent/main/main.c`
7. `t46_350`: `bluetooth/nimble/ble_phy/phy_prph/main/main.c`
8. `t46_351`: `bluetooth/nimble/ble_proximity_sensor/proximity_sensor_cent/main/main.c`
9. `t46_352`: `bluetooth/nimble/ble_proximity_sensor/proximity_sensor_prph/main/main.c`
10. `t46_353`: `bluetooth/nimble/ble_spp/spp_client/main/main.c`
11. `t46_354`: `bluetooth/nimble/blecent/main/main.c`
12. `t46_355`: `bluetooth/nimble/blecsc/main/main.c`
13. `t46_356`: `bluetooth/nimble/blemesh/main/app_mesh.c`
14. `t46_357`: `bluetooth/nimble/bleprph/main/main.c`
15. `t46_358`: `bluetooth/nimble/bleprph_host_only/main/main.c`
16. `t46_359`: `bluetooth/nimble/bleprph_wifi_coex/main/main.c`
17. `t46_360`: `bluetooth/nimble/power_save/main/main.c`
18. `t46_361`: `bluetooth/nimble/throughput_app/blecent_throughput/main/main.c`
19. `t46_362`: `bluetooth/nimble/throughput_app/bleprph_throughput/main/main.c`

## Acceptance Contract
- All 19 examples compile unmodified against the real official ESP-IDF v5.5.2 NimBLE header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
