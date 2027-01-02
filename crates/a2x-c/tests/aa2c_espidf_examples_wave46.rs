//! PLAN-1619: Official ESP-IDF v5.5.2 Examples Wave 46 (Tier 49 — Bluedroid BLE/BLE5.0/Host-Only/Classic BT, 15 Examples)
//! Crosses the 400-example milestone (394 -> 409 verified official ESP-IDF v5.5.2 examples)!
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use espidf_wave_common::bt_bluedroid::run_bluedroid_parity_case;

const PLAN: &str = "plan-1619";

// #394: bluetooth/bluedroid/ble/gatt_server/main/gatts_demo.c
#[test]
fn t49_394_bd_gatt_server() {
    run_bluedroid_parity_case(
        PLAN, "t49_394_bd_gatt_server",
        "bluetooth/bluedroid/ble/gatt_server/main/gatts_demo.c",
        "bd_gatts", "bd_gatts_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=0\ngatts:app=1\ngatt:mtu=500\n");"#,
        "", &[], &[],
    );
}

// #395: bluetooth/bluedroid/ble/gatt_server_service_table/main/gatts_table_creat_demo.c
#[test]
fn t49_395_bd_gatt_srv_table() {
    run_bluedroid_parity_case(
        PLAN, "t49_395_bd_gatt_srv_table",
        "bluetooth/bluedroid/ble/gatt_server_service_table/main/gatts_table_creat_demo.c",
        "bd_gatts_tbl", "bd_gatts_tbl_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=85\ngatt:mtu=500\n");"#,
        "", &[], &[],
    );
}

// #396: bluetooth/bluedroid/ble/gattc_multi_connect/main/gattc_multi_connect.c
#[test]
fn t49_396_bd_gattc_multi_conn() {
    run_bluedroid_parity_case(
        PLAN, "t49_396_bd_gattc_multi_conn",
        "bluetooth/bluedroid/ble/gattc_multi_connect/main/gattc_multi_connect.c",
        "bd_gattc_mc", "bd_gattc_mc_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngattc:app=1\ngattc:app=2\ngatt:mtu=200\n");"#,
        "", &[], &[],
    );
}

// #397: bluetooth/bluedroid/ble_50/ble50_security_client/main/ble50_sec_gattc_demo.c
#[test]
fn t49_397_bd_ble50_sec_client() {
    run_bluedroid_parity_case(
        PLAN, "t49_397_bd_ble50_sec_client",
        "bluetooth/bluedroid/ble_50/ble50_security_client/main/ble50_sec_gattc_demo.c",
        "bd_b50_sc", "bd_b50_sc_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngatt:mtu=200\n");"#,
        "", &[], &[],
    );
}

// #398: bluetooth/bluedroid/ble_50/ble50_security_server/main/ble50_sec_gatts_demo.c
#[test]
fn t49_398_bd_ble50_sec_server() {
    run_bluedroid_parity_case(
        PLAN, "t49_398_bd_ble50_sec_server",
        "bluetooth/bluedroid/ble_50/ble50_security_server/main/ble50_sec_gatts_demo.c",
        "bd_b50_ss", "bd_b50_ss_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nI SEC_GATTS_DEMO: app_main init bluetooth\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=85\n");"#,
        "", &[], &[],
    );
}

// #399: bluetooth/bluedroid/ble_50/ble50_throughput/throughput_client/main/example_ble_client_throughput.c
#[test]
fn t49_399_bd_ble50_tput_client() {
    run_bluedroid_parity_case(
        PLAN, "t49_399_bd_ble50_tput_client",
        "bluetooth/bluedroid/ble_50/ble50_throughput/throughput_client/main/example_ble_client_throughput.c",
        "bd_b50_tpc", "bd_b50_tpc_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngatt:mtu=517\n");"#,
        "", &[], &[],
    );
}

// #400: bluetooth/bluedroid/ble_50/ble50_throughput/throughput_server/main/example_ble_server_throughput.c
#[test]
fn t49_400_bd_ble50_tput_server() {
    run_bluedroid_parity_case(
        PLAN, "t49_400_bd_ble50_tput_server",
        "bluetooth/bluedroid/ble_50/ble50_throughput/throughput_server/main/example_ble_server_throughput.c",
        "bd_b50_tps", "bd_b50_tps_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=0\ngatt:mtu=517\n");"#,
        "", &[], &[],
    );
}

// #401: bluetooth/bluedroid/ble_50/multi-adv/main/multi_adv_demo.c
#[test]
fn t49_401_bd_ble50_multi_adv() {
    run_bluedroid_parity_case(
        PLAN, "t49_401_bd_ble50_multi_adv",
        "bluetooth/bluedroid/ble_50/multi-adv/main/multi_adv_demo.c",
        "bd_b50_madv", "bd_b50_madv_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\nHEX MULTI_ADV_DEMO len=6\ngap:ext_adv_params=0\nHEX MULTI_ADV_DEMO len=6\ngap:ext_adv_params=1\nHEX MULTI_ADV_DEMO len=6\ngap:ext_adv_params=2\nHEX MULTI_ADV_DEMO len=6\ngap:ext_adv_params=3\ngap:ext_adv_start=4\n");"#,
        "", &[], &[],
    );
}

// #402: bluetooth/bluedroid/ble_50/periodic_adv/main/periodic_adv_demo.c
#[test]
fn t49_402_bd_ble50_periodic_adv() {
    run_bluedroid_parity_case(
        PLAN, "t49_402_bd_ble50_periodic_adv",
        "bluetooth/bluedroid/ble_50/periodic_adv/main/periodic_adv_demo.c",
        "bd_b50_padv", "bd_b50_padv_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\nHEX PERIODIC_ADV_DEMO len=6\ngap:ext_adv_params=0\ngap:ext_adv_start=1\n");"#,
        "", &[], &[],
    );
}

// #403: bluetooth/bluedroid/bluedroid_host_only/bluedroid_host_only_uart/main/main.c
#[test]
fn t49_403_bd_host_only_uart() {
    let extra_c = r#"
void hci_uart_open(void) { printf("hci_uart:open\n"); }
void hci_uart_send(uint8_t *d, uint16_t l) { (void)d;(void)l; }
bool hci_check_send_available(void) { return true; }
esp_err_t hci_register_host_callback(const void *cb) { (void)cb; return ESP_OK; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t49_403_bd_host_only_uart",
        "bluetooth/bluedroid/bluedroid_host_only/bluedroid_host_only_uart/main/main.c",
        "bd_host_uart", "bd_host_uart_run",
        r#"printf("nvs:init\nhci_uart:open\nbd:attach_hci\nbd:init\nbd:enable\nbtgap:reg\nbt:name=ESP_GAP_INQUIRY\nbtgap:scan=1,2\nbtgap:disc\n");"#,
        extra_c, &[], &[],
    );
}

// #404: bluetooth/bluedroid/classic_bt/a2dp_sink/main/main.c
#[test]
fn t49_404_bd_a2dp_sink() {
    let extra_c = r#"
void bt_app_task_start_up(void) { printf("bt_app:start\n"); }
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; printf("bt_app:disp=%u\n", (unsigned)e); return true; }
void bt_app_a2d_cb(int e, void *p) { (void)e;(void)p; }
void bt_app_a2d_data_cb(const uint8_t *d, uint32_t l) { (void)d;(void)l; }
void bt_app_rc_ct_cb(int e, void *p) { (void)e;(void)p; }
void bt_app_rc_tg_cb(int e, void *p) { (void)e;(void)p; }
void bt_i2s_driver_install(void) {}
void bt_i2s_driver_uninstall(void) {}
"#;
    run_bluedroid_parity_case(
        PLAN, "t49_404_bd_a2dp_sink",
        "bluetooth/bluedroid/classic_bt/a2dp_sink/main/main.c",
        "bd_a2dp_sink", "bd_a2dp_sink_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nI BT_AV: Own address:[11:22:33:44:55:66]\nbt_app:start\nbt_app:disp=0\n");"#,
        extra_c, &[], &[],
    );
}

// #405: bluetooth/bluedroid/classic_bt/a2dp_source/main/main.c
#[test]
fn t49_405_bd_a2dp_source() {
    let extra_c = r#"
void bt_app_task_start_up(void) { printf("bt_app:start\n"); }
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; printf("bt_app:disp=%u\n", (unsigned)e); return true; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t49_405_bd_a2dp_source",
        "bluetooth/bluedroid/classic_bt/a2dp_source/main/main.c",
        "bd_a2dp_src", "bd_a2dp_src_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nI BT_AV: Own address:[11:22:33:44:55:66]\nbt_app:start\nbt_app:disp=0\n");"#,
        extra_c, &[], &[],
    );
}

// #406: bluetooth/bluedroid/classic_bt/bt_discovery/main/main.c
#[test]
fn t49_406_bd_bt_discovery() {
    run_bluedroid_parity_case(
        PLAN, "t49_406_bd_bt_discovery",
        "bluetooth/bluedroid/classic_bt/bt_discovery/main/main.c",
        "bd_bt_disc", "bd_bt_disc_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nI GAP: Own address:[11:22:33:44:55:66]\nbtgap:reg\nbt:name=ESP_GAP_INQUIRY\nbtgap:scan=1,2\nbtgap:disc\n");"#,
        "", &[], &[],
    );
}

// #407: bluetooth/bluedroid/classic_bt/bt_hid_mouse_device/main/main.c
#[test]
fn t49_407_bd_bt_hid_mouse() {
    run_bluedroid_parity_case(
        PLAN, "t49_407_bd_bt_hid_mouse",
        "bluetooth/bluedroid/classic_bt/bt_hid_mouse_device/main/main.c",
        "bd_hid_mouse", "bd_hid_mouse_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nI app_main: setting device name\nbt:name=ESP_BT_DEV\nI app_main: setting cod major, peripheral\nI app_main: register hid device callback\nhidd:bt_reg\nI app_main: starting hid device\nhidd:bt_init\nI app_main: Own address:[11:22:33:44:55:66]\nI app_main: exiting\n");"#,
        "", &[], &[],
    );
}

// #408: bluetooth/bluedroid/classic_bt/bt_l2cap_client/main/main.c
#[test]
fn t49_408_bd_bt_l2cap_client() {
    let extra_c = r#"
void l2cap_wr_task_start_up(void *f, int fd) { (void)f;(void)fd; }
void l2cap_wr_task_shut_down(void) {}
void bt_app_task_start_up(void) {}
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; return true; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t49_408_bd_bt_l2cap_client",
        "bluetooth/bluedroid/classic_bt/bt_l2cap_client/main/main.c",
        "bd_l2cap_c", "bd_l2cap_c_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nl2cap:reg\nl2cap:init\nsdp:reg\nsdp:init\nI L2CAP_TAG: Own address:[11:22:33:44:55:66]\n");"#,
        extra_c, &[], &[],
    );
}
