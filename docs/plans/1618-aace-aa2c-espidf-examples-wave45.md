# PLAN-1618: Official ESP-IDF v5.5.2 Examples Wave 45 (Tier 48 — Bluedroid BLE Part 1: 15 Examples)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Build reusable official-header Bluedroid 4-way parity harness (`crates/a2x-c/tests/espidf_wave_common/bt_bluedroid.rs`) and expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **379** to **394** (**+15**).

## Scope (15 Official ESP-IDF v5.5.2 Bluedroid BLE Examples)
1. `t48_379`: `bluetooth/ble_get_started/bluedroid/Bluedroid_GATT_Server/main/main.c`
2. `t48_380`: `bluetooth/bluedroid/ble/ble_ancs/main/ble_ancs_demo.c`
3. `t48_381`: `bluetooth/bluedroid/ble/ble_compatibility_test/main/ble_compatibility_test.c`
4. `t48_382`: `bluetooth/bluedroid/ble/ble_eddystone_receiver/main/esp_eddystone_demo.c`
5. `t48_383`: `bluetooth/bluedroid/ble/ble_hid_device_demo/main/ble_hidd_demo_main.c`
6. `t48_384`: `bluetooth/bluedroid/ble/ble_ibeacon/main/ibeacon_demo.c`
7. `t48_385`: `bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_cent/main/ble_multiconn_cent_demo.c`
8. `t48_386`: `bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_prph/main/ble_multiconn_prph_demo.c`
9. `t48_387`: `bluetooth/bluedroid/ble/ble_spp_client/main/spp_client_demo.c`
10. `t48_388`: `bluetooth/bluedroid/ble/ble_spp_server/main/ble_spp_server_demo.c`
11. `t48_389`: `bluetooth/bluedroid/ble/ble_throughput/throughput_client/main/example_ble_client_throughput.c`
12. `t48_390`: `bluetooth/bluedroid/ble/ble_throughput/throughput_server/main/example_ble_server_throughput.c`
13. `t48_391`: `bluetooth/bluedroid/ble/gatt_client/main/gattc_demo.c`
14. `t48_392`: `bluetooth/bluedroid/ble/gatt_security_client/main/example_ble_sec_gattc_demo.c`
15. `t48_393`: `bluetooth/bluedroid/ble/gatt_security_server/main/example_ble_sec_gatts_demo.c`

## Acceptance Contract
- All 15 examples compile unmodified against the real official ESP-IDF v5.5.2 Bluedroid header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
