# PLAN-1620: Official ESP-IDF v5.5.2 Examples Wave 47 (Tier 50 — GRAND FINALE: Final 15 Classic BT / Coex / Blufi / HID / HCI Examples -> 100.0% ALL 418 Official C Projects!)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding official ESP-IDF v5.5.2 examples from **409** to **424** (**+15**), **closing `bluetooth` to 100% (111/111) AND ALL 418 / 418 official ESP-IDF v5.5.2 C example projects (19/19 C-bearing categories) to 100.0%**!

## Scope (Final 15 Official ESP-IDF v5.5.2 Bluetooth Examples)
1. `t50_409`: `bluetooth/bluedroid/classic_bt/bt_l2cap_server/main/main.c`
2. `t50_410`: `bluetooth/bluedroid/classic_bt/bt_spp_acceptor/main/main.c`
3. `t50_411`: `bluetooth/bluedroid/classic_bt/bt_spp_initiator/main/main.c`
4. `t50_412`: `bluetooth/bluedroid/classic_bt/bt_spp_vfs_acceptor/main/main.c`
5. `t50_413`: `bluetooth/bluedroid/classic_bt/bt_spp_vfs_initiator/main/main.c`
6. `t50_414`: `bluetooth/bluedroid/classic_bt/hfp_ag/main/main.c`
7. `t50_415`: `bluetooth/bluedroid/classic_bt/hfp_hf/main/main.c`
8. `t50_416`: `bluetooth/bluedroid/coex/a2dp_gatts_coex/main/main.c`
9. `t50_417`: `bluetooth/bluedroid/coex/gattc_gatts_coex/main/gattc_gatts_coex.c`
10. `t50_418`: `bluetooth/blufi/main/blufi_example_main.c`
11. `t50_419`: `bluetooth/esp_hid_device/main/esp_hid_device_main.c`
12. `t50_420`: `bluetooth/esp_hid_host/main/esp_hid_host_main.c`
13. `t50_421`: `bluetooth/hci/ble_adv_scan_combined/main/app_bt.c`
14. `t50_422`: `bluetooth/hci/controller_hci_uart_esp32/main/controller_hci_uart_demo.c`
15. `t50_423`: `bluetooth/hci/controller_hci_uart_esp32c3_and_esp32s3/main/main.c`

## Acceptance Contract
- All 15 examples compile unmodified against the real official ESP-IDF v5.5.2 Bluetooth/HID header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
