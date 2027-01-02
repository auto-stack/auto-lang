# PLAN-1619: Official ESP-IDF v5.5.2 Examples Wave 46 (Tier 49 — Bluedroid BLE 5.0 / Host-Only / Classic BT Part 1: 15 Examples — 400-Example Milestone!)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding official ESP-IDF v5.5.2 examples from **394** to **409** (**+15**, crossing the **400-example milestone**!), leaving only the final 15 examples (Wave 47) to reach **100.0% (418/418)**!

## Scope (15 Official ESP-IDF v5.5.2 Bluedroid BLE/BLE5.0/Host-Only/Classic BT Examples)
1. `t49_394`: `bluetooth/bluedroid/ble/gatt_server/main/gatts_demo.c`
2. `t49_395`: `bluetooth/bluedroid/ble/gatt_server_service_table/main/gatts_table_creat_demo.c`
3. `t49_396`: `bluetooth/bluedroid/ble/gattc_multi_connect/main/gattc_multi_connect.c`
4. `t49_397`: `bluetooth/bluedroid/ble_50/ble50_security_client/main/ble50_sec_gattc_demo.c`
5. `t49_398`: `bluetooth/bluedroid/ble_50/ble50_security_server/main/ble50_sec_gatts_demo.c`
6. `t49_399`: `bluetooth/bluedroid/ble_50/ble50_throughput/throughput_client/main/example_ble_client_throughput.c`
7. `t49_400`: `bluetooth/bluedroid/ble_50/ble50_throughput/throughput_server/main/example_ble_server_throughput.c`
8. `t49_401`: `bluetooth/bluedroid/ble_50/multi-adv/main/multi_adv_demo.c`
9. `t49_402`: `bluetooth/bluedroid/ble_50/periodic_adv/main/periodic_adv_demo.c`
10. `t49_403`: `bluetooth/bluedroid/bluedroid_host_only/bluedroid_host_only_uart/main/main.c`
11. `t49_404`: `bluetooth/bluedroid/classic_bt/a2dp_sink/main/main.c`
12. `t49_405`: `bluetooth/bluedroid/classic_bt/a2dp_source/main/main.c`
13. `t49_406`: `bluetooth/bluedroid/classic_bt/bt_discovery/main/main.c`
14. `t49_407`: `bluetooth/bluedroid/classic_bt/bt_hid_mouse_device/main/main.c`
15. `t49_408`: `bluetooth/bluedroid/classic_bt/bt_l2cap_client/main/main.c`

## Acceptance Contract
- All 15 examples compile unmodified against the real official ESP-IDF v5.5.2 Bluedroid header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
