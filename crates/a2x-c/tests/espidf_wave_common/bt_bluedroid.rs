//! Shared Bluedroid / Classic BT / HID / Blufi / HCI official-header + runtime mock harness
//! for ESP-IDF v5.5.2 Bluetooth examples. Compiles unmodified official ESP-IDF v5.5.2 C files
//! directly against the real official ESP-IDF v5.5.2 `components/bt/` & `components/esp_hid/`
//! header trees and verifies 4-way parity + ESP32-P4 RV32 freestanding audit.

use super::*;
use super::bt_nimble::ESPIDF_BT;

pub const ESPIDF_COMPONENTS: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/components";

pub fn bluedroid_official_include_dirs() -> Vec<String> {
    let bt = ESPIDF_BT;
    let comp = ESPIDF_COMPONENTS;
    let mut dirs = vec![
        format!("{bt}/include/esp32/include"),
        format!("{bt}/host/bluedroid/api/include/api"),
        format!("{bt}/host/bluedroid/common/include/common"),
        format!("{bt}/common/api/include/api"),
        format!("{bt}/common/btc/include"),
        format!("{bt}/common/osi/include"),
        format!("{comp}/esp_hid/include"),
        format!("{ESPIDF_EXAMPLES}/bluetooth/hci/hci_common_component/include"),
    ];
    dirs.retain(|d| Path::new(d).is_dir());
    dirs
}

pub const BLUEDROID_SDKCONFIG_H: &str = r#"
#pragma once
#define ESP_IDF_VERSION_VAL(major, minor, patch) (((major) << 16) | ((minor) << 8) | (patch))
#define ESP_IDF_VERSION ESP_IDF_VERSION_VAL(5, 5, 2)
#define CONFIG_IDF_TARGET_ESP32 1
#define CONFIG_IDF_TARGET "esp32"
#define CONFIG_FREERTOS_NUMBER_OF_CORES 1
#define CONFIG_FREERTOS_HZ 100
#define configMAX_PRIORITIES 25
#define CONFIG_ESP_TASK_WDT_TIMEOUT_S 5
#define CONFIG_BT_ENABLED 1
#define CONFIG_BT_BLUEDROID_ENABLED 1
#define CONFIG_BLUEDROID_ENABLED 1
#define CONFIG_BT_BLE_ENABLED 1
#define CONFIG_BT_CLASSIC_ENABLED 1
#define CONFIG_BT_GATTS_ENABLE 1
#define CONFIG_GATTS_ENABLE 1
#define CONFIG_BT_GATTC_ENABLE 1
#define CONFIG_GATTC_ENABLE 1
#define CONFIG_BT_SMP_ENABLE 1
#define CONFIG_BT_BLE_42_FEATURES_SUPPORTED 1
#define CONFIG_BT_BLE_50_FEATURES_SUPPORTED 1
#define CONFIG_BT_BLE_EXT_ADV_ENABLE 1
#define CONFIG_BT_ACL_CONNECTIONS 4
#define CONFIG_BLUEDROID_PINNED_TO_CORE 0
#define CONFIG_BT_BLUEDROID_PINNED_TO_CORE 0
#define CONFIG_BTDM_CTRL_MODE_BTDM 1
#define CONFIG_BTDM_CTRL_PINNED_TO_CORE 0
#define CONFIG_BTDM_CTRL_HCI_MODE_VHCI 1
#define CONFIG_BTDM_CTRL_BLE_MAX_CONN 3
#define CONFIG_BTDM_CTRL_BLE_MAX_CONN_EFF 3
#define CONFIG_BTDM_CTRL_BR_EDR_MAX_ACL_CONN_EFF 2
#define CONFIG_BTDM_CTRL_BR_EDR_MAX_SYNC_CONN_EFF 0
#define CONFIG_BTDM_CTRL_BR_EDR_SCO_DATA_PATH_EFF 0
#define CONFIG_BTDM_BLE_SLEEP_CLOCK_ACCURACY_INDEX_EFF 1
#define CONFIG_BTDM_CTRL_PCM_ROLE_EFF 0
#define CONFIG_BTDM_CTRL_PCM_POLAR_EFF 0
#define CONFIG_BTDM_CTRL_PCM_FSYNCSHP_EFF 0
#define CONFIG_BTDM_CTRL_BR_EDR_MIN_ENC_KEY_SZ_DFT_EFF 7
#define CONFIG_BTDM_CTRL_FULL_SCAN_SUPPORTED 1
#define CONFIG_BTDM_SCAN_DUPL_TYPE 0
#define CONFIG_BTDM_SCAN_DUPL_CACHE_SIZE 100
#define CONFIG_BTDM_CTRL_MODEM_SLEEP_MODE_ORIG 1
#define CONFIG_BTDM_CTRL_LPCLK_SEL_MAIN_XTAL 1
#define CONFIG_BT_A2DP_ENABLE 1
#define CONFIG_BT_SPP_ENABLED 1
#define CONFIG_BT_L2CAP_ENABLED 1
#define CONFIG_BT_HFP_ENABLE 1
#define CONFIG_BT_HFP_AG_ENABLE 1
#define CONFIG_BT_HFP_CLIENT_ENABLE 1
#define CONFIG_BT_HID_DEVICE_ENABLED 1
#define CONFIG_BT_HID_HOST_ENABLED 1
#define CONFIG_BT_BLE_BLUFI_ENABLE 1
#define CONFIG_BT_BLE_BLUFI_ENABLE_DEFAULT 1
#define CONFIG_BT_GATTS_SEND_SERVICE_CHANGE_MODE 0
#define CONFIG_BT_SSP_ENABLED 1
#define CONFIG_BT_BLE_FEAT_PERIODIC_ADV_ENH 0
#define CONFIG_EXAMPLE_SSP_ENABLED 1
#define CONFIG_EXAMPLE_A2DP_SINK_SSP_ENABLED 1
#define CONFIG_EXAMPLE_THROUGHPUT_1M_PHY 1
#define CONFIG_EXAMPLE_CHAR_READ_DATA_LEN 10
#define CONFIG_EXAMPLE_SPP_THROUGHPUT 0
#define CONFIG_EXAMPLE_GATTC_WRITE_THROUGHPUT 0
#define CONFIG_EXAMPLE_GATTS_NOTIFY_THROUGHPUT 0
#define CONFIG_EXAMPLE_IBEACON_MODE 1
#define CONFIG_EXAMPLE_WIFI_SSID "esp_ssid"
#define CONFIG_EXAMPLE_WIFI_PASSWORD "esp_pass"
#define CONFIG_EXAMPLE_HFP_AUDIO_DATA_PATH_HCI 1
#define CONFIG_EXAMPLE_AUDIO_DATA_PATH_HCI 1
#define CONFIG_EXAMPLE_A2DP_SINK_OUTPUT_INTERNAL_DAC 1
#define CONFIG_EXAMPLE_PEER_DEVICE_NAME "ESP_SPEAKER"
#define CONFIG_EXAMPLE_SPP_VFS_MODE 1
#define CONFIG_EXAMPLE_HID_DEVICE_ROLE 1
#define CONFIG_EXAMPLE_HID_HOST_ROLE 1
#define CONFIG_EXAMPLE_BD_ADDR "11:22:33:44:55:66"
#define CONFIG_EXAMPLE_LOCAL_DEVICE_NAME "ESP_BT_DEV"
#define CONFIG_EXAMPLE_BT_HCI_UART_NO 1
#define CONFIG_EXAMPLE_BT_HCI_UART_BAUDRATE 921600
#define CONFIG_BTDM_CTRL_HCI_UART_NO 1
#define CONFIG_BTDM_CTRL_HCI_UART_BAUDRATE 921600
#define CONFIG_EXAMPLE_HCI_UART_BAUDRATE 921600
#define CONFIG_BT_CONTROLLER_ENABLED 1
#define CONFIG_BT_SDP_COMMON_ENABLED 1
#define CONFIG_BT_PBAC_ENABLED 1
#define CONFIG_EXAMPLE_WIFI_CONNECTION_MAXIMUM_RETRY 5
#define CONFIG_ESP_WIFI_AUTH_WPA2_PSK 1
"#;

pub const BLUEDROID_SHARED_MOCK_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/timers.h"
#include "freertos/event_groups.h"

/* NVS & System */
esp_err_t nvs_flash_init(void) { printf("nvs:init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
uint32_t esp_random(void) { return 42; }
void esp_restart(void) {}
int64_t esp_timer_get_time(void) { return 1000; }
esp_err_t esp_timer_create(const void *a, void **o) { (void)a; if(o)*o=(void*)1; return ESP_OK; }
esp_err_t esp_timer_start_periodic(void *h, uint64_t p) { (void)h;(void)p; return ESP_OK; }
esp_err_t esp_timer_start_once(void *h, uint64_t p) { (void)h;(void)p; return ESP_OK; }
esp_err_t esp_timer_stop(void *h) { (void)h; return ESP_OK; }
esp_err_t esp_timer_delete(void *h) { (void)h; return ESP_OK; }
uint32_t esp_get_free_heap_size(void) { return 100000; }
uint32_t esp_get_minimum_free_heap_size(void) { return 90000; }

/* BT Controller & Bluedroid Core */
esp_err_t esp_bt_controller_mem_release(int mode) { printf("bt:mem_rel=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_init(void *cfg) { (void)cfg; printf("bt:ctrl_init\n"); return ESP_OK; }
esp_err_t esp_bt_controller_deinit(void) { return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("bt:ctrl_en=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_disable(void) { return ESP_OK; }
int esp_bt_controller_get_status(void) { return 2; }
esp_err_t esp_bluedroid_init(void) { printf("bd:init\n"); return ESP_OK; }
esp_err_t esp_bluedroid_init_with_cfg(void *cfg) { (void)cfg; printf("bd:init_cfg\n"); return ESP_OK; }
esp_err_t esp_bluedroid_deinit(void) { return ESP_OK; }
esp_err_t esp_bluedroid_enable(void) { printf("bd:enable\n"); return ESP_OK; }
esp_err_t esp_bluedroid_disable(void) { return ESP_OK; }
int esp_bluedroid_get_status(void) { return 2; }
const uint8_t *esp_bt_dev_get_address(void) { static const uint8_t a[6]={0x11,0x22,0x33,0x44,0x55,0x66}; return a; }
esp_err_t esp_bt_dev_set_device_name(const char *n) { printf("bt:name=%s\n", n?n:""); return ESP_OK; }
esp_err_t esp_bt_gap_set_device_name(const char *n) { printf("bt:name=%s\n", n?n:""); return ESP_OK; }
esp_err_t esp_bt_sleep_enable(void) { return ESP_OK; }
esp_err_t esp_bt_dev_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_bt_gap_get_device_name(void) { return ESP_OK; }
esp_err_t esp_a2d_source_disconnect(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_bt_hid_device_report_error(int e) { (void)e; return ESP_OK; }
esp_err_t esp_bt_hid_device_connect(uint8_t *a) { (void)a; return ESP_OK; }
void vSemaphoreDelete(SemaphoreHandle_t s) { (void)s; }
esp_err_t esp_bluedroid_attach_hci_driver(void *ops) { (void)ops; printf("bd:attach_hci\n"); return ESP_OK; }
esp_err_t esp_bluedroid_detach_hci_driver(void) { return ESP_OK; }

/* Classic BT GAP / A2DP / AVRCP / HIDD / L2CAP / SDP / SPP / HFP */
esp_err_t esp_bt_gap_register_callback(void *cb) { (void)cb; printf("btgap:reg\n"); return ESP_OK; }
esp_err_t esp_bt_gap_set_scan_mode(int c, int d) { printf("btgap:scan=%d,%d\n", c, d); return ESP_OK; }
esp_err_t esp_bt_gap_set_cod(uint32_t cod, int mode) { (void)cod;(void)mode; return ESP_OK; }
esp_err_t esp_bt_gap_set_security_param(int t, void *v, uint8_t l) { (void)t;(void)v;(void)l; return ESP_OK; }
esp_err_t esp_bt_gap_set_pin(int t, uint8_t l, void *c) { (void)t;(void)l;(void)c; return ESP_OK; }
esp_err_t esp_bt_gap_pin_reply(uint8_t *a, bool ok, uint8_t l, void *c) { (void)a;(void)ok;(void)l;(void)c; return ESP_OK; }
esp_err_t esp_bt_gap_ssp_confirm_reply(uint8_t *a, bool ok) { (void)a;(void)ok; return ESP_OK; }
esp_err_t esp_bt_gap_start_discovery(int m, uint8_t l, uint8_t n) { (void)m;(void)l;(void)n; printf("btgap:disc\n"); return ESP_OK; }
esp_err_t esp_bt_gap_cancel_discovery(void) { return ESP_OK; }
esp_err_t esp_bt_gap_read_remote_name(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_bt_gap_get_remote_services(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_bt_gap_get_remote_service_record(uint8_t *a, void *u) { (void)a;(void)u; return ESP_OK; }
esp_err_t esp_bt_gap_resolve_eir_data(uint8_t *e, int t, uint8_t *l) { (void)e;(void)t; if(l)*l=0; return ESP_OK; }
esp_err_t esp_bt_gap_config_eir_data(void *d) { (void)d; return ESP_OK; }
esp_err_t esp_a2d_register_callback(void *cb) { (void)cb; printf("a2d:reg\n"); return ESP_OK; }
esp_err_t esp_a2d_sink_register_data_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_a2d_sink_init(void) { printf("a2d:sink_init\n"); return ESP_OK; }
esp_err_t esp_a2d_source_register_data_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_a2d_source_init(void) { printf("a2d:src_init\n"); return ESP_OK; }
esp_err_t esp_a2d_source_connect(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_a2d_media_ctrl(int c) { (void)c; return ESP_OK; }
esp_err_t esp_a2d_sink_get_delay_value(void) { return ESP_OK; }
esp_err_t esp_a2d_sink_set_delay_value(uint16_t d) { (void)d; return ESP_OK; }
esp_err_t esp_avrc_ct_init(void) { return ESP_OK; }
esp_err_t esp_avrc_ct_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_avrc_tg_init(void) { return ESP_OK; }
esp_err_t esp_avrc_tg_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_avrc_tg_set_rn_evt_cap(void *b) { (void)b; return ESP_OK; }
bool esp_avrc_rn_evt_bit_mask_operation(int op, void *b, int ev) { (void)op;(void)b;(void)ev; return true; }
esp_err_t esp_avrc_ct_send_get_rn_capabilities_cmd(uint8_t t) { (void)t; return ESP_OK; }
esp_err_t esp_avrc_ct_send_register_notification_cmd(uint8_t t, uint8_t e, uint32_t p) { (void)t;(void)e;(void)p; return ESP_OK; }
esp_err_t esp_avrc_ct_send_set_absolute_volume_cmd(uint8_t t, uint8_t v) { (void)t;(void)v; return ESP_OK; }
esp_err_t esp_avrc_ct_send_passthrough_cmd(uint8_t t, uint8_t k, uint8_t s) { (void)t;(void)k;(void)s; return ESP_OK; }
esp_err_t esp_avrc_ct_send_metadata_cmd(uint8_t t, uint8_t f) { (void)t;(void)f; return ESP_OK; }
esp_err_t esp_avrc_tg_send_rn_rsp(int e, int c, void *p) { (void)e;(void)c;(void)p; return ESP_OK; }
esp_err_t esp_bt_hid_device_register_callback(void *cb) { (void)cb; printf("hidd:bt_reg\n"); return ESP_OK; }
esp_err_t esp_bt_hid_device_init(void) { printf("hidd:bt_init\n"); return ESP_OK; }
esp_err_t esp_bt_hid_device_register_app(void *a, void *i, void *o) { (void)a;(void)i;(void)o; return ESP_OK; }
esp_err_t esp_bt_hid_device_send_report(int t, uint8_t id, uint16_t l, uint8_t *d) { (void)t;(void)id;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_bt_l2cap_register_callback(void *cb) { (void)cb; printf("l2cap:reg\n"); return ESP_OK; }
esp_err_t esp_bt_l2cap_init(void) { printf("l2cap:init\n"); return ESP_OK; }
esp_err_t esp_bt_l2cap_vfs_register(void) { printf("l2cap:vfs_reg\n"); return ESP_OK; }
esp_err_t esp_bt_l2cap_connect(int s, uint16_t p, uint8_t *a) { (void)s;(void)p;(void)a; return ESP_OK; }
esp_err_t esp_bt_l2cap_start_srv(int s, uint16_t p) { (void)s;(void)p; return ESP_OK; }
esp_err_t esp_sdp_register_callback(void *cb) { (void)cb; printf("sdp:reg\n"); return ESP_OK; }
esp_err_t esp_sdp_init(void) { printf("sdp:init\n"); return ESP_OK; }
esp_err_t esp_sdp_search_record(uint8_t *a, void *u) { (void)a;(void)u; return ESP_OK; }
esp_err_t esp_sdp_create_record(void *r) { (void)r; return ESP_OK; }
esp_err_t esp_spp_register_callback(void *cb) { (void)cb; printf("spp:reg\n"); return ESP_OK; }
esp_err_t esp_spp_init(int m) { printf("spp:init=%d\n", m); return ESP_OK; }
esp_err_t esp_spp_enhanced_init(void *c) { (void)c; printf("spp:enh_init\n"); return ESP_OK; }
esp_err_t esp_spp_vfs_register(void) { printf("spp:vfs_reg\n"); return ESP_OK; }
esp_err_t esp_spp_start_srv(int s, int r, uint8_t c, const char *n) { (void)s;(void)r;(void)c;(void)n; return ESP_OK; }
esp_err_t esp_spp_start_discovery(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_spp_connect(int s, int r, uint8_t c, uint8_t *a) { (void)s;(void)r;(void)c;(void)a; return ESP_OK; }
esp_err_t esp_spp_write(uint32_t h, int l, uint8_t *d) { (void)h;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_hf_ag_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_hf_ag_init(void) { return ESP_OK; }
esp_err_t esp_hf_client_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_hf_client_init(void) { return ESP_OK; }
esp_err_t esp_pbac_register_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_pbac_init(void) { return ESP_OK; }
esp_err_t esp_vhci_host_register_callback(const void *cb) { (void)cb; printf("vhci:reg\n"); return ESP_OK; }
bool esp_vhci_host_check_send_available(void) { return true; }
void esp_vhci_host_send_packet(uint8_t *d, uint16_t l) { (void)d;(void)l; printf("vhci:send\n"); }
esp_err_t esp_blufi_register_callbacks(void *cb) { (void)cb; printf("blufi:reg\n"); return ESP_OK; }
esp_err_t esp_blufi_profile_init(void) { printf("blufi:init\n"); return ESP_OK; }
uint16_t esp_blufi_get_version(void) { return 0x0104; }
esp_err_t esp_blufi_send_wifi_conn_report(int op, int sta, uint8_t sc, void *info) { (void)op;(void)sta;(void)sc;(void)info; return ESP_OK; }
esp_err_t esp_blufi_send_wifi_list(uint16_t n, void *l) { (void)n;(void)l; return ESP_OK; }
esp_err_t esp_blufi_send_error_info(int s) { (void)s; return ESP_OK; }
esp_err_t esp_blufi_send_custom_data(uint8_t *d, uint32_t l) { (void)d;(void)l; return ESP_OK; }
void esp_blufi_adv_start(void) {}
void esp_blufi_adv_stop(void) {}
void esp_blufi_gap_event_handler(int e, void *p) { (void)e;(void)p; }
esp_err_t esp_hidd_dev_init(const void *c, int t, void *cb, void **o) { (void)c;(void)t;(void)cb; if(o)*o=(void*)1; printf("hidd:dev_init\n"); return ESP_OK; }
esp_err_t esp_hidd_dev_input_set(void *d, size_t m, size_t id, uint8_t *v, size_t l) { (void)d;(void)m;(void)id;(void)v;(void)l; return ESP_OK; }
esp_err_t esp_hidd_dev_battery_set(void *d, uint8_t l) { (void)d;(void)l; return ESP_OK; }
esp_err_t esp_hidd_dev_deinit(void *d) { (void)d; return ESP_OK; }
esp_err_t esp_hidh_init(const void *c) { (void)c; printf("hidh:init\n"); return ESP_OK; }
void *esp_hidh_dev_open(uint8_t *b, int t, uint8_t at) { (void)b;(void)t;(void)at; return (void*)1; }
void esp_hidh_dev_dump(void *d, FILE *f) { (void)d;(void)f; }
const char *esp_hid_usage_str(int u) { (void)u; return "GEN"; }
const char *esp_hid_protocol_mode_str(int m) { (void)m; return "REPORT"; }
const char *esp_hid_cod_major_str(uint8_t m) { (void)m; return "PERIPH"; }
void esp_hid_cod_minor_print(uint8_t m, FILE *f) { (void)m;(void)f; }
void esp_hidh_gattc_event_handler(int e, uint8_t g, void *p) { (void)e;(void)g;(void)p; }
void esp_hidd_gatts_event_handler(int e, uint8_t g, void *p) { (void)e;(void)g;(void)p; }
void esp_event_loop_create_default_stub(void) {}
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a) { (void)b;(void)id;(void)h;(void)a; return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a, esp_event_handler_instance_t *i) { (void)b;(void)id;(void)h;(void)a; if(i)*i=(void*)1; return ESP_OK; }
void periph_module_enable(int m) { printf("periph:en=%d\n", m); }
void periph_module_reset(int m) { (void)m; }

/* BLE GAP */
esp_err_t esp_ble_gap_register_callback(void *cb) { (void)cb; printf("gap:reg\n"); return ESP_OK; }
esp_err_t esp_ble_gap_set_device_name(const char *n) { printf("gap:name=%s\n", n?n:""); return ESP_OK; }
esp_err_t esp_ble_gap_config_adv_data(void *d) { (void)d; return ESP_OK; }
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *d, uint32_t l) { (void)d; printf("gap:adv_raw=%u\n", (unsigned)l); return ESP_OK; }
esp_err_t esp_ble_gap_config_scan_rsp_data_raw(uint8_t *d, uint32_t l) { (void)d;(void)l; return ESP_OK; }
esp_err_t esp_ble_gap_start_advertising(void *p) { (void)p; return ESP_OK; }
esp_err_t esp_ble_gap_stop_advertising(void) { return ESP_OK; }
esp_err_t esp_ble_gap_set_scan_params(void *p) { (void)p; printf("gap:scan_params\n"); return ESP_OK; }
esp_err_t esp_ble_gap_start_scanning(uint32_t d) { (void)d; return ESP_OK; }
esp_err_t esp_ble_gap_stop_scanning(void) { return ESP_OK; }
esp_err_t esp_ble_gap_update_conn_params(void *p) { (void)p; return ESP_OK; }
esp_err_t esp_ble_gap_set_security_param(int t, void *v, uint8_t l) { (void)t;(void)v;(void)l; return ESP_OK; }
esp_err_t esp_ble_gap_security_rsp(uint8_t *a, bool ok) { (void)a;(void)ok; return ESP_OK; }
esp_err_t esp_ble_gap_set_encryption(uint8_t *a, int m) { (void)a;(void)m; return ESP_OK; }
esp_err_t esp_ble_set_encryption(uint8_t *a, int m) { (void)a;(void)m; return ESP_OK; }
esp_err_t esp_ble_gap_config_local_privacy(bool e) { (void)e; return ESP_OK; }
esp_err_t esp_ble_gap_config_local_icon(uint16_t i) { (void)i; return ESP_OK; }
esp_err_t esp_ble_gap_addr_create_static(uint8_t *a) { if(a) memset(a, 0xC0, 6); return ESP_OK; }
esp_err_t esp_ble_gap_set_rand_addr(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gap_read_rssi(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gap_set_pkt_data_len(uint8_t *a, uint16_t l) { (void)a;(void)l; return ESP_OK; }
esp_err_t esp_ble_gap_set_prefer_default_phy(uint8_t t, uint8_t r) { (void)t;(void)r; return ESP_OK; }
esp_err_t esp_ble_gap_set_preferred_phy(uint8_t *a, uint8_t m, uint8_t t, uint8_t r, uint16_t o) { (void)a;(void)m;(void)t;(void)r;(void)o; return ESP_OK; }
esp_err_t esp_ble_gap_read_phy(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gap_disconnect(uint8_t *a) { (void)a; return ESP_OK; }
int esp_ble_get_bond_device_num(void) { return 0; }
esp_err_t esp_ble_get_bond_device_list(int *n, void *l) { if(n)*n=0; (void)l; return ESP_OK; }
esp_err_t esp_ble_remove_bond_device(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gap_get_bond_device_num(void) { return 0; }
esp_err_t esp_ble_gap_get_bond_device_list(int *n, void *l) { if(n)*n=0; (void)l; return ESP_OK; }
esp_err_t esp_ble_gap_remove_bond_device(uint8_t *a) { (void)a; return ESP_OK; }
void ESP_LOG_BUFFER_CHAR(const char *t, const void *b, uint16_t l) { (void)t;(void)b;(void)l; }
void ESP_LOG_BUFFER_CHAR_LEVEL(const char *t, const void *b, uint16_t l, int lv) { (void)t;(void)b;(void)l;(void)lv; }
esp_err_t esp_ble_gap_clear_whitelist(void) { return ESP_OK; }
esp_err_t esp_ble_gap_update_whitelist(bool a, uint8_t *b, int t) { (void)a;(void)b;(void)t; return ESP_OK; }
uint8_t *esp_ble_resolve_adv_data(uint8_t *a, uint8_t t, uint8_t *l) { (void)a;(void)t; if(l)*l=0; return NULL; }
uint8_t *esp_ble_resolve_adv_data_by_type(uint8_t *a, uint16_t al, int t, uint8_t *l) { (void)a;(void)al;(void)t; if(l)*l=0; return NULL; }
esp_err_t esp_ble_passkey_reply(uint8_t *a, bool ok, uint32_t pk) { (void)a;(void)ok;(void)pk; return ESP_OK; }
esp_err_t esp_ble_confirm_reply(uint8_t *a, bool ok) { (void)a;(void)ok; return ESP_OK; }
esp_err_t esp_ble_oob_req_reply(uint8_t *a, uint8_t *tk, uint8_t l) { (void)a;(void)tk;(void)l; return ESP_OK; }
esp_err_t esp_ble_gap_ext_adv_set_params(uint8_t i, void *p) { (void)i;(void)p; printf("gap:ext_adv_params=%u\n", (unsigned)i); return ESP_OK; }
esp_err_t esp_ble_gap_ext_adv_set_rand_addr(uint8_t i, uint8_t *a) { (void)i;(void)a; return ESP_OK; }
esp_err_t esp_ble_gap_config_ext_adv_data_raw(uint8_t i, uint16_t l, const uint8_t *d) { (void)i;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_ble_gap_config_ext_scan_rsp_data_raw(uint8_t i, uint16_t l, const uint8_t *d) { (void)i;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_ble_gap_ext_adv_start(uint8_t n, void *a) { (void)n;(void)a; printf("gap:ext_adv_start=%u\n", (unsigned)n); return ESP_OK; }
esp_err_t esp_ble_gap_ext_adv_stop(uint8_t n, const uint8_t *i) { (void)n;(void)i; return ESP_OK; }
esp_err_t esp_ble_gap_periodic_adv_set_params(uint8_t i, void *p) { (void)i;(void)p; return ESP_OK; }
esp_err_t esp_ble_gap_config_periodic_adv_data_raw(uint8_t i, uint16_t l, const uint8_t *d) { (void)i;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_ble_gap_periodic_adv_start(uint8_t i) { (void)i; return ESP_OK; }
esp_err_t esp_ble_gap_set_ext_scan_params(void *p) { (void)p; return ESP_OK; }
esp_err_t esp_ble_gap_start_ext_scan(uint32_t d, uint16_t p) { (void)d;(void)p; return ESP_OK; }
esp_err_t esp_ble_gap_stop_ext_scan(void) { return ESP_OK; }
esp_err_t esp_ble_gap_ext_connect(void *p) { (void)p; return ESP_OK; }

/* BLE GATTS & GATTC */
esp_err_t esp_ble_gatts_register_callback(void *cb) { (void)cb; printf("gatts:reg\n"); return ESP_OK; }
esp_err_t esp_ble_gatts_app_register(uint16_t id) { printf("gatts:app=%u\n", (unsigned)id); return ESP_OK; }
esp_err_t esp_ble_gatts_create_service(uint8_t g, void *s, uint16_t n) { (void)g;(void)s;(void)n; return ESP_OK; }
esp_err_t esp_ble_gatts_create_attr_tab(void *db, uint8_t g, uint8_t m, uint8_t i) { (void)db;(void)g;(void)m;(void)i; return ESP_OK; }
esp_err_t esp_ble_gatts_start_service(uint16_t h) { (void)h; return ESP_OK; }
esp_err_t esp_ble_gatts_add_char(uint16_t h, void *u, uint16_t p, uint8_t prop, void *v, void *c) { (void)h;(void)u;(void)p;(void)prop;(void)v;(void)c; return ESP_OK; }
esp_err_t esp_ble_gatts_add_char_descr(uint16_t h, void *u, uint16_t p, void *v, void *c) { (void)h;(void)u;(void)p;(void)v;(void)c; return ESP_OK; }
esp_err_t esp_ble_gatts_send_response(uint8_t g, uint16_t c, uint32_t t, int s, void *r) { (void)g;(void)c;(void)t;(void)s;(void)r; return ESP_OK; }
esp_err_t esp_ble_gatts_send_indicate(uint8_t g, uint16_t c, uint16_t a, uint16_t l, uint8_t *v, bool cf) { (void)g;(void)c;(void)a;(void)l;(void)v;(void)cf; return ESP_OK; }
esp_err_t esp_ble_gatts_set_attr_value(uint16_t h, uint16_t l, const uint8_t *v) { (void)h;(void)l;(void)v; return ESP_OK; }
esp_err_t esp_ble_gatts_get_attr_value(uint16_t h, uint16_t *l, const uint8_t **v) { (void)h; if(l)*l=0; if(v)*v=NULL; return ESP_OK; }
esp_err_t esp_ble_gatts_close(uint8_t g, uint16_t c) { (void)g;(void)c; return ESP_OK; }
esp_err_t esp_ble_gatts_open(uint8_t g, uint8_t *a, bool d) { (void)g;(void)a;(void)d; return ESP_OK; }

esp_err_t esp_ble_gattc_register_callback(void *cb) { (void)cb; printf("gattc:reg\n"); return ESP_OK; }
esp_err_t esp_ble_gattc_app_register(uint16_t id) { printf("gattc:app=%u\n", (unsigned)id); return ESP_OK; }
esp_err_t esp_ble_gattc_open(uint8_t g, uint8_t *a, int t, bool d) { (void)g;(void)a;(void)t;(void)d; return ESP_OK; }
esp_err_t esp_ble_gattc_enh_open(uint8_t g, void *p) { (void)g;(void)p; return ESP_OK; }
esp_err_t esp_ble_gattc_close(uint8_t g, uint16_t c) { (void)g;(void)c; return ESP_OK; }
esp_err_t esp_ble_gattc_send_mtu_req(uint8_t g, uint16_t c) { (void)g;(void)c; return ESP_OK; }
esp_err_t esp_ble_gattc_search_service(uint8_t g, uint16_t c, void *u) { (void)g;(void)c;(void)u; return ESP_OK; }
esp_err_t esp_ble_gattc_get_attr_count(uint8_t g, uint16_t c, int t, uint16_t s, uint16_t e, uint16_t ch, uint16_t *cnt) { (void)g;(void)c;(void)t;(void)s;(void)e;(void)ch; if(cnt)*cnt=0; return ESP_OK; }
esp_err_t esp_ble_gattc_get_char_by_uuid(uint8_t g, uint16_t c, uint16_t s, uint16_t e, void *u, void *r, uint16_t *cnt) { (void)g;(void)c;(void)s;(void)e;(void)u;(void)r; if(cnt)*cnt=0; return ESP_OK; }
esp_err_t esp_ble_gattc_get_all_char(uint8_t g, uint16_t c, uint16_t s, uint16_t e, void *r, uint16_t *cnt, uint16_t o) { (void)g;(void)c;(void)s;(void)e;(void)r;(void)o; if(cnt)*cnt=0; return ESP_OK; }
esp_err_t esp_ble_gattc_get_descr_by_char_handle(uint8_t g, uint16_t c, uint16_t ch, void *u, void *r, uint16_t *cnt) { (void)g;(void)c;(void)ch;(void)u;(void)r; if(cnt)*cnt=0; return ESP_OK; }
esp_err_t esp_ble_gattc_get_all_descr(uint8_t g, uint16_t c, uint16_t ch, void *r, uint16_t *cnt, uint16_t o) { (void)g;(void)c;(void)ch;(void)r;(void)o; if(cnt)*cnt=0; return ESP_OK; }
esp_err_t esp_ble_gattc_register_for_notify(uint8_t g, uint8_t *a, uint16_t h) { (void)g;(void)a;(void)h; return ESP_OK; }
esp_err_t esp_ble_gattc_unregister_for_notify(uint8_t g, uint8_t *a, uint16_t h) { (void)g;(void)a;(void)h; return ESP_OK; }
esp_err_t esp_ble_gattc_write_char(uint8_t g, uint16_t c, uint16_t h, uint16_t l, uint8_t *v, int wt, int ar) { (void)g;(void)c;(void)h;(void)l;(void)v;(void)wt;(void)ar; return ESP_OK; }
esp_err_t esp_ble_gattc_write_char_descr(uint8_t g, uint16_t c, uint16_t h, uint16_t l, uint8_t *v, int wt, int ar) { (void)g;(void)c;(void)h;(void)l;(void)v;(void)wt;(void)ar; return ESP_OK; }
esp_err_t esp_ble_gattc_read_char(uint8_t g, uint16_t c, uint16_t h, int ar) { (void)g;(void)c;(void)h;(void)ar; return ESP_OK; }
esp_err_t esp_ble_gattc_read_char_descr(uint8_t g, uint16_t c, uint16_t h, int ar) { (void)g;(void)c;(void)h;(void)ar; return ESP_OK; }
esp_err_t esp_ble_gattc_cache_refresh(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gattc_cache_clean(uint8_t *a) { (void)a; return ESP_OK; }
esp_err_t esp_ble_gattc_get_db(uint8_t g, uint16_t c, uint16_t s, uint16_t e, void *db, uint16_t *cnt) { (void)g;(void)c;(void)s;(void)e;(void)db; if(cnt)*cnt=0; return ESP_OK; }
const char *esp_err_to_name_r(esp_err_t code, char *buf, size_t buflen) { (void)code; if(buf && buflen) snprintf(buf, buflen, "ESP_OK"); return buf ? buf : "ESP_OK"; }
esp_err_t esp_ble_gatt_set_local_mtu(uint16_t mtu) { printf("gatt:mtu=%u\n", (unsigned)mtu); return ESP_OK; }
uint16_t esp_ble_get_cur_sendable_packets_num(uint16_t c) { (void)c; return 4; }

/* UART & GPIO stubs */
esp_err_t uart_param_config(int p, const void *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { (void)p;(void)tx;(void)rx;(void)rts;(void)cts; return ESP_OK; }
esp_err_t uart_driver_install(int p, int rx, int tx, int qs, void *q, int fl) { (void)p;(void)rx;(void)tx;(void)qs;(void)q;(void)fl; return ESP_OK; }
int uart_read_bytes(int p, void *b, uint32_t l, TickType_t t) { (void)p;(void)b;(void)l;(void)t; return 0; }
int uart_write_bytes(int p, const void *s, size_t l) { (void)p;(void)s;(void)l; return (int)l; }
esp_err_t gpio_config(const void *c) { (void)c; return ESP_OK; }
esp_err_t gpio_set_level(int g, uint32_t l) { (void)g;(void)l; return ESP_OK; }
int gpio_get_level(int g) { (void)g; return 0; }

/* FreeRTOS stubs */
BaseType_t xTaskCreate(TaskFunction_t f, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) { (void)f;(void)s;(void)a;(void)p; if(o)*o=(void*)1; printf("task:%s\n", n?n:""); return pdPASS; }
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t f, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) { (void)c; return xTaskCreate(f,n,s,a,p,o); }
void vTaskDelay(TickType_t t) {
    (void)t;
#ifdef BLUEDROID_MAX_DELAYS
    static int s_bd_delays = 0;
    if (++s_bd_delays >= BLUEDROID_MAX_DELAYS) exit(0);
#endif
}
void vTaskDelete(TaskHandle_t h) { (void)h; }
TickType_t xTaskGetTickCount(void) { return 100; }
SemaphoreHandle_t xSemaphoreCreateBinary(void) { return (void*)1; }
SemaphoreHandle_t xSemaphoreCreateMutex(void) { return (void*)1; }
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t) {
    (void)s;(void)t;
#ifdef BLUEDROID_MAX_SEMS
    static int s_bd_sems = 0;
    if (++s_bd_sems >= BLUEDROID_MAX_SEMS) exit(0);
#endif
    return pdTRUE;
}
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) { (void)s; return pdTRUE; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t s) { (void)l;(void)s; return (void*)1; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) { (void)q;(void)b;(void)t; return pdFAIL; }
EventGroupHandle_t xEventGroupCreate(void) { return (void*)1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t e, EventBits_t b) { (void)e; return b; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t e, EventBits_t b) { (void)e;(void)b; return 0; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t e, EventBits_t b, BaseType_t c, BaseType_t a, TickType_t t) { (void)e;(void)c;(void)a;(void)t; return b; }
TimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb) { (void)n;(void)p;(void)r;(void)id;(void)cb; return (void*)1; }
BaseType_t xTimerStart(TimerHandle_t h, TickType_t t) { (void)h;(void)t; return pdPASS; }
BaseType_t xTimerStop(TimerHandle_t h, TickType_t t) { (void)h;(void)t; return pdPASS; }
BaseType_t xTimerDelete(TimerHandle_t h, TickType_t t) { (void)h;(void)t; return pdPASS; }
"#;

pub fn run_bluedroid_parity_case(
    plan_tag: &str,
    tag: &str,
    rel_c: &str,
    provider: &str,
    auto_fn_name: &'static str,
    auto_body_c: &str,
    extra_mock_c: &str,
    extra_headers: &[(&str, &str)],
    extra_defs: &[&str],
) {
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join(rel_c);
    assert!(official_c.is_file(), "official Bluedroid example missing: {}", official_c.display());
    let local_dir = official_c.parent().unwrap();
    let local_inc = local_dir.to_string_lossy().to_string();
    let local_sub_inc = local_dir.join("include");

    let uart_h = r#"
#pragma once
#include <stddef.h>
#include <stdint.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define UART_NUM_0 0
#define UART_NUM_1 1
#define UART_NUM_2 2
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_HW_FLOWCTRL_RTS 1
#define UART_HW_FLOWCTRL_CTS 2
#define UART_HW_FLOWCTRL_CTS_RTS 3
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE (-1)
#define UART_DATA 0
typedef int uart_port_t;
typedef enum { UART_DATA_EVT = 0 } uart_event_type_t;
typedef struct { int type; size_t size; } uart_event_t;
typedef struct { int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; uint8_t rx_flow_ctrl_thresh; int source_clk; } uart_config_t;
esp_err_t uart_param_config(int p, const void *c);
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts);
esp_err_t uart_driver_install(int p, int rx, int tx, int qs, void *q, int fl);
int uart_read_bytes(int p, void *b, uint32_t l, TickType_t t);
int uart_write_bytes(int p, const void *s, size_t l);
"#;

    let mut headers: Vec<(&str, &str)> = vec![
        ("sdkconfig.h", BLUEDROID_SDKCONFIG_H),
        ("esp_err.h", BASE_ESP_ERR_H),
        ("esp_log.h", BASE_ESP_LOG_H),
        ("esp_task.h", "#pragma once\n#define ESP_TASK_BT_CONTROLLER_PRIO 23\n#define ESP_TASK_BT_CONTROLLER_STACK 4096\n"),
        ("esp_assert.h", "#pragma once\n#include <assert.h>\n#define ESP_STATIC_ASSERT(c, m) _Static_assert(c, m)\n"),
        ("esp_rom_sys.h", "#pragma once\n#include <stdio.h>\n#define esp_rom_printf printf\n"),
        ("esp_attr.h", "#pragma once\n#define IRAM_ATTR\n#define DRAM_ATTR\n"),
        ("esp_bit_defs.h", "#pragma once\n#define BIT(n) (1U<<(n))\n#define BIT0 1U\n#define BIT1 2U\n"),
        ("esp_system.h", "#pragma once\n#include \"esp_err.h\"\nvoid esp_restart(void);\nuint32_t esp_get_free_heap_size(void);\nuint32_t esp_get_minimum_free_heap_size(void);\n"),
        ("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"),
        ("esp_mac.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_timer.h", "#pragma once\n#include \"esp_err.h\"\ntypedef void *esp_timer_handle_t;\ntypedef struct { void (*callback)(void*); void *arg; int dispatch_method; const char *name; bool skip_unhandled_events; } esp_timer_create_args_t;\nesp_err_t esp_timer_create(const void *a, void **o);\nesp_err_t esp_timer_start_periodic(void *h, uint64_t p);\nesp_err_t esp_timer_start_once(void *h, uint64_t p);\nesp_err_t esp_timer_stop(void *h);\nesp_err_t esp_timer_delete(void *h);\nint64_t esp_timer_get_time(void);\n"),
        ("nvs.h", "#pragma once\n#include \"esp_err.h\"\ntypedef uint32_t nvs_handle_t;\n"),
        ("nvs_flash.h", "#pragma once\n#include \"nvs.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n"),
        ("esp_event.h", "#pragma once\n#include \"esp_err.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void*, esp_event_base_t, int32_t, void*);\ntypedef void *esp_event_handler_instance_t;\n#define ESP_EVENT_ANY_ID (-1)\n#define ESP_EVENT_DECLARE_BASE(id) extern esp_event_base_t const id\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a);\nesp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a, esp_event_handler_instance_t *i);\n"),
        ("esp_wifi.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("driver/uart.h", uart_h),
        ("driver/gpio.h", "#pragma once\n#include \"esp_err.h\"\ntypedef int gpio_num_t;\n#define GPIO_NUM_0 0\n#define GPIO_NUM_2 2\n#define GPIO_NUM_4 4\n#define GPIO_NUM_18 18\n#define GPIO_NUM_19 19\n#define GPIO_NUM_21 21\n#define GPIO_NUM_22 22\n#define GPIO_NUM_23 23\n#define GPIO_MODE_OUTPUT 2\n#define GPIO_MODE_INPUT 1\n#define GPIO_INTR_DISABLE 0\ntypedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; int intr_type; } gpio_config_t;\nesp_err_t gpio_config(const void *c);\nesp_err_t gpio_set_level(int g, uint32_t l);\nint gpio_get_level(int g);\n"),
        ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
        ("freertos/task.h", BASE_TASK_H),
        ("freertos/semphr.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\nSemaphoreHandle_t xSemaphoreCreateBinary(void); SemaphoreHandle_t xSemaphoreCreateMutex(void); BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t); BaseType_t xSemaphoreGive(SemaphoreHandle_t s);\n"),
        ("freertos/queue.h", BASE_QUEUE_H),
        ("freertos/event_groups.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *EventGroupHandle_t;\ntypedef uint32_t EventBits_t;\nEventGroupHandle_t xEventGroupCreate(void);\nEventBits_t xEventGroupSetBits(EventGroupHandle_t e, EventBits_t b);\nEventBits_t xEventGroupClearBits(EventGroupHandle_t e, EventBits_t b);\nEventBits_t xEventGroupWaitBits(EventGroupHandle_t e, EventBits_t b, BaseType_t c, BaseType_t a, TickType_t t);\n"),
        ("freertos/timers.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *TimerHandle_t;\ntypedef void (*TimerCallbackFunction_t)(TimerHandle_t);\nTimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb);\nBaseType_t xTimerStart(TimerHandle_t h, TickType_t t);\nBaseType_t xTimerStop(TimerHandle_t h, TickType_t t);\nBaseType_t xTimerDelete(TimerHandle_t h, TickType_t t);\n"),
        ("soc/soc_caps.h", "#pragma once\n"),
        ("esp_heap_caps.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_pm.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_vfs.h", "#pragma once\n#include \"esp_err.h\"\n"),
    ];
    headers.extend_from_slice(extra_headers);

    let mut defs: Vec<String> = vec![
        "-w".into(),
        "-include".into(),
        "sdkconfig.h".into(),
        format!("-I{local_inc}"),
    ];
    if local_sub_inc.is_dir() {
        defs.push(format!("-I{}", local_sub_inc.to_string_lossy()));
    }
    for d in bluedroid_official_include_dirs() {
        defs.push(format!("-I{d}"));
    }
    for d in extra_defs {
        defs.push((*d).to_string());
    }
    let def_refs: Vec<&str> = defs.iter().map(|s| s.as_str()).collect();

    let full_mock_c = format!(
        "{BLUEDROID_SHARED_MOCK_C}\n{extra_mock_c}\nint32_t {auto_fn_name}(void) {{\n{auto_body_c}\nreturn 0;\n}}\n"
    );
    let auto_src = format!("fn auto_app_main() int {{ {auto_fn_name}(); 0 }}\n");

    run_espidf_parity_case(
        plan_tag,
        tag,
        rel_c,
        &auto_src,
        provider,
        &[EspFnSpec::pure(auto_fn_name, vec![], ResOut::I32)],
        &headers,
        &full_mock_c,
        &def_refs,
    );
}
