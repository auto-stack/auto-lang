# PLAN-1565: Official ESP-IDF v5.5.2 Examples Wave 16 (Tier 19 — ESP-WIFI-MESH Internal Communication [New Category #18: `mesh/`], MQTT v5.0 Client, POSIX/VFS EventFD + Select, Custom Base MAC Address, LittleFS Filesystem, ESP32-P4 BitScrambler 8x8 Bit-Matrix DMA & Concurrent Wi-Fi SoftAP+STA NAPT)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **108 → 115** verified official examples and **17 → 18 top-level categories** (opening `mesh/`), adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave16.rs`:

1. `t19_108`: `mesh/internal_communication/main/mesh_main.c` (**New Category #18: `mesh/`** — ESP-WIFI-MESH self-organizing tree/chain mesh, root/layer-2 parent-child events, routing table management, P2P TX/RX light control frames)
2. `t19_109`: `protocols/mqtt5/main/app_main.c` (MQTT v5.0 client: connection/publish/subscribe/unsubscribe/disconnect properties, user property list, QoS 0/1/2 + shared subscription + response topic & correlation data)
3. `t19_110`: `system/eventfd/main/eventfd_example.c` (POSIX/VFS `eventfd` + `select()` multi-source wakeup: GPTimer ISR eventfd + worker thread progress eventfd + select timeout telemetry)
4. `t19_111`: `system/base_mac_address/main/base_mac_address_example_main.c` (Custom Base MAC Address derivation: eFuse BLK3 fallback to BLK0 factory MAC, STA/SoftAP/BT/ETH MAC derivation, ETH overwrite + IEEE 802.15.4 EUI-64)
5. `t19_112`: `storage/littlefs/main/esp_littlefs_example.c` (LittleFS embedded flash filesystem: `esp_vfs_littlefs_register`, partition info, POSIX `fopen`/`fprintf`/`stat`/`unlink`/`rename`/`fgets`, flashed `example.txt` readback & unmount)
6. `t19_113`: `peripherals/bitscrambler/main/bitscrambler_example_main.c` (ESP32-P4 BitScrambler programmable DMA bitstream engine: `bitscrambler_loopback_create`/`load_program`/`run`/`free`, 8×8 bit-matrix transpose across 40-byte test vectors)
7. `t19_114`: `wifi/softap_sta/main/softap_sta.c` (Concurrent Wi-Fi SoftAP + Station dual-mode: `WIFI_MODE_APSTA`, event group wait, STA→AP DNS forwarding via DHCPS option, default netif + `esp_netif_napt_enable`)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–16 regression passes cleanly (**117/117 tests** covering **115 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1565.md`, plan archived to `docs/plans/archive/1565-aace-aa2c-espidf-examples-wave16.md`, merged `--ff-only` to `master`, worktree cleaned up.
