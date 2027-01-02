//! PLAN-1615: Official ESP-IDF v5.5.2 Examples Wave 42 (Tier 45 — Bluetooth NimBLE Part 1, 19 Examples)
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use espidf_wave_common::bt_nimble::run_nimble_parity_case;

const PLAN: &str = "plan-1615";

// #325: bluetooth/nimble/ble_ancs/main/main.c
#[test]
fn t45_325_bt_nimble_ble_ancs() {
    run_nimble_parity_case(
        PLAN, "t45_325_bt_nimble_ble_ancs", "bluetooth/nimble/ble_ancs/main/main.c",
        "bt_nimble_ancs", "nimble_ancs_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble-ancs\nstore:init\nnimble:freertos_init\nI NimBLE_ANCS: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #326: bluetooth/nimble/ble_chan_sound_initiator/main/main.c
#[test]
fn t45_326_bt_nimble_cs_initiator() {
    run_nimble_parity_case(
        PLAN, "t45_326_bt_nimble_cs_initiator", "bluetooth/nimble/ble_chan_sound_initiator/main/main.c",
        "bt_nimble_cs_init", "nimble_cs_init_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble_ble_channel_sounding\nstore:init\nnimble:freertos_init\nI NimBLE_RAS_INITIATOR: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #327: bluetooth/nimble/ble_chan_sound_reflector/main/main.c
#[test]
fn t45_327_bt_nimble_cs_reflector() {
    run_nimble_parity_case(
        PLAN, "t45_327_bt_nimble_cs_reflector", "bluetooth/nimble/ble_chan_sound_reflector/main/main.c",
        "bt_nimble_cs_refl", "nimble_cs_refl_run",
        r#"printf("nvs:init\nnimble:init\ngatt:custom_init\ngap:name=nimble-ble_chan_reflector\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_CHAN_REFLECTOR: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #328: bluetooth/nimble/ble_cte/ble_periodic_adv_with_cte/main/main.c
#[test]
fn t45_328_bt_nimble_cte_per_adv() {
    run_nimble_parity_case(
        PLAN, "t45_328_bt_nimble_cte_per_adv", "bluetooth/nimble/ble_cte/ble_periodic_adv_with_cte/main/main.c",
        "bt_nimble_cte_adv", "nimble_cte_adv_run",
        r#"printf("nvs:init\nnimble:init\nI CTE_ADV_EXAMPLE: DF_LOGO\nI CTE_ADV_EXAMPLE: DIRECTION_FINDING Example Periodic Adv AOA Mode\ngap:name=Periodic ADV with CTE\nnimble:freertos_init\nI CTE_ADV_EXAMPLE: BLE Host Task Started\nnimble:run\nI CTE_ADV_EXAMPLE: Device Address: \nI CTE_ADV_EXAMPLE: a5:a5:a5:a5:a5:a5\ngap:ext_adv_cfg=1\ngap:per_adv_cfg=1\ngap:cte_params=1\ngap:per_adv_start=1\ngap:ext_adv_start=1\ngap:cte_tx_en=1\nI CTE_ADV_EXAMPLE: Instance 1 started (periodic)\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #329: bluetooth/nimble/ble_cte/ble_periodic_sync_with_cte/main/main.c
#[test]
fn t45_329_bt_nimble_cte_per_sync() {
    run_nimble_parity_case(
        PLAN, "t45_329_bt_nimble_cte_per_sync", "bluetooth/nimble/ble_cte/ble_periodic_sync_with_cte/main/main.c",
        "bt_nimble_cte_sync", "nimble_cte_sync_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=periodic_sync_CTE\nI CTE_SYNC_EXAMPLE: \nDF_LOGO\ndf:ant_init=2\nnimble:freertos_init\nI CTE_SYNC_EXAMPLE: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\nI CTE_SYNC_EXAMPLE: Receive CTE Antenna Pattern Info:\nI CTE_SYNC_EXAMPLE: aoa slot:2\nI CTE_SYNC_EXAMPLE: pattern_len: 4\nI CTE_SYNC_EXAMPLE: pattern:\nHEX CTE_SYNC_EXAMPLE len=4\nI CTE_SYNC_EXAMPLE: Local CTE Antenna Info:\nI CTE_SYNC_EXAMPLE:   switch_sampling_rates: 1\nI CTE_SYNC_EXAMPLE:   num_antennae: 2\nI CTE_SYNC_EXAMPLE:   max_switch_pattern_len: 4\nI CTE_SYNC_EXAMPLE:   max_cte_len: 20\n");"#,
        "", &[], &[],
    );
}

// #330: bluetooth/nimble/ble_cts/cts_cent/main/main.c
#[test]
fn t45_330_bt_nimble_cts_cent() {
    run_nimble_parity_case(
        PLAN, "t45_330_bt_nimble_cts_cent", "bluetooth/nimble/ble_cts/cts_cent/main/main.c",
        "bt_nimble_cts_c", "nimble_cts_c_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble-cts-cent\nstore:init\nnimble:freertos_init\nI NimBLE_CTS_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #331: bluetooth/nimble/ble_cts/cts_prph/main/main.c
#[test]
fn t45_331_bt_nimble_cts_prph() {
    run_nimble_parity_case(
        PLAN, "t45_331_bt_nimble_cts_prph", "bluetooth/nimble/ble_cts/cts_prph/main/main.c",
        "bt_nimble_cts_p", "nimble_cts_p_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_CTS_PRPH: BLE Host Task Started\nnimble:run\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #332: bluetooth/nimble/ble_dynamic_service/main/main.c
#[test]
fn t45_332_bt_nimble_dynamic_service() {
    run_nimble_parity_case(
        PLAN, "t45_332_bt_nimble_dynamic_service", "bluetooth/nimble/ble_dynamic_service/main/main.c",
        "bt_nimble_dyn_svc", "nimble_dyn_svc_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_DYNAMIC_SERVICE: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\ndyn_svc:op=1\ndyn_svc:op=0\n");"#,
        "", &[], &["-DNIMBLE_MAX_DELAYS=2"],
    );
}

// #333: bluetooth/nimble/ble_enc_adv_data/enc_adv_data_cent/main/main.c
#[test]
fn t45_333_bt_nimble_ead_cent() {
    run_nimble_parity_case(
        PLAN, "t45_333_bt_nimble_ead_cent", "bluetooth/nimble/ble_enc_adv_data/enc_adv_data_cent/main/main.c",
        "bt_nimble_ead_c", "nimble_ead_c_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=enc_adv_data_cent\nstore:init\nnimble:freertos_init\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #334: bluetooth/nimble/ble_enc_adv_data/enc_adv_data_prph/main/main.c
#[test]
fn t45_334_bt_nimble_ead_prph() {
    run_nimble_parity_case(
        PLAN, "t45_334_bt_nimble_ead_prph", "bluetooth/nimble/ble_enc_adv_data/enc_adv_data_prph/main/main.c",
        "bt_nimble_ead_p", "nimble_ead_p_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nnimble:run\n01:02:03:04:05:06bytes:6bytes:15gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #335: bluetooth/nimble/ble_gattc_gatts_coex/main/main.c
#[test]
fn t45_335_bt_nimble_gattc_gatts_coex() {
    run_nimble_parity_case(
        PLAN, "t45_335_bt_nimble_gattc_gatts_coex", "bluetooth/nimble/ble_gattc_gatts_coex/main/main.c",
        "bt_nimble_coex", "nimble_coex_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nnimble:run\ngap:name=NimBLE Coex\ngap:adv_fields\ngap:adv_start\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #336: bluetooth/nimble/ble_htp/htp_cent/main/main.c
#[test]
fn t45_336_bt_nimble_htp_cent() {
    run_nimble_parity_case(
        PLAN, "t45_336_bt_nimble_htp_cent", "bluetooth/nimble/ble_htp/htp_cent/main/main.c",
        "bt_nimble_htp_c", "nimble_htp_c_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble-htp-cent\nstore:init\nnimble:freertos_init\nI NimBLE_HTP_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #337: bluetooth/nimble/ble_htp/htp_prph/main/main.c
#[test]
fn t45_337_bt_nimble_htp_prph() {
    run_nimble_parity_case(
        PLAN, "t45_337_bt_nimble_htp_prph", "bluetooth/nimble/ble_htp/htp_prph/main/main.c",
        "bt_nimble_htp_p", "nimble_htp_p_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_HTP_PRPH: BLE Host Task Started\nnimble:run\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #338: bluetooth/nimble/ble_l2cap_coc/coc_blecent/main/main.c
#[test]
fn t45_338_bt_nimble_l2cap_coc_cent() {
    run_nimble_parity_case(
        PLAN, "t45_338_bt_nimble_l2cap_coc_cent", "bluetooth/nimble/ble_l2cap_coc/coc_blecent/main/main.c",
        "bt_nimble_coc_c", "nimble_coc_c_run",
        r#"printf("nvs:init\nnimble:init\ntask:ble_coc_cent_task\ngap:name=blecent-l2coc\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_CENT_L2CAP_COC: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #339: bluetooth/nimble/ble_l2cap_coc/coc_bleprph/main/main.c
#[test]
fn t45_339_bt_nimble_l2cap_coc_prph() {
    run_nimble_parity_case(
        PLAN, "t45_339_bt_nimble_l2cap_coc_prph", "bluetooth/nimble/ble_l2cap_coc/coc_bleprph/main/main.c",
        "bt_nimble_coc_p", "nimble_coc_p_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=bleprph-l2coc\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PRPH_L2CAP_COC: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #340: bluetooth/nimble/ble_multi_adv/main/main.c
#[test]
fn t45_340_bt_nimble_multi_adv() {
    run_nimble_parity_case(
        PLAN, "t45_340_bt_nimble_multi_adv", "bluetooth/nimble/ble_multi_adv/main/main.c",
        "bt_nimble_madv", "nimble_madv_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nI NimBLE_MULTI_ADV: BLE Host Task Started\nnimble:run\ngap:ext_adv_cfg=0\n01:02:03:04:05:06gap:ext_adv_start=0\nI NimBLE_MULTI_ADV: Instance 0 started\ngap:ext_adv_cfg=1\n01:02:03:04:05:06gap:ext_adv_start=1\nI NimBLE_MULTI_ADV: Instance 1 started\ngap:ext_adv_cfg=2\n01:02:03:04:05:06gap:ext_adv_start=2\nI NimBLE_MULTI_ADV: Instance 2 started\ngap:ext_adv_cfg=3\n01:02:03:04:05:06gap:ext_adv_start=3\nI NimBLE_MULTI_ADV: Instance 3 started\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #341: bluetooth/nimble/ble_multi_conn/ble_multi_conn_cent/main/main.c
#[test]
fn t45_341_bt_nimble_multi_conn_cent() {
    run_nimble_parity_case(
        PLAN, "t45_341_bt_nimble_multi_conn_cent", "bluetooth/nimble/ble_multi_conn/ble_multi_conn_cent/main/main.c",
        "bt_nimble_mc_c", "nimble_mc_c_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nI ESP_MULTI_CONN_CENT: BLE Host Task Started\nnimble:run\ngap:ext_adv_cfg=0\ngap:ext_adv_start=0\ngap:ext_disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #342: bluetooth/nimble/ble_multi_conn/ble_multi_conn_prph/main/main.c
#[test]
fn t45_342_bt_nimble_multi_conn_prph() {
    run_nimble_parity_case(
        PLAN, "t45_342_bt_nimble_multi_conn_prph", "bluetooth/nimble/ble_multi_conn/ble_multi_conn_prph/main/main.c",
        "bt_nimble_mc_p", "nimble_mc_p_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nI ESP_MULTI_CONN_PRPH: BLE Host Task Started\nnimble:run\ngap:adv_fields\ngap:adv_start\nI ESP_MULTI_CONN_PRPH: Started adv, Device Address 01:02:03:04:05:06\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #343: bluetooth/nimble/ble_pawr_adv/ble_pawr_adv/main/main.c
#[test]
fn t45_343_bt_nimble_pawr_adv() {
    run_nimble_parity_case(
        PLAN, "t45_343_bt_nimble_pawr_adv", "bluetooth/nimble/ble_pawr_adv/ble_pawr_adv/main/main.c",
        "bt_nimble_pawr_a", "nimble_pawr_a_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_BLE_PAwR: BLE Host Task Started\nnimble:run\nI NimBLE_BLE_PAwR: Device Address 06:05:04:03:02:01\ngap:ext_adv_cfg=0\ngap:per_adv_cfg=0\ngap:per_adv_start=0\ngap:ext_adv_start=0\nI NimBLE_BLE_PAwR: instance 0 started (periodic)\n\nnimble:freertos_deinit\n");"#,
        "", &[], &["-DCONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES=1"],
    );
}
