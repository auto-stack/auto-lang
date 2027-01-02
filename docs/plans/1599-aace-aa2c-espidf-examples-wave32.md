# PLAN-1599: Official ESP-IDF v5.5.2 Examples Wave 32 (Tier 35, Examples #221–#231 — 6 Categories to 100%)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1599-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1599/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1599`

## Goal

Expand 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 coverage from **221** to **232** verified official examples (**+11**), closing out **6 entire categories to 100% C completion**: `custom_bootloader` (4/4), `phy` (1/1), `security` (all remaining 2/2), `zigbee` (all remaining 1/1), `network` (all remaining 2/2), and `mesh` (all remaining 1/1), with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example.

## Wave 32 Roster (Tier 35 — Examples #221–#231)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 221 | `t35_221` | `custom_bootloader` | `custom_bootloader/bootloader_extra_dir/main/bootloader_hooks_example_main.c` | Custom Bootloader Extra Component Dir App Entry |
| 222 | `t35_222` | `custom_bootloader` | `custom_bootloader/bootloader_hooks/main/bootloader_hooks_example_main.c` | Custom Bootloader Hooks App Entry |
| 223 | `t35_223` | `custom_bootloader` | `custom_bootloader/bootloader_multiboot/main/bootloader_multiboot_example_main.c` | Custom Bootloader Multiboot App Entry |
| 224 | `t35_224` | `custom_bootloader` | `custom_bootloader/bootloader_override/main/bootloader_override_example_main.c` | Custom Bootloader Override App Entry |
| 225 | `t35_225` | `phy` | `phy/cert_test/main/cert_test.c` | RF Certification Test Console (NVS, UART REPL, PHY/BLE-DTM cmd registration, Wi-Fi/BT menu) |
| 226 | `t35_226` | `security` | `security/tee/tee_attestation/main/app_main.c` | ESP-TEE Entity Attestation Token Generation (nonce, client ID, PSA cert ref, token dump) |
| 227 | `t35_227` | `security` | `security/tee/tee_secure_ota/main/app_main.c` | ESP-TEE Secure OTA Console (NVS retry, Wi-Fi PS none, `tee_ota`/`user_ota` REPL cmds) |
| 228 | `t35_228` | `zigbee` | `zigbee/light_sample/HA_on_off_switch/main/esp_zb_switch.c` | Zigbee HA On/Off Switch Coordinator (BDB formation/steering, device annce, match/bind & toggle) |
| 229 | `t35_229` | `network` | `network/bridge/main/bridge_example_main.c` | L2 Ethernet + Wi-Fi AP Bridge (multi-port netif glue, promiscuous mode, ETH/IP events, console) |
| 230 | `t35_230` | `network` | `network/sta2eth/main/sta2eth_main.c` | Wi-Fi STA-to-Wired Bridge (reset-reason provisioning vs bridge mode, GPIO ISR, packet spoof) |
| 231 | `t35_231` | `mesh` | `mesh/ip_internal_network/main/mesh_main.c` | Wi-Fi Mesh IP Internal Network (mesh config, full mesh/IP event dispatch, route-table & keypress RX) |
