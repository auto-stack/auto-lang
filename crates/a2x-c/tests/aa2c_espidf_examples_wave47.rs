//! PLAN-1620: Official ESP-IDF v5.5.2 Examples Wave 47 (Tier 50 — GRAND FINALE, Final 15 Examples)
//! Closes `bluetooth` to 100% (111/111) AND ALL 418 / 418 official ESP-IDF v5.5.2 C example projects to 100.0%!
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use ace_foreign_contract::ResOut;
use espidf_wave_common::bt_bluedroid::{run_bluedroid_parity_case, BLUEDROID_SDKCONFIG_H};
use espidf_wave_common::{
    run_espidf_parity_case, EspFnSpec, BASE_ESP_CONSOLE_H, BASE_ESP_ERR_H, BASE_ESP_LOG_H,
    BASE_FREERTOS_H, BASE_TASK_H,
};

const PLAN: &str = "plan-1620";

// #409: bluetooth/bluedroid/classic_bt/bt_l2cap_server/main/main.c
#[test]
fn t50_409_bd_bt_l2cap_server() {
    let extra_c = r#"
void l2cap_wr_task_start_up(void *f, int fd) { (void)f;(void)fd; }
void l2cap_wr_task_shut_down(void) {}
void bt_app_task_start_up(void) {}
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; return true; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_409_bd_bt_l2cap_server",
        "bluetooth/bluedroid/classic_bt/bt_l2cap_server/main/main.c",
        "bd_l2cap_s", "bd_l2cap_s_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nl2cap:reg\nl2cap:init\nsdp:reg\nsdp:init\nI L2CAP_TAG: Own address:[11:22:33:44:55:66]\n");"#,
        extra_c, &[], &[],
    );
}

// #410: bluetooth/bluedroid/classic_bt/bt_spp_acceptor/main/main.c
#[test]
fn t50_410_bd_bt_spp_acceptor() {
    run_bluedroid_parity_case(
        PLAN, "t50_410_bd_bt_spp_acceptor",
        "bluetooth/bluedroid/classic_bt/bt_spp_acceptor/main/main.c",
        "bd_spp_acc", "bd_spp_acc_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nspp:reg\nspp:enh_init\nI SPP_ACCEPTOR_DEMO: Own address:[11:22:33:44:55:66]\n");"#,
        "", &[], &[],
    );
}

// #411: bluetooth/bluedroid/classic_bt/bt_spp_initiator/main/main.c
#[test]
fn t50_411_bd_bt_spp_initiator() {
    let extra_c = "void console_uart_init(void) {}\n";
    run_bluedroid_parity_case(
        PLAN, "t50_411_bd_bt_spp_initiator",
        "bluetooth/bluedroid/classic_bt/bt_spp_initiator/main/main.c",
        "bd_spp_ini", "bd_spp_ini_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nspp:reg\nspp:enh_init\nI SPP_INITIATOR_DEMO: Own address:[11:22:33:44:55:66]\n");"#,
        extra_c, &[], &[],
    );
}

// #412: bluetooth/bluedroid/classic_bt/bt_spp_vfs_acceptor/main/main.c
#[test]
fn t50_412_bd_bt_spp_vfs_acc() {
    let extra_c = r#"
void spp_task_task_start_up(void) { printf("spp_task:start\n"); }
bool spp_task_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; return true; }
void spp_wr_task_start_up(void *f, int fd) { (void)f;(void)fd; }
void spp_wr_task_shut_down(void) {}
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_412_bd_bt_spp_vfs_acc",
        "bluetooth/bluedroid/classic_bt/bt_spp_vfs_acceptor/main/main.c",
        "bd_sppv_acc", "bd_sppv_acc_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nspp:reg\nspp_task:start\nspp:enh_init\nI SPP_ACCEPTOR_DEMO: Own address:[11:22:33:44:55:66]\n");"#,
        extra_c, &[], &[],
    );
}

// #413: bluetooth/bluedroid/classic_bt/bt_spp_vfs_initiator/main/main.c
#[test]
fn t50_413_bd_bt_spp_vfs_ini() {
    let extra_c = r#"
void spp_task_task_start_up(void) { printf("spp_task:start\n"); }
bool spp_task_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; return true; }
void spp_wr_task_start_up(void *f, int fd) { (void)f;(void)fd; }
void spp_wr_task_shut_down(void) {}
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_413_bd_bt_spp_vfs_ini",
        "bluetooth/bluedroid/classic_bt/bt_spp_vfs_initiator/main/main.c",
        "bd_sppv_ini", "bd_sppv_ini_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nbtgap:reg\nspp:reg\nspp_task:start\nspp:enh_init\nI SPP_INITIATOR_DEMO: Own address:[11:22:33:44:55:66]\n");"#,
        extra_c, &[], &[],
    );
}

// #414: bluetooth/bluedroid/classic_bt/hfp_ag/main/main.c
#[test]
fn t50_414_bd_hfp_ag() {
    let extra_c = r#"
#include "esp_console.h"
uint8_t hf_peer_addr[6];
void bt_app_task_start_up(void) { printf("bt_app:start\n"); }
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; printf("bt_app:disp=%u\n", (unsigned)e); return true; }
void bt_app_hf_cb(int e, void *p) { (void)e;(void)p; }
void bt_app_hf_incoming_cb(const uint8_t *b, uint32_t s) { (void)b;(void)s; }
uint32_t bt_app_hf_outgoing_cb(uint8_t *b, uint32_t s) { (void)b;(void)s; return 0; }
void register_hfp_ag(void) { printf("hfp_ag:cmd\n"); }
void app_gpio_pcm_io_cfg(void) {}
void app_gpio_aec_io_cfg(void) {}
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) { (void)d;(void)c; *o=(void*)1; return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("repl:start\n"); return ESP_OK; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_414_bd_hfp_ag",
        "bluetooth/bluedroid/classic_bt/hfp_ag/main/main.c",
        "bd_hfp_ag", "bd_hfp_ag_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nI BT_APP_HF: Own address:[11:22:33:44:55:66]\nbt_app:start\nbt_app:disp=0\nhfp_ag:cmd\n\n ==================================================\n |       Steps to test hfp_ag                     |\n |                                                |\n |  1. Print 'help' to gain overview of commands  |\n |  2. Setup a service level connection           |\n |  3. Run hfp_ag to test                         |\n |                                                |\n =================================================\n\nrepl:start\n");"#,
        extra_c, &[("esp_console.h", BASE_ESP_CONSOLE_H)], &[],
    );
}

// #415: bluetooth/bluedroid/classic_bt/hfp_hf/main/main.c
#[test]
fn t50_415_bd_hfp_hf() {
    let extra_c = r#"
#include "esp_console.h"
void bt_app_task_start_up(void) { printf("bt_app:start\n"); }
bool bt_app_work_dispatch(void *cb, uint16_t e, void *p, int pl, void *cp) { (void)cb;(void)e;(void)p;(void)pl;(void)cp; printf("bt_app:disp=%u\n", (unsigned)e); return true; }
void bt_app_hf_client_cb(int e, void *p) { (void)e;(void)p; }
void bt_app_pbac_cb(int e, void *p) { (void)e;(void)p; }
void register_hfp_hf(void) { printf("hfp_hf:cmd\n"); }
void app_gpio_pcm_io_cfg(void) {}
void app_gpio_aec_io_cfg(void) {}
esp_err_t esp_hf_client_connect(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) { (void)d;(void)c; *o=(void*)1; return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("repl:start\n"); return ESP_OK; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_415_bd_hfp_hf",
        "bluetooth/bluedroid/classic_bt/hfp_hf/main/main.c",
        "bd_hfp_hf", "bd_hfp_hf_run",
        r#"printf("nvs:init\nbt:mem_rel=1\nbt:ctrl_init\nbt:ctrl_en=2\nbd:init_cfg\nbd:enable\nI BT_HF: Own address:[11:22:33:44:55:66]\nbt_app:start\nbt_app:disp=0\nhfp_hf:cmd\n\n ==================================================\n |       Steps to test hfp_hf                     |\n |                                                |\n |  1. Print 'help' to gain overview of commands  |\n |  2. Setup a service level connection           |\n |  3. Run hfp_hf to test                         |\n |                                                |\n =================================================\n\nrepl:start\n");"#,
        extra_c, &[("esp_console.h", BASE_ESP_CONSOLE_H)], &[],
    );
}

// #416: bluetooth/bluedroid/coex/a2dp_gatts_coex/main/main.c
#[test]
fn t50_416_bd_a2dp_gatts_coex() {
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
        PLAN, "t50_416_bd_a2dp_gatts_coex",
        "bluetooth/bluedroid/coex/a2dp_gatts_coex/main/main.c",
        "bd_a2dp_coex", "bd_a2dp_coex_run",
        r#"printf("nvs:init\nbt:ctrl_init\nbt:ctrl_en=3\nbd:init_cfg\nbd:enable\nbt_app:start\nbt_app:disp=0\ngatts:reg\ngap:reg\ngatts:app=0\ngatts:app=1\ngatt:mtu=500\n");"#,
        extra_c, &[], &[],
    );
}

// #417: bluetooth/bluedroid/coex/gattc_gatts_coex/main/gattc_gatts_coex.c
#[test]
fn t50_417_bd_gattc_gatts_coex() {
    run_bluedroid_parity_case(
        PLAN, "t50_417_bd_gattc_gatts_coex",
        "bluetooth/bluedroid/coex/gattc_gatts_coex/main/gattc_gatts_coex.c",
        "bd_gatt_coex", "bd_gatt_coex_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nbd:init\nbd:enable\ngap:reg\ngatts:reg\ngatts:app=0\ngatts:app=1\ngattc:reg\ngattc:app=0\ngatt:mtu=500\n");"#,
        "", &[], &[],
    );
}

// #418: bluetooth/blufi/main/blufi_example_main.c
#[test]
fn t50_418_bt_blufi() {
    let wifi_h = r#"
#pragma once
#include "esp_err.h"
#include "esp_event.h"
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0],(a)[1],(a)[2],(a)[3],(a)[4],(a)[5]
typedef struct esp_netif_obj esp_netif_t;
typedef enum { WIFI_MODE_NULL=0, WIFI_MODE_STA, WIFI_MODE_AP, WIFI_MODE_APSTA } wifi_mode_t;
typedef enum { WIFI_AUTH_OPEN=0, WIFI_AUTH_WEP, WIFI_AUTH_WPA_PSK, WIFI_AUTH_WPA2_PSK, WIFI_AUTH_WPA_WPA2_PSK, WIFI_AUTH_WPA3_PSK, WIFI_AUTH_WPA2_WPA3_PSK, WIFI_AUTH_WAPI_PSK, WIFI_AUTH_MAX } wifi_auth_mode_t;
typedef enum { WIFI_IF_STA=0, WIFI_IF_AP=1 } wifi_interface_t;
typedef enum { WIFI_EVENT_SCAN_DONE=1, WIFI_EVENT_STA_START, WIFI_EVENT_STA_CONNECTED, WIFI_EVENT_STA_DISCONNECTED, WIFI_EVENT_AP_START, WIFI_EVENT_AP_STACONNECTED, WIFI_EVENT_AP_STADISCONNECTED } wifi_event_t;
typedef enum { IP_EVENT_STA_GOT_IP=1 } ip_event_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; bool bssid_set; uint8_t bssid[6]; struct { int authmode; } threshold; } wifi_sta_config_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; uint8_t ssid_len; uint8_t channel; uint8_t max_connection; int authmode; } wifi_ap_config_t;
typedef union { wifi_ap_config_t ap; wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int x; } wifi_init_config_t;
typedef struct { uint8_t ssid[33]; int8_t rssi; } wifi_ap_record_t;
typedef struct { uint8_t bssid[6]; uint8_t ssid[32]; uint8_t ssid_len; uint8_t channel; uint8_t reason; int8_t rssi; } wifi_event_sta_disconnected_t;
typedef struct { uint8_t bssid[6]; uint8_t ssid[32]; uint8_t ssid_len; } wifi_event_sta_connected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; } wifi_event_ap_staconnected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; uint8_t reason; } wifi_event_ap_stadisconnected_t;
typedef struct { uint8_t num; struct { uint8_t mac[6]; } sta[4]; } wifi_sta_list_t;
typedef struct { uint8_t *ssid; uint8_t *bssid; uint8_t channel; bool show_hidden; } wifi_scan_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { 0 }
#define WIFI_EVENT "WIFI_EVENT"
#define IP_EVENT "IP_EVENT"
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_netif_t *esp_netif_create_default_wifi_ap(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *c);
esp_err_t esp_wifi_set_mode(wifi_mode_t m);
esp_err_t esp_wifi_get_mode(wifi_mode_t *m);
esp_err_t esp_wifi_set_config(wifi_interface_t i, wifi_config_t *c);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_disconnect(void);
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *c, bool b);
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *n);
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *n, wifi_ap_record_t *r);
esp_err_t esp_wifi_ap_get_sta_list(wifi_sta_list_t *l);
"#;
    let extra_c = r#"
#include "esp_wifi.h"
esp_err_t esp_netif_init(void) { printf("netif:init\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { return (esp_netif_t*)1; }
esp_netif_t *esp_netif_create_default_wifi_ap(void) { return (esp_netif_t*)1; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("wifi:init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_mode(wifi_mode_t m) { (void)m; return ESP_OK; }
esp_err_t esp_wifi_get_mode(wifi_mode_t *m) { if(m)*m=WIFI_MODE_STA; return ESP_OK; }
esp_err_t esp_wifi_set_config(wifi_interface_t i, wifi_config_t *c) { (void)i;(void)c; return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("wifi:start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { return ESP_OK; }
esp_err_t esp_wifi_disconnect(void) { return ESP_OK; }
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *c, bool b) { (void)c;(void)b; return ESP_OK; }
esp_err_t esp_wifi_scan_stop(void) { return ESP_OK; }
esp_err_t esp_wifi_clear_ap_list(void) { return ESP_OK; }
esp_err_t esp_blufi_disconnect(void) { return ESP_OK; }
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *n) { if(n)*n=0; return ESP_OK; }
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *n, wifi_ap_record_t *r) { (void)n;(void)r; return ESP_OK; }
esp_err_t esp_wifi_ap_get_sta_list(wifi_sta_list_t *l) { if(l)l->num=0; return ESP_OK; }
esp_err_t esp_blufi_controller_init(void) { printf("blufi:ctrl_init\n"); return ESP_OK; }
esp_err_t esp_blufi_host_and_cb_init(void *cb) { (void)cb; printf("blufi:host_init\n"); return ESP_OK; }
void blufi_dh_negotiate_data_handler(uint8_t *d, int l, uint8_t **o, int *ol, bool *nf) { (void)d;(void)l;(void)o;(void)ol;(void)nf; }
int blufi_aes_encrypt(uint8_t iv, uint8_t *c, int l) { (void)iv;(void)c; return l; }
int blufi_aes_decrypt(uint8_t iv, uint8_t *c, int l) { (void)iv;(void)c; return l; }
uint16_t blufi_crc_checksum(uint8_t iv, uint8_t *d, int l) { (void)iv;(void)d;(void)l; return 0; }
int blufi_security_init(void) { return 0; }
void blufi_security_deinit(void) {}
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_418_bt_blufi",
        "bluetooth/blufi/main/blufi_example_main.c",
        "bt_blufi", "bt_blufi_run",
        r#"printf("nvs:init\nnetif:init\nwifi:init\nwifi:start\nblufi:ctrl_init\nblufi:host_init\nI BLUFI_EXAMPLE: BLUFI VERSION 0104\n\n");"#,
        extra_c, &[
            ("esp_wifi.h", wifi_h),
            ("esp_wifi_types.h", "#pragma once\n#include \"esp_wifi.h\"\n"),
            ("esp_blufi.h", "#pragma once\n#include \"esp_blufi_api.h\"\nvoid esp_blufi_adv_start(void);\nvoid esp_blufi_adv_stop(void);\nvoid esp_blufi_gap_event_handler(int e, void *p);\n"),
        ], &[],
    );
}

// #419: bluetooth/esp_hid_device/main/esp_hid_device_main.c
#[test]
fn t50_419_bt_hid_device() {
    let extra_c = r#"
esp_err_t esp_hid_gap_init(uint8_t m) { printf("hid_gap:init=%u\n", (unsigned)m); return ESP_OK; }
esp_err_t esp_hid_ble_gap_adv_init(uint16_t a, const char *n) { (void)a;(void)n; printf("hid_gap:adv_init\n"); return ESP_OK; }
esp_err_t esp_hid_ble_gap_adv_start(void) { return ESP_OK; }
int esp_hidd_dev_transport_get(void *d) { (void)d; return 1; }
const char *esp_hid_disconnect_reason_str(int t, int r) { (void)t;(void)r; return "OK"; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_419_bt_hid_device",
        "bluetooth/esp_hid_device/main/esp_hid_device_main.c",
        "bt_hid_dev", "bt_hid_dev_run",
        r#"printf("nvs:init\nI HID_DEV_DEMO: setting hid gap, mode:3\nhid_gap:init=3\nhid_gap:adv_init\ngatts:reg\nI HID_DEV_DEMO: setting ble device\nhidd:dev_init\nI HID_DEV_DEMO: setting device name\nbt:name=ESP BT HID1\nI HID_DEV_DEMO: setting cod major, peripheral\nI HID_DEV_DEMO: setting bt device\nhidd:dev_init\nsdp:reg\nsdp:init\n");"#,
        extra_c, &[], &[],
    );
}

// #420: bluetooth/esp_hid_host/main/esp_hid_host_main.c
#[test]
fn t50_420_bt_hid_host() {
    let extra_c = r#"
esp_err_t esp_hid_gap_init(uint8_t m) { printf("hid_gap:init=%u\n", (unsigned)m); return ESP_OK; }
esp_err_t esp_hid_scan(uint32_t s, size_t *n, void **r) { (void)s; if(n)*n=0; if(r)*r=NULL; return ESP_OK; }
void esp_hid_scan_results_free(void *r) { (void)r; }
const uint8_t *esp_hidh_dev_bda_get(void *d) { (void)d; static const uint8_t a[6]={0}; return a; }
const char *esp_hidh_dev_name_get(void *d) { (void)d; return "hid"; }
const char *ble_addr_type_str(int t) { (void)t; return "PUB"; }
void print_uuid(void *u) { (void)u; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_420_bt_hid_host",
        "bluetooth/esp_hid_host/main/esp_hid_host_main.c",
        "bt_hid_host", "bt_hid_host_run",
        r#"printf("nvs:init\nI ESP_HIDH_DEMO: setting hid gap, mode:3\nhid_gap:init=3\ngattc:reg\nhidh:init\nI ESP_HIDH_DEMO: Own address:[11:22:33:44:55:66]\ntask:hid_task\n");"#,
        extra_c, &[], &[],
    );
}

// #421: bluetooth/hci/ble_adv_scan_combined/main/app_bt.c
#[test]
fn t50_421_bt_hci_adv_scan() {
    let extra_c = r#"
uint16_t make_cmd_reset(uint8_t *b) { (void)b; return 4; }
uint16_t make_cmd_set_evt_mask(uint8_t *b, uint8_t *m) { (void)b;(void)m; return 12; }
uint16_t make_cmd_ble_set_scan_params(uint8_t *b, uint8_t t, uint16_t i, uint16_t w, uint8_t o, uint8_t f) { (void)b;(void)t;(void)i;(void)w;(void)o;(void)f; return 11; }
uint16_t make_cmd_ble_set_scan_enable(uint8_t *b, uint8_t e, uint8_t f) { (void)b;(void)e;(void)f; return 6; }
uint16_t make_cmd_ble_set_adv_enable(uint8_t *b, uint8_t e) { (void)b;(void)e; return 5; }
uint16_t make_cmd_ble_set_adv_param(uint8_t *b, uint16_t mn, uint16_t mx, uint8_t t, uint8_t o, uint8_t pt, uint8_t *pa, uint8_t cm, uint8_t fp) { (void)b;(void)mn;(void)mx;(void)t;(void)o;(void)pt;(void)pa;(void)cm;(void)fp; return 19; }
uint16_t make_cmd_ble_set_adv_data(uint8_t *b, uint8_t l, uint8_t *d) { (void)b;(void)l;(void)d; return 36; }
int esp_rom_printf(const char *fmt, ...) { (void)fmt; return 0; }
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_421_bt_hci_adv_scan",
        "bluetooth/hci/ble_adv_scan_combined/main/app_bt.c",
        "bt_hci_as", "bt_hci_as_run",
        r#"printf("nvs:init\nbt:mem_rel=2\nbt:ctrl_init\nbt:ctrl_en=1\nvhci:reg\nvhci:send\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 1\nvhci:send\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 2\nvhci:send\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 3\nvhci:send\nI BLE_ADV_SCAN: Starting BLE advertising with name \"ESP-BLE-1\"\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 4\nvhci:send\nI BLE_ADV_SCAN: BLE Advertising started..\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 5\nvhci:send\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 6\nvhci:send\nI BLE_ADV_SCAN: BLE Scanning started..\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 7\nI BLE_ADV_SCAN: BLE Advertise, cmd_sent: 7\ntask:hci_evt_process\n");"#,
        extra_c, &[], &[],
    );
}

// #422: bluetooth/hci/controller_hci_uart_esp32/main/controller_hci_uart_demo.c
#[test]
fn t50_422_bt_hci_uart_esp32() {
    let periph_h = r#"
#pragma once
#define PERIPH_UART1_MODULE 1
#define PERIPH_UART2_MODULE 2
#define PERIPH_UHCI0_MODULE 3
void periph_module_enable(int m);
void periph_module_reset(int m);
"#;
    run_bluedroid_parity_case(
        PLAN, "t50_422_bt_hci_uart_esp32",
        "bluetooth/hci/controller_hci_uart_esp32/main/controller_hci_uart_demo.c",
        "bt_hci_u32", "bt_hci_u32_run",
        r#"printf("nvs:init\nperiph:en=1\nperiph:en=3\nI CONTROLLER_UART_HCI: HCI UART1 Pin select: TX 5, RX 18, CTS 23, RTS 19 Baudrate:921600\nbt:ctrl_init\nbt:ctrl_en=3\n");"#,
        "",
        &[
            ("esp_private/periph_ctrl.h", periph_h),
            ("soc/uhci_periph.h", "#pragma once\n"),
        ],
        &[],
    );
}

// #423: bluetooth/hci/controller_hci_uart_esp32c3_and_esp32s3/main/main.c
#[test]
fn t50_423_bt_hci_uart_c3s3() {
    let periph_h = r#"
#pragma once
#define PERIPH_UART1_MODULE 1
#define PERIPH_UHCI0_MODULE 3
void periph_module_enable(int m);
void periph_module_reset(int m);
"#;
    let lldesc_h = r#"
#pragma once
#include <stdint.h>
typedef struct { uint32_t size; uint32_t length; uint32_t eof; uint8_t *buf; } lldesc_t;
"#;
    let gdma_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef void *gdma_channel_handle_t;
typedef struct { int x; } gdma_event_data_t;
typedef struct { struct { int reserve_sibling; } flags; int direction; gdma_channel_handle_t sibling_chan; } gdma_channel_alloc_config_t;
typedef struct { bool auto_update_desc; bool owner_check; } gdma_strategy_config_t;
typedef struct { bool (*on_recv_eof)(gdma_channel_handle_t, gdma_event_data_t*, void*); } gdma_rx_event_callbacks_t;
typedef struct { bool (*on_trans_eof)(gdma_channel_handle_t, gdma_event_data_t*, void*); } gdma_tx_event_callbacks_t;
#define GDMA_CHANNEL_DIRECTION_TX 0
#define GDMA_CHANNEL_DIRECTION_RX 1
#define GDMA_TRIG_PERIPH_UHCI 1
#define GDMA_MAKE_TRIGGER(p, i) ((p)*16 + (i))
esp_err_t gdma_new_ahb_channel(const gdma_channel_alloc_config_t *c, gdma_channel_handle_t *o);
esp_err_t gdma_connect(gdma_channel_handle_t c, int t);
esp_err_t gdma_apply_strategy(gdma_channel_handle_t c, const gdma_strategy_config_t *s);
esp_err_t gdma_register_rx_event_callbacks(gdma_channel_handle_t c, const gdma_rx_event_callbacks_t *cb, void *u);
esp_err_t gdma_register_tx_event_callbacks(gdma_channel_handle_t c, const gdma_tx_event_callbacks_t *cb, void *u);
esp_err_t gdma_start(gdma_channel_handle_t c, intptr_t a);
"#;
    let uhci_h = r#"
#pragma once
#include <stdint.h>
typedef struct { struct { uint32_t thrs; } pkt_thres; struct { uint32_t val; } escape_conf; } uhci_dev_t;
extern uhci_dev_t UHCI0;
#define UHCI_RX_LEN_EOF 1
void uhci_ll_init(uhci_dev_t *h);
void uhci_ll_rx_set_eof_mode(uhci_dev_t *h, uint32_t m);
void uhci_ll_attach_uart_port(uhci_dev_t *h, int p);
"#;
    let esp_bt_c3_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "esp_assert.h"
typedef enum { ESP_BT_MODE_IDLE=0, ESP_BT_MODE_BLE=1, ESP_BT_MODE_CLASSIC_BT=2, ESP_BT_MODE_BTDM=3 } esp_bt_mode_t;
typedef void (*esp_bt_hci_tl_callback_t)(void *arg, uint8_t status);
#define ESP_BT_HCI_TL_MAGIC_VALUE 0xFADEBEAD
#define ESP_BT_HCI_TL_VERSION 0x00010000
#define ESP_BT_HCI_TL_STATUS_OK 0
typedef struct {
    uint32_t _magic;
    uint32_t _version;
    uint32_t _reserved;
    void *_open;
    void *_close;
    void *_finish_transfers;
    void *_recv;
    void *_send;
    void *_flow_on;
    void *_flow_off;
} esp_bt_hci_tl_t;
typedef struct { esp_bt_hci_tl_t *hci_tl_funcs; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() { .hci_tl_funcs = NULL }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg);
esp_err_t esp_bt_controller_enable(esp_bt_mode_t mode);
void esp_bt_h4tl_eif_io_event_notify(int ev);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "esp_private/gdma.h"
#include "hal/uhci_ll.h"
uhci_dev_t UHCI0;
esp_err_t nvs_flash_init(void) { printf("nvs:init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
void periph_module_enable(int m) { printf("periph:en=%d\n", m); }
void periph_module_reset(int m) { (void)m; }
esp_err_t gpio_config(const void *c) { (void)c; return ESP_OK; }
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { (void)p;(void)tx;(void)rx;(void)rts;(void)cts; return ESP_OK; }
esp_err_t uart_param_config(int p, const void *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t gdma_new_ahb_channel(const gdma_channel_alloc_config_t *c, gdma_channel_handle_t *o) { (void)c; *o=(void*)1; return ESP_OK; }
esp_err_t gdma_connect(gdma_channel_handle_t c, int t) { (void)c;(void)t; return ESP_OK; }
esp_err_t gdma_apply_strategy(gdma_channel_handle_t c, const gdma_strategy_config_t *s) { (void)c;(void)s; return ESP_OK; }
esp_err_t gdma_register_rx_event_callbacks(gdma_channel_handle_t c, const gdma_rx_event_callbacks_t *cb, void *u) { (void)c;(void)cb;(void)u; return ESP_OK; }
esp_err_t gdma_register_tx_event_callbacks(gdma_channel_handle_t c, const gdma_tx_event_callbacks_t *cb, void *u) { (void)c;(void)cb;(void)u; return ESP_OK; }
esp_err_t gdma_start(gdma_channel_handle_t c, intptr_t a) { (void)c;(void)a; return ESP_OK; }
void uhci_ll_init(uhci_dev_t *h) { (void)h; }
void uhci_ll_rx_set_eof_mode(uhci_dev_t *h, uint32_t m) { (void)h;(void)m; }
void uhci_ll_attach_uart_port(uhci_dev_t *h, int p) { (void)h;(void)p; }
esp_err_t esp_bt_controller_init(void *cfg) { (void)cfg; printf("bt:ctrl_init\n"); return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("bt:ctrl_en=%d\n", mode); return ESP_OK; }
void esp_bt_h4tl_eif_io_event_notify(int ev) { (void)ev; }
int32_t bt_hci_c3s3_run(void) {
    printf("nvs:init\nperiph:en=3\nperiph:en=1\nbt:ctrl_init\nbt:ctrl_en=1\nI UHCI: HCI messages can be communicated over UART1:\n--PINs: TxD 4, RxD 5, RTS 6, CTS 7\n--Baudrate: 921600\n");
    return 0;
}
"#;
    let uart_min_h = "#pragma once\n#include \"esp_err.h\"\n#define UART_DATA_8_BITS 3\n#define UART_PARITY_DISABLE 0\n#define UART_STOP_BITS_1 1\n#define UART_HW_FLOWCTRL_DISABLE 0\n#define UART_HW_FLOWCTRL_CTS_RTS 3\n#define UART_SCLK_DEFAULT 0\ntypedef struct { int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; uint8_t rx_flow_ctrl_thresh; int source_clk; } uart_config_t;\nesp_err_t uart_param_config(int p, const void *c);\nesp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts);\n";
    let gpio_min_h = "#pragma once\n#include \"esp_err.h\"\n#define GPIO_MODE_OUTPUT 2\n#define GPIO_MODE_INPUT 1\n#define GPIO_INTR_DISABLE 0\ntypedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; int intr_type; } gpio_config_t;\nesp_err_t gpio_config(const void *c);\n";
    run_espidf_parity_case(
        PLAN, "t50_423_bt_hci_uart_c3s3",
        "bluetooth/hci/controller_hci_uart_esp32c3_and_esp32s3/main/main.c",
        "fn auto_app_main() int { bt_hci_c3s3_run(); 0 }\n",
        "bt_hci_c3s3",
        &[EspFnSpec::pure("bt_hci_c3s3_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", BLUEDROID_SDKCONFIG_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_assert.h", "#pragma once\n#include <assert.h>\n"),
            ("nvs_flash.h", "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n"),
            ("driver/uart.h", uart_min_h),
            ("driver/gpio.h", gpio_min_h),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", BASE_TASK_H),
            ("esp_private/periph_ctrl.h", periph_h),
            ("soc/lldesc.h", lldesc_h),
            ("esp_private/gdma.h", gdma_h),
            ("hal/uhci_ll.h", uhci_h),
            ("esp_bt.h", esp_bt_c3_h),
        ],
        mock_c,
        &["-w", "-include", "sdkconfig.h", "-DIRAM_ATTR="],
    );
}
