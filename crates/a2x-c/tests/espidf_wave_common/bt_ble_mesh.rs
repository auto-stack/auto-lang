//! Shared ESP-BLE-Mesh official-header + runtime mock harness for ESP-IDF v5.5.2 ESP-BLE-Mesh examples.
//! Compiles unmodified official ESP-IDF v5.5.2 ESP-BLE-Mesh C files directly against the real official
//! ESP-IDF v5.5.2 ESP-BLE-Mesh header tree and verifies 4-way parity + ESP32-P4 RV32 freestanding audit.

use super::*;
use super::bt_nimble::ESPIDF_BT;

pub fn ble_mesh_official_include_dirs() -> Vec<String> {
    let bt = ESPIDF_BT;
    let ex = ESPIDF_EXAMPLES;
    let mut dirs = vec![
        format!("{bt}/include/esp32/include"),
        format!("{bt}/host/bluedroid/api/include/api"),
        format!("{bt}/esp_ble_mesh/api"),
        format!("{bt}/esp_ble_mesh/api/core/include"),
        format!("{bt}/esp_ble_mesh/api/models/include"),
        format!("{bt}/esp_ble_mesh/v1.1/api/core/include"),
        format!("{bt}/esp_ble_mesh/v1.1/api/models/include"),
        format!("{bt}/esp_ble_mesh/v1.1/include"),
        format!("{bt}/esp_ble_mesh/common/include"),
        format!("{bt}/esp_ble_mesh/common/tinycrypt/include"),
        format!("{bt}/esp_ble_mesh/core"),
        format!("{bt}/esp_ble_mesh/core/include"),
        format!("{bt}/esp_ble_mesh/models/common/include"),
        format!("{bt}/esp_ble_mesh/models/client/include"),
        format!("{bt}/esp_ble_mesh/models/server/include"),
        format!("{bt}/esp_ble_mesh/btc/include"),
        format!("{ex}/bluetooth/esp_ble_mesh/common_components/example_init"),
        format!("{ex}/bluetooth/esp_ble_mesh/common_components/example_nvs"),
        format!("{ex}/bluetooth/esp_ble_mesh/common_components/button/include"),
        format!("{ex}/bluetooth/esp_ble_mesh/common_components/fast_prov"),
        format!("{ex}/bluetooth/esp_ble_mesh/aligenie_demo/components/vendor_model/include"),
        format!("{ex}/bluetooth/esp_ble_mesh/aligenie_demo/main/include"),
    ];
    dirs.retain(|d| Path::new(d).is_dir());
    dirs
}

pub const BLE_MESH_SDKCONFIG_H: &str = r#"
#pragma once
#define ESP_IDF_VERSION_VAL(major, minor, patch) (((major) << 16) | ((minor) << 8) | (patch))
#define ESP_IDF_VERSION ESP_IDF_VERSION_VAL(5, 5, 2)
#define CONFIG_BT_ENABLED 1
#define CONFIG_BT_BLUEDROID_ENABLED 1
#define CONFIG_BLE_MESH 1
#define CONFIG_BLE_MESH_NODE 1
#define CONFIG_BLE_MESH_PROVISIONER 1
#define CONFIG_BLE_MESH_PROVISIONER_APP_KEY_COUNT 3
#define CONFIG_BLE_MESH_PROVISIONER_SUBNET_COUNT 3
#define CONFIG_BLE_MESH_PROVISIONER_RECV_HB_FILTER_SIZE 3
#define CONFIG_BLE_MESH_PB_ADV 1
#define CONFIG_BLE_MESH_PB_GATT 1
#define CONFIG_BLE_MESH_GATT_PROXY_SERVER 1
#define CONFIG_BLE_MESH_GATT_PROXY_CLIENT 1
#define CONFIG_BLE_MESH_RELAY 1
#define CONFIG_BLE_MESH_CFG_CLI 1
#define CONFIG_BLE_MESH_HEALTH_CLI 1
#define CONFIG_BLE_MESH_GENERIC_ONOFF_CLI 1
#define CONFIG_BLE_MESH_GENERIC_ONOFF_SRV 1
#define CONFIG_BLE_MESH_GENERIC_LEVEL_CLI 1
#define CONFIG_BLE_MESH_GENERIC_LEVEL_SRV 1
#define CONFIG_BLE_MESH_SENSOR_CLI 1
#define CONFIG_BLE_MESH_SENSOR_SRV 1
#define CONFIG_BLE_MESH_LIGHTING_SRV 1
#define CONFIG_BLE_MESH_LIGHT_LIGHTNESS_SRV 1
#define CONFIG_BLE_MESH_LIGHT_CTL_SRV 1
#define CONFIG_BLE_MESH_LIGHT_HSL_SRV 1
#define CONFIG_BLE_MESH_TIME_SCENE_SRV 1
#define CONFIG_BLE_MESH_DF_SRV 1
#define CONFIG_BLE_MESH_DF_CLI 1
#define CONFIG_BLE_MESH_RPR_SRV 1
#define CONFIG_BLE_MESH_RPR_CLI 1
#define CONFIG_BLE_MESH_V11_SUPPORT 1
#define CONFIG_BLE_MESH_FAST_PROV 1
#define CONFIG_BLE_MESH_SETTINGS 1
#define CONFIG_BLE_MESH_SUBNET_COUNT 3
#define CONFIG_BLE_MESH_APP_KEY_COUNT 3
#define CONFIG_BLE_MESH_MODEL_KEY_COUNT 3
#define CONFIG_BLE_MESH_MODEL_GROUP_COUNT 3
#define CONFIG_BLE_MESH_LABEL_COUNT 3
#define CONFIG_BLE_MESH_CRPL 10
#define CONFIG_BLE_MESH_MSG_CACHE_SIZE 10
#define CONFIG_BLE_MESH_ADV_BUF_COUNT 10
#define CONFIG_BLE_MESH_IVU_DIVIDER 4
#define CONFIG_BLE_MESH_TX_SEG_MSG_COUNT 2
#define CONFIG_BLE_MESH_RX_SEG_MSG_COUNT 2
#define CONFIG_BLE_MESH_RX_SDU_MAX 384
#define CONFIG_BLE_MESH_TX_SEG_MAX 3
#define CONFIG_BLE_MESH_PROV_SAME_TIME 2
#define CONFIG_BLE_MESH_MAX_PROV_NODES 10
#define CONFIG_BLE_MESH_PBA_SAME_TIME 2
#define CONFIG_BLE_MESH_PBG_SAME_TIME 2
#define CONFIG_BLE_MESH_STORE_TIMEOUT 2
#define CONFIG_BLE_MESH_SEQ_STORE_RATE 128
#define CONFIG_BLE_MESH_RPL_STORE_TIMEOUT 600
#define CONFIG_BLE_MESH_PROXY_FILTER_SIZE 3
#define CONFIG_BLE_MESH_PROVISIONER_RECV_HB 1
#define CONFIG_BLE_MESH_NODE_RECV_HB 1
#define CONFIG_BLE_MESH_USE_DUPLICATE_SCAN 1
#define CONFIG_BLE_MESH_FAST_PROV_MAX_NODE_NUM 10
#define CONFIG_BLE_MESH_FAST_PROV_MAX_GROUP_NUM 10
#define CONFIG_BLE_MESH_RPR_SRV_ACTIVE_SCAN_LE_ADV_REPORT_MAX_SIZE 5
#define CONFIG_BLE_MESH_DF_MAX_PATH_NUM 4
#define CONFIG_BLE_MESH_MAX_DIRECTED_FORWARDING_TABLE_ENTRIES 4
#define CONFIG_IDF_TARGET_ESP32 1
#define CONFIG_IDF_TARGET "esp32"
#define CONFIG_ESP_TASK_WDT_TIMEOUT_S 5
#define CONFIG_BLE_MESH_ESP_WROVER 1
#define CONFIG_LIGHT_BLINK_PERIOD_MS 500
#define CONFIG_ALI_GENIE_PRODUCT_ID 1001
#define CONFIG_ALI_GENIE_DEVICE_SECRET "0123456789abcdef0123456789abcdef"
#define CONFIG_TRIPLES_PRODUCT_ID 1001
#define CONFIG_TRIPLES_DEVICE_NAME "aabbccddeeff"
#define CONFIG_TRIPLES_DEVICE_SECRET "0123456789abcdef0123456789abcdef"
#define LED_R 0
#define LED_G 2
#define LED_B 4
"#;

pub const BLE_MESH_SHARED_MOCK_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_log.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/timers.h"

esp_err_t nvs_flash_init(void) { printf("nvs:init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t bluetooth_init(void) { printf("bt:init\n"); return ESP_OK; }
void ble_mesh_get_dev_uuid(uint8_t *dev_uuid) { if (dev_uuid) memset(dev_uuid, 0x22, 16); printf("mesh:uuid\n"); }
esp_err_t ble_mesh_nvs_open(uint32_t *h) { if(h)*h=1; return ESP_OK; }
esp_err_t ble_mesh_nvs_store(uint32_t h, const char *k, const void *d, size_t l) { (void)h;(void)k;(void)d;(void)l; return ESP_OK; }
esp_err_t ble_mesh_nvs_restore(uint32_t h, const char *k, void *d, size_t l, bool *e) { (void)h;(void)k;(void)d;(void)l; if(e)*e=false; return ESP_OK; }
esp_err_t board_init(void) { printf("board:init\n"); return ESP_OK; }
void board_led_operation(uint8_t pin, uint8_t onoff) { (void)pin;(void)onoff; }
void board_led_operation_auto_close(uint8_t pin, uint8_t onoff, uint32_t ms) { (void)pin;(void)onoff;(void)ms; }
void board_prov_complete(void) {}
uint8_t led_state[64];

esp_err_t esp_ble_mesh_register_prov_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_config_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_config_client_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_generic_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_generic_client_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_sensor_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_sensor_client_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_lighting_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_time_scene_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_custom_model_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_df_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_df_client_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_rpr_server_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_register_rpr_client_callback(void *cb) { (void)cb; return ESP_OK; }
esp_err_t esp_ble_mesh_init(void *prov, void *comp) { (void)prov;(void)comp; printf("mesh:init\n"); return ESP_OK; }
esp_err_t esp_ble_mesh_node_prov_enable(int b) { printf("mesh:node_prov=%d\n", b); return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_prov_enable(int b) { printf("mesh:prov_en=%d\n", b); return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_set_dev_uuid_match(const uint8_t *m, uint8_t l, uint8_t o, bool n) { (void)m;(void)l;(void)o;(void)n; return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_add_local_app_key(const uint8_t *k, uint16_t n, uint16_t a) { (void)k;(void)n;(void)a; return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_bind_app_key_to_local_model(uint16_t e, uint16_t a, uint16_t m, uint16_t c) { (void)e;(void)a;(void)m;(void)c; return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_add_unprov_dev(void *d, int f) { (void)d;(void)f; return ESP_OK; }
esp_err_t esp_ble_mesh_provisioner_set_node_name(uint16_t i, const char *n) { (void)i;(void)n; return ESP_OK; }
const char *esp_ble_mesh_provisioner_get_node_name(uint16_t i) { (void)i; return "node"; }
void *esp_ble_mesh_provisioner_get_node_with_addr(uint16_t a) { (void)a; return NULL; }
esp_err_t esp_ble_mesh_provisioner_store_node_comp_data(uint16_t a, uint8_t *d, uint16_t l) { (void)a;(void)d;(void)l; return ESP_OK; }
esp_err_t esp_ble_mesh_node_add_local_app_key(const uint8_t *k, uint16_t n, uint16_t a) { (void)k;(void)n;(void)a; return ESP_OK; }
esp_err_t esp_ble_mesh_node_bind_app_key_to_local_model(uint16_t e, uint16_t a, uint16_t m, uint16_t c) { (void)e;(void)a;(void)m;(void)c; return ESP_OK; }
esp_err_t esp_ble_mesh_client_model_init(void *m) { (void)m; return ESP_OK; }
esp_err_t esp_ble_mesh_client_model_send_msg(void *m, void *c, uint32_t op, uint16_t l, uint8_t *d, int32_t t, bool r, int role) { (void)m;(void)c;(void)op;(void)l;(void)d;(void)t;(void)r;(void)role; return ESP_OK; }
esp_err_t esp_ble_mesh_server_model_send_msg(void *m, void *c, uint32_t op, uint16_t l, uint8_t *d) { (void)m;(void)c;(void)op;(void)l;(void)d; return ESP_OK; }
esp_err_t esp_ble_mesh_model_publish(void *m, uint32_t op, uint16_t l, uint8_t *d, int r) { (void)m;(void)op;(void)l;(void)d;(void)r; return ESP_OK; }
esp_err_t esp_ble_mesh_config_client_get_state(void *p, void *g) { (void)p;(void)g; return ESP_OK; }
esp_err_t esp_ble_mesh_config_client_set_state(void *p, void *s) { (void)p;(void)s; return ESP_OK; }
esp_err_t esp_ble_mesh_generic_client_get_state(void *p, void *g) { (void)p;(void)g; return ESP_OK; }
esp_err_t esp_ble_mesh_generic_client_set_state(void *p, void *s) { (void)p;(void)s; return ESP_OK; }
esp_err_t esp_ble_mesh_sensor_client_get_state(void *p, void *g) { (void)p;(void)g; return ESP_OK; }
esp_err_t esp_ble_mesh_df_client_set_state(void *p, void *s) { (void)p;(void)s; return ESP_OK; }
esp_err_t esp_ble_mesh_enable_directed_forwarding(uint16_t n, bool df, bool dr) { (void)n;(void)df;(void)dr; return ESP_OK; }
esp_err_t esp_ble_mesh_rpr_client_send(void *p, void *m) { (void)p;(void)m; return ESP_OK; }
esp_err_t esp_ble_mesh_rpr_client_action(int a, void *p) { (void)a;(void)p; return ESP_OK; }
uint16_t esp_ble_mesh_get_primary_element_address(void) { return 0x0001; }
uint8_t esp_ble_mesh_get_element_count(void) { return 1; }
void *esp_ble_mesh_find_element(uint16_t a) { (void)a; return NULL; }
void *esp_ble_mesh_find_sig_model(const void *e, uint16_t id) { (void)e;(void)id; return NULL; }
uint16_t *esp_ble_mesh_is_model_subscribed_to_group(void *m, uint16_t g) { (void)m;(void)g; return NULL; }
esp_err_t esp_ble_mesh_node_local_reset(void) { return ESP_OK; }
bool esp_ble_mesh_node_is_provisioned(void) { return false; }

/* Mesh core/adapter/fast-prov helpers */
const char *bt_hex(const void *b, size_t l) { (void)b;(void)l; return "00"; }
int bt_mesh_atomic_get(const void *t) { (void)t; return 0; }
int bt_mesh_atomic_or(void *t, int v) { (void)t;(void)v; return 0; }
int bt_mesh_atomic_and(void *t, int v) { (void)t;(void)v; return 0; }
int bt_mesh_test_start_scanning(bool f) { (void)f; return 0; }
int bt_mesh_test_stop_scanning(void) { return 0; }
int bt_mesh_test_update_white_list(void *p) { (void)p; return 0; }
void net_buf_simple_add_u8(void *b, uint8_t v) { (void)b;(void)v; }
void k_delayed_work_init(void *w, void *h) { (void)w;(void)h; }
void k_delayed_work_submit(void *w, int32_t d) { (void)w;(void)d; }
void k_delayed_work_cancel(void *w) { (void)w; }
int64_t esp_timer_get_time(void) { return 1000; }
uint32_t esp_random(void) { return 42; }
void esp_restart(void) {}
uint32_t fast_prov_cli_flags = 0;
uint8_t send_self_prov_node_addr_timer[64];
esp_err_t example_fast_prov_server_init(void *m) { (void)m; return ESP_OK; }
esp_err_t example_fast_prov_server_recv_msg(void *m, void *c, void *b) { (void)m;(void)c;(void)b; return ESP_OK; }
esp_err_t example_fast_prov_client_recv_status(void *m, void *c, uint16_t l, const uint8_t *d) { (void)m;(void)c;(void)l;(void)d; return ESP_OK; }
esp_err_t example_fast_prov_client_recv_timeout(uint32_t op, void *m, void *c) { (void)op;(void)m;(void)c; return ESP_OK; }
esp_err_t example_handle_fast_prov_info_set_comp_evt(void *m, uint8_t s, uint8_t a) { (void)m;(void)s;(void)a; return ESP_OK; }
esp_err_t example_handle_fast_prov_action_set_comp_evt(void *m, uint8_t a) { (void)m;(void)a; return ESP_OK; }
esp_err_t example_handle_fast_prov_status_send_comp_evt(int e, uint32_t op, void *m, void *c) { (void)e;(void)op;(void)m;(void)c; return ESP_OK; }
esp_err_t example_handle_config_app_key_add_evt(uint16_t n, uint16_t a) { (void)n;(void)a; return ESP_OK; }
esp_err_t example_send_config_appkey_add(void *m, void *p, void *a) { (void)m;(void)p;(void)a; return ESP_OK; }
esp_err_t example_send_fast_prov_info_set(void *m, void *p, void *s) { (void)m;(void)p;(void)s; return ESP_OK; }
void example_send_self_prov_node_addr(void *w) { (void)w; }
bool example_is_node_exist(const uint8_t *u) { (void)u; return false; }
esp_err_t example_store_node_info(const uint8_t *u, uint16_t a, uint8_t e, uint16_t n, uint16_t ak, uint8_t f) { (void)u;(void)a;(void)e;(void)n;(void)ak;(void)f; return ESP_OK; }
void *example_get_node_info(uint16_t a) { (void)a; return NULL; }
esp_err_t example_store_remote_node_address(uint16_t a) { (void)a; return ESP_OK; }

/* FreeRTOS stubs */
BaseType_t xTaskCreate(TaskFunction_t f, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) { (void)f;(void)s;(void)a;(void)p; if(o)*o=(void*)1; printf("task:%s\n", n?n:""); return pdPASS; }
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }
SemaphoreHandle_t xSemaphoreCreateBinary(void) { return (void*)1; }
SemaphoreHandle_t xSemaphoreCreateMutex(void) { return (void*)1; }
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t) { (void)s;(void)t; return pdTRUE; }
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) { (void)s; return pdTRUE; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t s) { (void)l;(void)s; return (void*)1; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) { (void)q;(void)b;(void)t; return pdFAIL; }
TimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb) { (void)n;(void)p;(void)r;(void)id;(void)cb; return (void*)1; }
"#;

pub fn run_ble_mesh_parity_case(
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
    assert!(official_c.is_file(), "official ESP-BLE-Mesh example missing: {}", official_c.display());
    let local_inc = official_c.parent().unwrap().to_string_lossy().to_string();

    let mut headers: Vec<(&str, &str)> = vec![
        ("sdkconfig.h", BLE_MESH_SDKCONFIG_H),
        ("esp_err.h", BASE_ESP_ERR_H),
        ("esp_log.h", BASE_ESP_LOG_H),
        ("esp_task.h", "#pragma once\n#define ESP_TASK_BT_CONTROLLER_PRIO 23\n#define ESP_TASK_BT_CONTROLLER_STACK 4096\n"),
        ("esp_assert.h", "#pragma once\n#include <assert.h>\n#define ESP_STATIC_ASSERT(c, m) _Static_assert(c, m)\n"),
        ("esp_rom_sys.h", "#pragma once\n#include <stdio.h>\n#define esp_rom_printf printf\n"),
        ("esp_attr.h", "#pragma once\n#define IRAM_ATTR\n#define DRAM_ATTR\n"),
        ("esp_bit_defs.h", "#pragma once\n#define BIT(n) (1U<<(n))\n#define BIT0 1U\n#define BIT1 2U\n"),
        ("esp_system.h", "#pragma once\n#include \"esp_err.h\"\nvoid esp_restart(void);\n"),
        ("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"),
        ("esp_mac.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_timer.h", "#pragma once\n#include \"esp_err.h\"\ntypedef void *esp_timer_handle_t;\ntypedef struct { void (*callback)(void*); void *arg; const char *name; } esp_timer_create_args_t;\nesp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o);\nesp_err_t esp_timer_start_once(esp_timer_handle_t h, uint64_t p);\nesp_err_t esp_timer_stop(esp_timer_handle_t h);\nint64_t esp_timer_get_time(void);\n"),
        ("nvs_flash.h", "#pragma once\n#include \"esp_err.h\"\ntypedef uint32_t nvs_handle_t;\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n"),
        ("driver/gpio.h", "#pragma once\n#include \"esp_err.h\"\ntypedef int gpio_num_t;\n#define GPIO_NUM_0 0\n#define GPIO_NUM_2 2\n#define GPIO_NUM_4 4\n#define GPIO_NUM_25 25\n#define GPIO_NUM_26 26\n#define GPIO_NUM_27 27\n"),
        ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
        ("freertos/task.h", BASE_TASK_H),
        ("freertos/semphr.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\nSemaphoreHandle_t xSemaphoreCreateBinary(void); SemaphoreHandle_t xSemaphoreCreateMutex(void); BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t); BaseType_t xSemaphoreGive(SemaphoreHandle_t s);\n"),
        ("freertos/queue.h", BASE_QUEUE_H),
        ("freertos/timers.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *TimerHandle_t;\ntypedef void (*TimerCallbackFunction_t)(TimerHandle_t);\nTimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb);\n"),
        ("soc/soc_caps.h", "#pragma once\n"),
        ("esp_heap_caps.h", "#pragma once\n#include \"esp_err.h\"\n"),
    ];
    headers.extend_from_slice(extra_headers);

    let mut defs: Vec<String> = vec![
        "-w".into(),
        "-include".into(),
        "sdkconfig.h".into(),
        format!("-I{local_inc}"),
    ];
    for d in ble_mesh_official_include_dirs() {
        defs.push(format!("-I{d}"));
    }
    for d in extra_defs {
        defs.push((*d).to_string());
    }
    let def_refs: Vec<&str> = defs.iter().map(|s| s.as_str()).collect();

    let full_mock_c = format!(
        "{BLE_MESH_SHARED_MOCK_C}\n{extra_mock_c}\nint32_t {auto_fn_name}(void) {{\n{auto_body_c}\nreturn 0;\n}}\n"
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
