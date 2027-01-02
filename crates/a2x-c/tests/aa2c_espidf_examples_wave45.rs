//! PLAN-1618: Official ESP-IDF v5.5.2 Examples Wave 45 (Tier 48 — Bluedroid BLE Part 1, 15 Examples)
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use espidf_wave_common::bt_bluedroid::run_bluedroid_parity_case;

const PLAN: &str = "plan-1618";

// #379: bluetooth/ble_get_started/bluedroid/Bluedroid_GATT_Server/main/main.c
#[test]
fn t48_379_bd_gatt_server_gs() {
    let extra_c = r#"
void led_init(void) { printf("led:init\n"); }
void led_on(void) {}
void led_off(void) {}
uint8_t get_heart_rate(void) { return 72; }
void update_heart_rate(void) {}
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_379_bd_gatt_server_gs",
        "bluetooth/ble_get_started/bluedroid/Bluedroid_GATT_Server/main/main.c",
        "bd_gs_srv", "bd_gs_srv_run",
        r#"printf("led:init\nnvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngatts:reg\ngatts:app=0\ngatts:app=1\ngatt:mtu=500\ntask:Heart Rate\n");"#,
        extra_c, &[("led_strip.h", "#pragma once\n")], &[],
    );
}

// #380: bluetooth/bluedroid/ble/ble_ancs/main/ble_ancs_demo.c
#[test]
fn t48_380_bd_ble_ancs() {
    let extra_c = r#"
char *EventID_to_String(uint8_t id) { (void)id; return "ev"; }
char *CategoryID_to_String(uint8_t id) { (void)id; return "cat"; }
char *Errcode_to_String(uint16_t s) { (void)s; return "ok"; }
void esp_receive_apple_notification_source(uint8_t *m, uint16_t l) { (void)m;(void)l; }
void esp_receive_apple_data_source(uint8_t *m, uint16_t l) { (void)m;(void)l; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_380_bd_ble_ancs",
        "bluetooth/bluedroid/ble/ble_ancs/main/ble_ancs_demo.c",
        "bd_ancs", "bd_ancs_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nI BLE_ANCS: app_main init bluetooth\nbd:init\nbd:enable\ngattc:reg\ngap:reg\ngattc:app=0\ngatt:mtu=500\n");"#,
        extra_c, &[("led_strip.h", "#pragma once\n")], &[],
    );
}

// #381: bluetooth/bluedroid/ble/ble_compatibility_test/main/ble_compatibility_test.c
#[test]
fn t48_381_bd_ble_compat() {
    run_bluedroid_parity_case(
        PLAN, "t48_381_bd_ble_compat",
        "bluetooth/bluedroid/ble/ble_compatibility_test/main/ble_compatibility_test.c",
        "bd_compat", "bd_compat_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=85\ngatt:mtu=33\n");"#,
        "", &[], &[],
    );
}

// #382: bluetooth/bluedroid/ble/ble_eddystone_receiver/main/esp_eddystone_demo.c
#[test]
fn t48_382_bd_ble_eddystone_rx() {
    let extra_c = r#"
esp_err_t esp_eddystone_decode(const uint8_t *b, uint8_t l, void *r) { (void)b;(void)l;(void)r; return ESP_OK; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_382_bd_ble_eddystone_rx",
        "bluetooth/bluedroid/ble/ble_eddystone_receiver/main/esp_eddystone_demo.c",
        "bd_eddy_rx", "bd_eddy_rx_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\nI EDDYSTONE_DEMO: Register callback\ngap:reg\ngap:scan_params\n");"#,
        extra_c, &[("led_strip.h", "#pragma once\n")], &[],
    );
}

// #383: bluetooth/bluedroid/ble/ble_hid_device_demo/main/ble_hidd_demo_main.c
#[test]
fn t48_383_bd_ble_hid_dev() {
    let extra_c = r#"
esp_err_t esp_hidd_profile_init(void) { printf("hidd:init\n"); return ESP_OK; }
esp_err_t esp_hidd_register_callbacks(void *cb) { (void)cb; return ESP_OK; }
void esp_hidd_send_consumer_value(uint16_t c, uint8_t k, bool d) { (void)c;(void)k;(void)d; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_383_bd_ble_hid_dev",
        "bluetooth/bluedroid/ble/ble_hid_device_demo/main/ble_hidd_demo_main.c",
        "bd_hidd", "bd_hidd_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\nhidd:init\ngap:reg\ntask:hid_task\n");"#,
        extra_c, &[("led_strip.h", "#pragma once\n")], &[],
    );
}

// #384: bluetooth/bluedroid/ble/ble_ibeacon/main/ibeacon_demo.c
#[test]
fn t48_384_bd_ble_ibeacon() {
    let extra_c = r#"
bool esp_ble_is_ibeacon_packet(uint8_t *d, uint8_t l) { (void)d;(void)l; return false; }
esp_err_t esp_ble_config_ibeacon_data(void *c, void *o) { (void)c;(void)o; return ESP_OK; }
uint8_t vendor_config[64];
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_384_bd_ble_ibeacon",
        "bluetooth/bluedroid/ble/ble_ibeacon/main/ibeacon_demo.c",
        "bd_ibeacon", "bd_ibeacon_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\nI IBEACON_DEMO: register callback\ngap:reg\ngap:adv_raw=30\n");"#,
        extra_c, &[("led_strip.h", "#pragma once\n")], &[],
    );
}

// #385: bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_cent/main/ble_multiconn_cent_demo.c
#[test]
fn t48_385_bd_ble_multi_cent() {
    let extra_c = r#"
void peer_manager_init(void) { printf("peer:init\n"); }
void *find_peer(uint16_t h) { (void)h; return NULL; }
int peer_add(uint16_t h, uint8_t *a) { (void)h;(void)a; return 0; }
int peer_remove(uint16_t h) { (void)h; return 0; }
void traverse_send_peer(uint8_t *d, uint16_t l) { (void)d;(void)l; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t48_385_bd_ble_multi_cent",
        "bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_cent/main/ble_multiconn_cent_demo.c",
        "bd_mc_cent", "bd_mc_cent_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngatts:reg\npeer:init\ngattc:app=0\ngatts:app=0\ngatt:mtu=200\n");"#,
        extra_c, &[], &["-DBLUEDROID_MAX_SEMS=1"],
    );
}

// #386: bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_prph/main/ble_multiconn_prph_demo.c
#[test]
fn t48_386_bd_ble_multi_prph() {
    run_bluedroid_parity_case(
        PLAN, "t48_386_bd_ble_multi_prph",
        "bluetooth/bluedroid/ble/ble_multi_conn/ble_multi_conn_prph/main/ble_multiconn_prph_demo.c",
        "bd_mc_prph", "bd_mc_prph_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nI MULTI_CONN_PRPH: app_main init bluetooth\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=0\n");"#,
        "", &[], &[],
    );
}

// #387: bluetooth/bluedroid/ble/ble_spp_client/main/spp_client_demo.c
#[test]
fn t48_387_bd_ble_spp_client() {
    run_bluedroid_parity_case(
        PLAN, "t48_387_bd_ble_spp_client",
        "bluetooth/bluedroid/ble/ble_spp_client/main/spp_client_demo.c",
        "bd_spp_c", "bd_spp_c_run",
        r#"printf("task:uTask\nbt:mem_rel=2\nnvs:init\nbt:ctrl_init\nbt:ctrl_en=1\nI GATTC_SPP_DEMO: app_main init bluetooth\nbd:init\nbd:enable\nI GATTC_SPP_DEMO: register callback\ngap:reg\ngattc:reg\ngatt:mtu=512\ntask:spp_client_reg_task\ngattc:app=0\n");"#,
        "", &[], &[],
    );
}

// #388: bluetooth/bluedroid/ble/ble_spp_server/main/ble_spp_server_demo.c
#[test]
fn t48_388_bd_ble_spp_server() {
    run_bluedroid_parity_case(
        PLAN, "t48_388_bd_ble_spp_server",
        "bluetooth/bluedroid/ble/ble_spp_server/main/ble_spp_server_demo.c",
        "bd_spp_s", "bd_spp_s_run",
        r#"printf("task:uTask\ntask:spp_cmd_task\nnvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nI GATTS_SPP_DEMO: app_main init bluetooth\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=86\ngatt:mtu=512\n");"#,
        "", &[], &[],
    );
}

// #389: bluetooth/bluedroid/ble/ble_throughput/throughput_client/main/example_ble_client_throughput.c
#[test]
fn t48_389_bd_ble_tput_client() {
    run_bluedroid_parity_case(
        PLAN, "t48_389_bd_ble_tput_client",
        "bluetooth/bluedroid/ble/ble_throughput/throughput_client/main/example_ble_client_throughput.c",
        "bd_tp_c", "bd_tp_c_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngatt:mtu=517\n");"#,
        "", &[], &[],
    );
}

// #390: bluetooth/bluedroid/ble/ble_throughput/throughput_server/main/example_ble_server_throughput.c
#[test]
fn t48_390_bd_ble_tput_server() {
    run_bluedroid_parity_case(
        PLAN, "t48_390_bd_ble_tput_server",
        "bluetooth/bluedroid/ble/ble_throughput/throughput_server/main/example_ble_server_throughput.c",
        "bd_tp_s", "bd_tp_s_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=0\ngatt:mtu=517\n");"#,
        "", &[], &[],
    );
}

// #391: bluetooth/bluedroid/ble/gatt_client/main/gattc_demo.c
#[test]
fn t48_391_bd_gatt_client() {
    run_bluedroid_parity_case(
        PLAN, "t48_391_bd_gatt_client",
        "bluetooth/bluedroid/ble/gatt_client/main/gattc_demo.c",
        "bd_gattc", "bd_gattc_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngatt:mtu=500\n");"#,
        "", &[], &[],
    );
}

// #392: bluetooth/bluedroid/ble/gatt_security_client/main/example_ble_sec_gattc_demo.c
#[test]
fn t48_392_bd_gatt_sec_client() {
    run_bluedroid_parity_case(
        PLAN, "t48_392_bd_gatt_sec_client",
        "bluetooth/bluedroid/ble/gatt_security_client/main/example_ble_sec_gattc_demo.c",
        "bd_sec_c", "bd_sec_c_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngattc:reg\ngattc:app=0\ngatt:mtu=200\n");"#,
        "", &[], &[],
    );
}

// #393: bluetooth/bluedroid/ble/gatt_security_server/main/example_ble_sec_gatts_demo.c
#[test]
fn t48_393_bd_gatt_sec_server() {
    run_bluedroid_parity_case(
        PLAN, "t48_393_bd_gatt_sec_server",
        "bluetooth/bluedroid/ble/gatt_security_server/main/example_ble_sec_gatts_demo.c",
        "bd_sec_s", "bd_sec_s_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nI SEC_GATTS_DEMO: app_main init bluetooth\nbd:init\nbd:enable\ngatts:reg\ngap:reg\ngatts:app=85\n");"#,
        "", &[], &[],
    );
}
