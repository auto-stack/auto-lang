# PLAN-1615: Official ESP-IDF v5.5.2 Examples Wave 42 (Tier 45 — Bluetooth NimBLE Part 1, 19 Examples)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Build reusable official-header NimBLE 4-way parity harness (`crates/a2x-c/tests/espidf_wave_common/bt_nimble.rs`) and expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **325** to **344** (**+19** NimBLE examples, covering half of all remaining NimBLE projects).

## Scope (19 Official ESP-IDF v5.5.2 NimBLE Examples)
1. `t45_325`: `bluetooth/nimble/ble_ancs/main/main.c`
2. `t45_326`: `bluetooth/nimble/ble_chan_sound_initiator/main/main.c`
3. `t45_327`: `bluetooth/nimble/ble_chan_sound_reflector/main/main.c`
4. `t45_328`: `bluetooth/nimble/ble_cte/ble_periodic_adv_with_cte/main/main.c`
5. `t45_329`: `bluetooth/nimble/ble_cte/ble_periodic_sync_with_cte/main/main.c`
6. `t45_330`: `bluetooth/nimble/ble_cts/cts_cent/main/main.c`
7. `t45_331`: `bluetooth/nimble/ble_cts/cts_prph/main/main.c`
8. `t45_332`: `bluetooth/nimble/ble_dynamic_service/main/main.c`
9. `t45_333`: `bluetooth/nimble/ble_enc_adv_data/enc_adv_data_cent/main/main.c`
10. `t45_334`: `bluetooth/nimble/ble_enc_adv_data/enc_adv_data_prph/main/main.c`
11. `t45_335`: `bluetooth/nimble/ble_gattc_gatts_coex/main/main.c`
12. `t45_336`: `bluetooth/nimble/ble_htp/htp_cent/main/main.c`
13. `t45_337`: `bluetooth/nimble/ble_htp/htp_prph/main/main.c`
14. `t45_338`: `bluetooth/nimble/ble_l2cap_coc/coc_blecent/main/main.c`
15. `t45_339`: `bluetooth/nimble/ble_l2cap_coc/coc_bleprph/main/main.c`
16. `t45_340`: `bluetooth/nimble/ble_multi_adv/main/main.c`
17. `t45_341`: `bluetooth/nimble/ble_multi_conn/ble_multi_conn_cent/main/main.c`
18. `t45_342`: `bluetooth/nimble/ble_multi_conn/ble_multi_conn_prph/main/main.c`
19. `t45_343`: `bluetooth/nimble/ble_pawr_adv/ble_pawr_adv/main/main.c`

## Acceptance Contract
- All 19 examples compile unmodified against the real official ESP-IDF v5.5.2 NimBLE header tree and pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
