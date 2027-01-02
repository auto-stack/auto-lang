# PLAN-1617: Official ESP-IDF v5.5.2 Examples Wave 44 (Tier 47 — ESP-BLE-Mesh Finale: ALL 16 Examples, Closes ESP-BLE-Mesh to 100%)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Build reusable official-header ESP-BLE-Mesh 4-way parity harness (`crates/a2x-c/tests/espidf_wave_common/bt_ble_mesh.rs`) and expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **363** to **379** (**+16**), **closing ALL 16/16 official `bluetooth/esp_ble_mesh/*` examples to 100%** (leaving only 45 Bluedroid/HCI/HID/Blufi projects!).

## Scope (ALL 16 Official ESP-IDF v5.5.2 ESP-BLE-Mesh Examples)
1. `t47_363`: `bluetooth/esp_ble_mesh/aligenie_demo/main/aligenie_demo.c`
2. `t47_364`: `bluetooth/esp_ble_mesh/directed_forwarding/df_client/main/main.c`
3. `t47_365`: `bluetooth/esp_ble_mesh/directed_forwarding/df_server/main/main.c`
4. `t47_366`: `bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_client/main/main.c`
5. `t47_367`: `bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_server/main/main.c`
6. `t47_368`: `bluetooth/esp_ble_mesh/onoff_models/onoff_client/main/main.c`
7. `t47_369`: `bluetooth/esp_ble_mesh/onoff_models/onoff_server/main/main.c`
8. `t47_370`: `bluetooth/esp_ble_mesh/provisioner/main/main.c`
9. `t47_371`: `bluetooth/esp_ble_mesh/remote_provisioning/rpr_client/main/main.c`
10. `t47_372`: `bluetooth/esp_ble_mesh/remote_provisioning/rpr_server/main/main.c`
11. `t47_373`: `bluetooth/esp_ble_mesh/remote_provisioning/unprov_dev/main/main.c`
12. `t47_374`: `bluetooth/esp_ble_mesh/sensor_models/sensor_client/main/main.c`
13. `t47_375`: `bluetooth/esp_ble_mesh/sensor_models/sensor_server/main/main.c`
14. `t47_376`: `bluetooth/esp_ble_mesh/vendor_models/vendor_client/main/main.c`
15. `t47_377`: `bluetooth/esp_ble_mesh/vendor_models/vendor_server/main/main.c`
16. `t47_378`: `bluetooth/esp_ble_mesh/wifi_coexist/main/main.c`

## Acceptance Contract
- All 16 examples compile unmodified against the real official ESP-IDF v5.5.2 ESP-BLE-Mesh header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
