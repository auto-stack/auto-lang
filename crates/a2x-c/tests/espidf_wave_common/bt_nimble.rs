//! Shared NimBLE official-header + runtime mock harness for ESP-IDF v5.5.2 NimBLE example waves.
//! Compiles unmodified official ESP-IDF v5.5.2 NimBLE C files directly against the real official
//! ESP-IDF v5.5.2 NimBLE header tree and verifies 4-way parity (`Official C == AA2C-opt == AA2C-std == RA2C`)
//! plus ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` zero-leak audit.

use super::*;

pub const ESPIDF_BT: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/components/bt";

pub fn nimble_official_include_dirs() -> Vec<String> {
    let bt = ESPIDF_BT;
    let ex = ESPIDF_EXAMPLES;
    let nr = format!("{bt}/host/nimble/nimble");
    let pr = format!("{nr}/porting");
    let candidates = vec![
        format!("{bt}/host/nimble/port/include"),
        format!("{nr}/nimble/include"),
        format!("{nr}/nimble/transport/include"),
        format!("{nr}/nimble/host/include"),
        format!("{nr}/nimble/host/src"),
        format!("{nr}/nimble/host/util/include"),
        format!("{nr}/nimble/host/mesh/include"),
        format!("{nr}/nimble/host/services/ans/include"),
        format!("{nr}/nimble/host/services/bas/include"),
        format!("{nr}/nimble/host/services/cts/include"),
        format!("{nr}/nimble/host/services/dis/include"),
        format!("{nr}/nimble/host/services/gap/include"),
        format!("{nr}/nimble/host/services/gatt/include"),
        format!("{nr}/nimble/host/services/hid/include"),
        format!("{nr}/nimble/host/services/ras/include"),
        format!("{nr}/nimble/host/services/htp/include"),
        format!("{nr}/nimble/host/services/ias/include"),
        format!("{nr}/nimble/host/services/lls/include"),
        format!("{nr}/nimble/host/services/tps/include"),
        format!("{nr}/nimble/host/services/prox/include"),
        format!("{nr}/nimble/host/store/config/include"),
        format!("{nr}/ext/tinycrypt/include"),
        format!("{pr}/nimble/include"),
        format!("{pr}/npl/freertos/include"),
        format!("{bt}/host/nimble/esp-hci/include"),
        format!("{ex}/bluetooth/nimble/common/nimble_peripheral_utils"),
        format!("{ex}/bluetooth/nimble/common/nimble_central_utils"),
        format!("{ex}/bluetooth/nimble/ble_cte/common_components/cte_config"),
    ];
    candidates.into_iter().filter(|d| Path::new(d).is_dir()).collect()
}

pub const NIMBLE_SDKCONFIG_H: &str = r#"
#pragma once
#define CONFIG_BT_NIMBLE_ENABLED 1
#define CONFIG_BT_NIMBLE_50_FEATURE_SUPPORT 1
#define CONFIG_BT_NIMBLE_EXT_ADV 1
#define CONFIG_BT_NIMBLE_EXT_ADV_MAX_SIZE 251
#define CONFIG_BT_NIMBLE_MAX_EXT_ADV_INSTANCES 5
#define CONFIG_BT_NIMBLE_ENABLE_PERIODIC_ADV 1
#define CONFIG_BT_NIMBLE_MAX_PERIODIC_SYNCS 1
#ifndef CONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES
#define CONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES 0
#endif
#define CONFIG_BT_NIMBLE_PERIODIC_ADV_ENH 0
#define CONFIG_BT_NIMBLE_PERIODIC_ADV_ENH_ENABLE 0
#define CONFIG_BT_NIMBLE_CHANNEL_SOUNDING 1
#define CONFIG_BT_NIMBLE_AOA_AOD 1
#define CONFIG_BT_NIMBLE_OPTIMIZE_MULTI_CONN 1
#define CONFIG_BT_NIMBLE_MAX_CONNECTIONS 3
#define CONFIG_BT_NIMBLE_MAX_BONDS 3
#define CONFIG_BT_NIMBLE_MAX_CCCDS 8
#define CONFIG_BT_NIMBLE_NVS_PERSIST 1
#define CONFIG_BT_NIMBLE_ROLE_CENTRAL 1
#define CONFIG_BT_NIMBLE_ROLE_PERIPHERAL 1
#define CONFIG_BT_NIMBLE_ROLE_BROADCASTER 1
#define CONFIG_BT_NIMBLE_ROLE_OBSERVER 1
#define CONFIG_BT_NIMBLE_SECURITY_ENABLE 1
#define CONFIG_BT_NIMBLE_SM_LEGACY 1
#define CONFIG_BT_NIMBLE_SM_SC 1
#define CONFIG_BT_NIMBLE_L2CAP_COC_MAX_NUM 2
#define CONFIG_BT_NIMBLE_ATT_PREFERRED_MTU 256
#define CONFIG_BT_NIMBLE_GATT_MAX_PROCS 4
#define CONFIG_BT_NIMBLE_GAP_DEVICE_NAME_MAX_LEN 31
#define CONFIG_BT_NIMBLE_SVC_GAP_DEVICE_NAME "nimble"
#define CONFIG_BT_NIMBLE_GAP_SERVICE 1
#define CONFIG_BT_NIMBLE_GATT_SERVICE 1
#define CONFIG_BT_NIMBLE_HOST_TASK_STACK_SIZE 4096
#define CONFIG_BT_NIMBLE_PINNED_TO_CORE 0
#define CONFIG_BT_NIMBLE_CRYPTO_STACK_MBEDTLS 0
#define CONFIG_BT_NIMBLE_LOG_LEVEL 3
#define CONFIG_BT_NIMBLE_MSYS_1_BLOCK_COUNT 12
#define CONFIG_BT_NIMBLE_MSYS_1_BLOCK_SIZE 256
#define CONFIG_BT_NIMBLE_MSYS_2_BLOCK_COUNT 24
#define CONFIG_BT_NIMBLE_MSYS_2_BLOCK_SIZE 320
#define CONFIG_BT_NIMBLE_TRANSPORT_ACL_FROM_LL_COUNT 24
#define CONFIG_BT_NIMBLE_TRANSPORT_ACL_SIZE 255
#define CONFIG_BT_NIMBLE_TRANSPORT_EVT_SIZE 70
#define CONFIG_BT_NIMBLE_TRANSPORT_EVT_COUNT 30
#define CONFIG_BT_NIMBLE_TRANSPORT_EVT_DISCARD_COUNT 8
#define CONFIG_BT_NIMBLE_RPA_TIMEOUT 900
#define CONFIG_BT_NIMBLE_STATIC_PASSKEY 0
#define CONFIG_BT_NIMBLE_SVC_HID_MAX_RPTS 5
#define CONFIG_BT_NIMBLE_PROX_SERVICE 1
#define CONFIG_BT_NIMBLE_ANS_SERVICE 1
#define CONFIG_BT_NIMBLE_CTS_SERVICE 1
#define CONFIG_BT_NIMBLE_HTP_SERVICE 1
#define CONFIG_BT_NIMBLE_SPS_SERVICE 1
#define CONFIG_BT_NIMBLE_HR_SERVICE 1
#define CONFIG_BT_NIMBLE_HID_SERVICE 1
#define CONFIG_BT_NIMBLE_BAS_SERVICE 1
#define CONFIG_BT_NIMBLE_DIS_SERVICE 1
#define CONFIG_BT_NIMBLE_RAS_SERVICE 1
#define CONFIG_BT_NIMBLE_MESH 1
#define CONFIG_BT_NIMBLE_MESH_PROV 1
#define CONFIG_BT_NIMBLE_MESH_PB_ADV 1
#define CONFIG_BT_NIMBLE_MESH_PB_GATT 1
#define CONFIG_BT_NIMBLE_MESH_GATT_PROXY 1
#define CONFIG_BT_NIMBLE_MESH_RELAY 1
#define CONFIG_BT_NIMBLE_MESH_FRIEND 1
#define CONFIG_BT_NIMBLE_MESH_LOW_POWER 1
#define CONFIG_BT_NIMBLE_MESH_SETTINGS 1
#define CONFIG_BT_NIMBLE_MESH_SUBNET_COUNT 2
#define CONFIG_BT_NIMBLE_MESH_APP_KEY_COUNT 2
#define CONFIG_BT_NIMBLE_MESH_MODEL_GROUP_COUNT 2
#define CONFIG_BT_NIMBLE_MESH_LABEL_COUNT 3
#define CONFIG_BT_NIMBLE_MESH_CRPL 10
#define CONFIG_BT_NIMBLE_MESH_MSG_CACHE_SIZE 10
#define CONFIG_BT_NIMBLE_MESH_ADV_BUF_COUNT 6
#define CONFIG_BT_NIMBLE_MESH_IVU_DIVIDER 4
#define CONFIG_BT_NIMBLE_MESH_TX_SEG_MSG_COUNT 2
#define CONFIG_BT_NIMBLE_MESH_RX_SEG_MSG_COUNT 2
#define CONFIG_BT_NIMBLE_MESH_RX_SDU_MAX 72
#define CONFIG_BT_NIMBLE_MESH_TX_SEG_MAX 3
#define CONFIG_BT_NIMBLE_MESH_DEVICE_NAME "nimble-mesh"
#define CONFIG_BT_NIMBLE_ENC_ADV_DATA 1
#define CONFIG_BT_NIMBLE_GATT_CACHING 1
#define CONFIG_BT_NIMBLE_WHITELIST_SIZE 12
#define CONFIG_BT_NIMBLE_DYNAMIC_SERVICE 1
#define CONFIG_BT_NIMBLE_ENABLE_CONN_REATTEMPT 1
#define CONFIG_BT_NIMBLE_MAX_CONN_REATTEMPT 3
#define MYNEWT_VAL_BLE_EXT_ADV 1
#define MYNEWT_VAL_BLE_PERIODIC_ADV 1
#define MYNEWT_VAL_BLE_PERIODIC_ADV_SYNC_TRANSFER 1
#define MYNEWT_VAL_BLE_PERIODIC_ADV_WITH_RESPONSES CONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES
#define MYNEWT_VAL_BLE_PERIODIC_ADV_ENH 0
#define MYNEWT_VAL_BLE_AOA_AOD 1
#define MYNEWT_VAL_OPTIMIZE_MULTI_CONN 1
#define MYNEWT_VAL_BLE_GATT_CSFC_SIZE 1
#define CONFIG_EXAMPLE_PEER_ADDR "ADDR_ANY"
#define CONFIG_EXAMPLE_IO_TYPE 3
#define CONFIG_EXAMPLE_BONDING 1
#define CONFIG_EXAMPLE_MITM 0
#define CONFIG_EXAMPLE_USE_SC 1
#define CONFIG_EXAMPLE_RESOLVE_PEER_ADDR 0
#define CONFIG_EXAMPLE_RANDOM_ADDR 0
#define CONFIG_EXAMPLE_EXTENDED_ADV 0
#define CONFIG_EXAMPLE_USE_CI_ADDRESS 0
#define CONFIG_EXAMPLE_SYNC_BY_SID 1
#define CONFIG_EXAMPLE_SYNC_TARGET_SID 0
#define CONFIG_EXAMPLE_ADV_DIRECTION_FINDING_AOA 1
#define CONFIG_EXAMPLE_ANT_GPIO_BIT_COUNT 2
#define CONFIG_EXAMPLE_ENC_ADV_DATA 1
#define CONFIG_EXAMPLE_AOA_TX_CTE 1
#define CONFIG_EXAMPLE_AOA_RX_CTE 1
#define CONFIG_EXAMPLE_PAWR_ADV_NUM_SUBEVENTS 5
#define CONFIG_EXAMPLE_PAWR_ADV_SUBEVENT_INTERVAL 100
#define CONFIG_EXAMPLE_PAWR_ADV_RSP_SLOT_DELAY 20
#define CONFIG_EXAMPLE_PAWR_ADV_RSP_SLOT_SPACING 20
#define CONFIG_EXAMPLE_PAWR_ADV_NUM_RSP_SLOTS 5
#define CONFIG_EXAMPLE_PAWR_SYNC_SUBEVENT 0
#define CONFIG_EXAMPLE_PAWR_SYNC_RSP_SLOT 0
#define CONFIG_EXAMPLE_MAX_CPU_FREQ_MHZ 160
#define CONFIG_EXAMPLE_MIN_CPU_FREQ_MHZ 40
#define CONFIG_EXAMPLE_WIFI_SSID "test_ssid"
#define CONFIG_EXAMPLE_WIFI_PASSWORD "test_pass"
#define CONFIG_EXAMPLE_WIFI_MAXIMUM_RETRY 2
#define CONFIG_EXAMPLE_ESP_MAXIMUM_RETRY 2
#define CONFIG_EXAMPLE_ESP_WIFI_SSID "test_ssid"
#define CONFIG_EXAMPLE_ESP_WIFI_PASS "test_pass"
#define CONFIG_EXAMPLE_ESP_WIFI_PASSWORD "test_pass"
#define CONFIG_EXAMPLE_CONN_ITVL_MIN 24
#define CONFIG_EXAMPLE_CONN_ITVL_MAX 40
#define CONFIG_EXAMPLE_CONN_LATENCY 0
#define CONFIG_EXAMPLE_CONN_TIMEOUT 400
#define CONFIG_EXAMPLE_CONN_CE_LEN_MIN 0
#define CONFIG_EXAMPLE_CONN_CE_LEN_MAX 0
#define CONFIG_EXAMPLE_PING_IP_ADDR "192.168.1.1"
#define CONFIG_EXAMPLE_PING_COUNT 2
#define CONFIG_EXAMPLE_THROUGHPUT_READ 1
#define CONFIG_EXAMPLE_THROUGHPUT_WRITE 1
#define CONFIG_EXAMPLE_THROUGHPUT_NOTIFY 1
#define CONFIG_EXAMPLE_SPP_THROUGHPUT 0
#define CONFIG_EXAMPLE_USE_ADV_PERIODIC_SYNC_TRANSFER 0
#define CONFIG_EXAMPLE_CONNECT_USING_PAWR 1
"#;

pub const NIMBLE_FREERTOS_H: &str = r#"
#pragma once
#include "esp_err.h"
#include <string.h>
#define pdTRUE 1
#define pdFALSE 0
#define pdPASS 1
#define pdFAIL 0
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xFFFFFFFFU
#define pdMS_TO_TICKS(x) ((uint32_t)(x))
#define configTICK_RATE_HZ 1000
#define tskNO_AFFINITY (-1)
#define BIT0 (1U << 0)
#define BIT1 (1U << 1)
#define BIT(n) (1U << (n))
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef int BaseType_t;
typedef unsigned int UBaseType_t;
typedef void *TaskHandle_t;
typedef void *QueueHandle_t;
typedef void *SemaphoreHandle_t;
typedef void *TimerHandle_t;
typedef void *EventGroupHandle_t;
typedef void (*TaskFunction_t)(void *);
#define portMUX_TYPE int
#define portMUX_INITIALIZER_UNLOCKED 0
#define portENTER_CRITICAL(x) ((void)(x))
#define portEXIT_CRITICAL(x) ((void)(x))
#define IRAM_ATTR
"#;

pub const NIMBLE_ESP_TIMER_H: &str = r#"
#pragma once
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); void *arg; const char *name; int dispatch_method; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t p);
esp_err_t esp_timer_start_once(esp_timer_handle_t h, uint64_t p);
esp_err_t esp_timer_stop(esp_timer_handle_t h);
esp_err_t esp_timer_delete(esp_timer_handle_t h);
int64_t esp_timer_get_time(void);
"#;

pub const NIMBLE_NVS_H: &str = r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#;

pub const NIMBLE_SEMPHR_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
SemaphoreHandle_t xSemaphoreCreateBinary(void);
SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t max, UBaseType_t init);
SemaphoreHandle_t xSemaphoreCreateMutex(void);
SemaphoreHandle_t xSemaphoreCreateRecursiveMutex(void);
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t);
BaseType_t xSemaphoreGive(SemaphoreHandle_t s);
void vSemaphoreDelete(SemaphoreHandle_t s);
"#;

pub const NIMBLE_TIMERS_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TimerCallbackFunction_t)(TimerHandle_t);
TimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb);
BaseType_t xTimerStart(TimerHandle_t t, TickType_t b);
BaseType_t xTimerStop(TimerHandle_t t, TickType_t b);
BaseType_t xTimerReset(TimerHandle_t t, TickType_t b);
void *pvTimerGetTimerID(TimerHandle_t t);
"#;

pub const NIMBLE_EVENT_GROUPS_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t b, BaseType_t c, BaseType_t a, TickType_t t);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t b);
"#;

pub const NIMBLE_SHARED_MOCK_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_log.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/semphr.h"
#include "freertos/timers.h"
#include "freertos/queue.h"
#include "freertos/event_groups.h"
#include "esp_timer.h"

struct ble_hs_cfg_layout {
    void *gatts_register_cb;
    void *gatts_register_arg;
    uint8_t sm_io_cap;
    unsigned sm_oob_data_flag:1;
    unsigned sm_bonding:1;
    unsigned sm_mitm:1;
    unsigned sm_sc:1;
    unsigned sm_sc_only:1;
    uint8_t sm_sec_lvl;
    unsigned sm_keypress:1;
    uint8_t eatt;
    uint8_t sm_our_key_dist;
    uint8_t sm_their_key_dist;
    uint8_t gatt_use_cache;
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    uint8_t tail_pad[256];
};
struct ble_hs_cfg_layout ble_hs_cfg;

typedef void (*nimble_host_task_fn_t)(void *);

esp_err_t nvs_flash_init(void) { printf("nvs:init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t nimble_port_init(void) { printf("nimble:init\n"); return ESP_OK; }
esp_err_t nimble_port_deinit(void) { return ESP_OK; }
void nimble_port_freertos_init(nimble_host_task_fn_t fn) {
    printf("nimble:freertos_init\n");
    if (fn) fn(NULL);
}
void nimble_port_freertos_deinit(void) { printf("nimble:freertos_deinit\n"); }
void nimble_port_run(void) {
    printf("nimble:run\n");
    if (ble_hs_cfg.sync_cb) {
        ble_hs_cfg.sync_cb();
    }
}
void nimble_port_stop(void) {}
void ble_store_config_init(void) { printf("store:init\n"); }
int ble_store_util_status_rr(void *e, void *a) { (void)e;(void)a; return 0; }
int ble_store_util_delete_peer(const void *a) { (void)a; return 0; }

/* GAP / GATT / HS / L2CAP / Services / Utils stubs */
static const char *s_gap_name = "nimble";
void ble_svc_gap_init(void) {}
void ble_svc_gatt_init(void) {}
void ble_svc_ans_init(void) {}
void ble_svc_cts_init(void) {}
void ble_svc_htp_init(void) {}
void ble_svc_hid_init(void) {}
void ble_svc_ras_init(void) {}
void ble_svc_bas_init(void) {}
void ble_svc_dis_init(void) {}
int ble_svc_gap_device_name_set(const char *name) {
    s_gap_name = name ? name : "";
    printf("gap:name=%s\n", s_gap_name);
    return 0;
}
const char *ble_svc_gap_device_name(void) { return s_gap_name; }
int ble_svc_htp_is_subscribed(uint16_t h, int t) { (void)h;(void)t; return 0; }
int ble_svc_htp_notify(uint16_t h, int t, const void *v) { (void)h;(void)t;(void)v; return 0; }
void ble_svc_htp_on_disconnect(uint16_t h) { (void)h; }
void ble_svc_htp_subscribe(uint16_t h, uint16_t ah, uint8_t n, uint8_t i) { (void)h;(void)ah;(void)n;(void)i; }

int ble_hs_util_ensure_addr(int prefer_random) { (void)prefer_random; return 0; }
int ble_hs_id_infer_auto(int privacy, uint8_t *out_addr_type) { (void)privacy; if (out_addr_type) *out_addr_type = 0; return 0; }
int ble_hs_id_copy_addr(uint8_t id_addr_type, uint8_t *out_id_addr, int *out_is_nrpa) {
    (void)id_addr_type;
    if (out_id_addr) { out_id_addr[0]=1; out_id_addr[1]=2; out_id_addr[2]=3; out_id_addr[3]=4; out_id_addr[4]=5; out_id_addr[5]=6; }
    if (out_is_nrpa) *out_is_nrpa = 0;
    return 0;
}
int ble_hs_id_gen_rnd(int nrpa, void *out_addr) { (void)nrpa; if (out_addr) memset(out_addr, 0xA5, 7); return 0; }
int ble_hs_id_set_rnd(const uint8_t *rnd) { (void)rnd; return 0; }
int ble_hs_adv_parse_fields(void *f, const uint8_t *d, uint8_t l) { (void)f;(void)d;(void)l; return 0; }
int ble_hs_adv_set_fields_mbuf(const void *f, void *om) { (void)f;(void)om; return 0; }

int ble_gap_adv_set_fields(const void *f) { (void)f; printf("gap:adv_fields\n"); return 0; }
int ble_gap_adv_rsp_set_fields(const void *f) { (void)f; return 0; }
int ble_gap_adv_start(uint8_t a, const void *d, int32_t dur, const void *p, void *cb, void *arg) {
    (void)a;(void)d;(void)dur;(void)p;(void)cb;(void)arg; printf("gap:adv_start\n"); return 0;
}
int ble_gap_adv_stop(void) { return 0; }
int ble_gap_adv_active(void) { return 0; }
int ble_gap_disc_active(void) { return 0; }
int ble_gap_common_factor_set(uint8_t en, uint32_t cf) { (void)en;(void)cf; return 0; }
int ble_gap_ext_adv_active(uint8_t inst) { (void)inst; return 0; }
int ble_gap_ext_adv_configure(uint8_t inst, const void *p, int8_t *tx, void *cb, void *arg) {
    (void)p;(void)tx;(void)cb;(void)arg; printf("gap:ext_adv_cfg=%u\n", (unsigned)inst); return 0;
}
int ble_gap_ext_adv_set_addr(uint8_t inst, const void *addr) { (void)inst;(void)addr; return 0; }
int ble_gap_ext_adv_set_data(uint8_t inst, void *data) { (void)inst;(void)data; return 0; }
int ble_gap_ext_adv_rsp_set_data(uint8_t inst, void *data) { (void)inst;(void)data; return 0; }
int ble_gap_ext_adv_start(uint8_t inst, int dur, int max_ev) { (void)dur;(void)max_ev; printf("gap:ext_adv_start=%u\n", (unsigned)inst); return 0; }
int ble_gap_ext_adv_stop(uint8_t inst) { (void)inst; return 0; }
int ble_gap_ext_adv_remove(uint8_t inst) { (void)inst; return 0; }
int ble_gap_periodic_adv_configure(uint8_t inst, const void *p) { (void)p; printf("gap:per_adv_cfg=%u\n", (unsigned)inst); return 0; }
int ble_gap_periodic_adv_set_data(uint8_t inst, void *d, void *p) { (void)inst;(void)d;(void)p; return 0; }
int ble_gap_periodic_adv_start(uint8_t inst, const void *p) { (void)p; printf("gap:per_adv_start=%u\n", (unsigned)inst); return 0; }
int ble_gap_periodic_adv_stop(uint8_t inst) { (void)inst; return 0; }
int ble_gap_periodic_adv_set_cte_tx_params(uint8_t inst, const void *p) { (void)inst;(void)p; return 0; }
int ble_gap_periodic_adv_set_cte_tx_enable(uint8_t inst, uint8_t en) { (void)inst;(void)en; printf("gap:cte_tx_en=%u\n", (unsigned)en); return 0; }
int ble_gap_set_connless_cte_transmit_params(uint8_t inst, const void *p) { (void)inst;(void)p; printf("gap:cte_params=%u\n", (unsigned)inst); return 0; }
int ble_gap_set_connless_cte_transmit_enable(uint8_t inst, uint8_t en) { (void)inst;(void)en; printf("gap:cte_tx_en=%u\n", (unsigned)en); return 0; }
int ble_gap_set_connless_iq_sampling_enable(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
void ble_direction_finding_antenna_init(const uint8_t *gpios, uint8_t cnt) { (void)gpios; printf("df:ant_init=%u\n", (unsigned)cnt); }
const char direction_finding_logo[] = "DF_LOGO";
const uint8_t antenna_use_gpio[4] = {1, 2, 3, 4};
int ble_gap_read_antenna_information(uint8_t *a, uint8_t *b, uint8_t *c, uint8_t *d) { if(a)*a=1; if(b)*b=2; if(c)*c=4; if(d)*d=20; return 0; }
int ble_svc_gap_device_key_material_set(const uint8_t *k, const uint8_t *iv) { (void)k;(void)iv; return 0; }
int ble_store_read_ead(const void *k, void *v) { (void)k;(void)v; return 0; }
int ble_gap_periodic_adv_sync_create(const void *a, uint8_t sid, const void *p, void *cb, void *arg) { (void)a;(void)sid;(void)p;(void)cb;(void)arg; printf("gap:per_sync_create\n"); return 0; }
int ble_gap_periodic_adv_sync_terminate(uint16_t h) { (void)h; return 0; }
int ble_gap_periodic_adv_sync_set_cte_rx_params(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_periodic_adv_sync_subevent(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_periodic_adv_sync_subev(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_set_periodic_adv_subevent_data(uint8_t inst, const void *p) { (void)inst;(void)p; return 0; }
int ble_gap_set_periodic_adv_subev_data(uint8_t inst, const void *p) { (void)inst;(void)p; return 0; }
int ble_gap_set_periodic_adv_response_data(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_periodic_adv_set_response_data(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_set_periodic_adv_rsp_data(uint16_t h, const void *p) { (void)h;(void)p; return 0; }
int ble_gap_connect_with_synced(uint8_t a, const void *p, int32_t d, const void *cp, void *cb, void *arg) { (void)a;(void)p;(void)d;(void)cp;(void)cb;(void)arg; return 0; }
uint16_t ble_svc_gap_device_appearance(void) { return 0; }
int ble_gatts_notify_custom(uint16_t h, uint16_t ah, void *om) { (void)h;(void)ah;(void)om; return 0; }
int ble_hs_hci_util_set_data_len(uint16_t h, uint16_t tx_oct, uint16_t tx_t) { (void)h;(void)tx_oct;(void)tx_t; return 0; }
static uint8_t s_mbuf_dummy[256];
void *os_msys_get(uint16_t dsize, uint16_t lead) { (void)dsize;(void)lead; return s_mbuf_dummy; }
int os_msys_num_free(void) { return 16; }
static int npl_noop(void) { return 0; }
static void *s_npl_table[64] = {
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
    npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,npl_noop,
};
void *npl_funcs = s_npl_table;
void *bt_mesh_model_elem(void *m) { (void)m; return NULL; }
int bt_mesh_fault_update(void *e) { (void)e; return 0; }
int bt_mesh_register_gatt(void) { return 0; }
const char *bt_hex(const void *b, size_t l) { (void)b;(void)l; return "00"; }
uint16_t net_buf_simple_pull_le16(void *b) { (void)b; return 0; }
void net_buf_simple_add_le16(void *b, uint16_t v) { (void)b;(void)v; }
void *net_buf_simple_add(void *b, size_t l) { (void)b;(void)l; return s_mbuf_dummy; }
uint8_t bt_mesh_cfg_srv_op[64];
uint8_t bt_mesh_cfg_srv_cb[64];
uint8_t bt_mesh_health_srv_op[64];
uint8_t bt_mesh_health_srv_cb[64];
SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t m, UBaseType_t i) { (void)m;(void)i; return (void *)1; }
void vSemaphoreDelete(SemaphoreHandle_t s) { (void)s; }
int ble_gap_ext_connect_v2(uint8_t a, const void *p, int32_t d, uint8_t pm, const void *c1, const void *c2, const void *cc, void *cb, void *arg) { (void)a;(void)p;(void)d;(void)pm;(void)c1;(void)c2;(void)cc;(void)cb;(void)arg; return 0; }
int ble_gap_read_tx_pwr_level(uint16_t h, uint8_t phy, int8_t *lvl) { (void)h;(void)phy; if(lvl)*lvl=0; return 0; }
int ble_gap_read_remote_tx_pwr_level(uint16_t h, uint8_t phy) { (void)h;(void)phy; return 0; }
int ble_gap_set_path_loss_reporting_param(uint16_t h, uint8_t ht, uint8_t hh, uint8_t lt, uint8_t lh, uint16_t mt) { (void)h;(void)ht;(void)hh;(void)lt;(void)lh;(void)mt; return 0; }
int ble_gap_set_path_loss_reporting_enable(uint16_t h, uint8_t en) { (void)h;(void)en; return 0; }
int ble_gap_set_tx_pwr_reporting_enable(uint16_t h, uint8_t le, uint8_t re) { (void)h;(void)le;(void)re; return 0; }
int ble_gattc_indicate_custom(uint16_t h, uint16_t ah, void *om) { (void)h;(void)ah;(void)om; return 0; }
int ble_gattc_indicate(uint16_t h, uint16_t ah) { (void)h;(void)ah; return 0; }
int ble_gattc_notify(uint16_t h, uint16_t ah) { (void)h;(void)ah; return 0; }
int ble_gatts_chr_updated(uint16_t h) { (void)h; return 0; }
int ble_gatts_find_chr(const void *s, const void *c, uint16_t *d, uint16_t *v) { (void)s;(void)c; if(d)*d=1; if(v)*v=2; return 0; }
int ble_hs_mbuf_from_flat(const void *buf, uint16_t len) { (void)buf;(void)len; return 0; }
int ble_hs_hci_read_rssi(uint16_t h, int8_t *r) { (void)h; if(r)*r=-45; return 0; }
int ble_hs_hci_util_read_adv_tx_pwr(int8_t *p) { if(p)*p=0; return 0; }
int ble_att_set_preferred_mtu(uint16_t m) { (void)m; return 0; }
uint16_t ble_att_mtu(uint16_t h) { (void)h; return 256; }
int ble_svc_prox_init(void) { return 0; }
void ble_svc_prox_register_cb(void *cb) { (void)cb; }
int ble_svc_lls_init(void) { return 0; }
int ble_svc_ias_init(void) { return 0; }
int ble_svc_tps_init(void) { return 0; }
void ble_svc_tps_set_tx_power_level(int8_t lvl) { (void)lvl; }
int bt_mesh_init(uint8_t at, const void *prov, const void *comp) { (void)at;(void)prov;(void)comp; printf("mesh:init\n"); return 0; }
int bt_mesh_prov_enable(int bearers) { printf("mesh:prov_en=%d\n", bearers); return 0; }
int bt_mesh_model_send(void *m, void *ctx, void *msg, const void *cb, void *d) { (void)m;(void)ctx;(void)msg;(void)cb;(void)d; return 0; }
int bt_mesh_model_publish(void *m) { (void)m; return 0; }
void bt_mesh_model_msg_init(void *msg, uint32_t op) { (void)msg;(void)op; }
void bt_mesh_cfg_srv_init(void) {}
void bt_mesh_health_srv_init(void) {}
int bt_mesh_cfg_cli_init(void) { return 0; }
uint8_t bt_mesh_is_provisioned(void) { return 0; }
void ble_mesh_node_init(void) {}
int net_buf_simple_pull_u8(void *b) { (void)b; return 0; }
void net_buf_simple_add_u8(void *b, uint8_t v) { (void)b;(void)v; }
int os_cputime_ticks_to_usecs(uint32_t t) { return (int)t; }
uint32_t os_time_get(void) { return 100; }
int os_time_ms_to_ticks(uint32_t ms, uint32_t *t) { if(t)*t=ms; return 0; }
void ble_npl_callout_init(void *c, void *evq, void *cb, void *arg) { (void)c;(void)evq;(void)cb;(void)arg; }
int ble_npl_callout_reset(void *c, uint32_t t) { (void)c;(void)t; return 0; }
void ble_npl_callout_stop(void *c) { (void)c; }
void *nimble_port_get_dflt_eventq(void) { return (void *)1; }
int ble_gap_disc(uint8_t a, int32_t dur, const void *p, void *cb, void *arg) { (void)a;(void)dur;(void)p;(void)cb;(void)arg; printf("gap:disc\n"); return 0; }
int ble_gap_ext_disc(uint8_t a, uint16_t dur, uint16_t per, uint8_t filt, uint8_t fp, uint8_t lim, const void *u, const void *c, void *cb, void *arg) {
    (void)a;(void)dur;(void)per;(void)filt;(void)fp;(void)lim;(void)u;(void)c;(void)cb;(void)arg; printf("gap:ext_disc\n"); return 0;
}
int ble_gap_disc_cancel(void) { return 0; }
int ble_gap_connect(uint8_t a, const void *p, int32_t dur, const void *cp, void *cb, void *arg) { (void)a;(void)p;(void)dur;(void)cp;(void)cb;(void)arg; return 0; }
int ble_gap_ext_connect(uint8_t a, const void *p, int32_t dur, uint8_t pm, const void *c1, const void *c2, const void *cc, void *cb, void *arg) {
    (void)a;(void)p;(void)dur;(void)pm;(void)c1;(void)c2;(void)cc;(void)cb;(void)arg; return 0;
}
int ble_gap_multi_connect(void *p, void *cb, void *arg) { (void)p;(void)cb;(void)arg; return 0; }
int ble_gap_conn_find(uint16_t h, void *d) { (void)h; if (d) memset(d, 0, 64); return 0; }
int ble_gap_terminate(uint16_t h, uint8_t r) { (void)h;(void)r; return 0; }
int ble_gap_security_initiate(uint16_t h) { (void)h; return 0; }
int ble_gap_set_host_feat(uint8_t bit, uint8_t val) { (void)bit;(void)val; return 0; }
int ble_gap_set_prefered_default_le_phy(uint8_t tx, uint8_t rx) { (void)tx;(void)rx; return 0; }
int ble_gap_set_prefered_le_phy(uint16_t h, uint8_t tx, uint8_t rx, uint16_t opt) { (void)h;(void)tx;(void)rx;(void)opt; return 0; }
int ble_gap_read_le_phy(uint16_t h, uint8_t *tx, uint8_t *rx) { (void)h; if(tx)*tx=1; if(rx)*rx=1; return 0; }
int ble_gap_conn_rssi(uint16_t h, int8_t *r) { (void)h; if(r)*r=-50; return 0; }
int ble_gap_update_params(uint16_t h, const void *p) { (void)h;(void)p; return 0; }

int ble_gattc_disc_all_chrs(uint16_t h, uint16_t s, uint16_t e, void *cb, void *arg) { (void)h;(void)s;(void)e;(void)cb;(void)arg; return 0; }
int ble_gattc_disc_all_dscs(uint16_t h, uint16_t s, uint16_t e, void *cb, void *arg) { (void)h;(void)s;(void)e;(void)cb;(void)arg; return 0; }
int ble_gattc_disc_svc_by_uuid(uint16_t h, const void *u, void *cb, void *arg) { (void)h;(void)u;(void)cb;(void)arg; return 0; }
int ble_gattc_exchange_mtu(uint16_t h, void *cb, void *arg) { (void)h;(void)cb;(void)arg; return 0; }
int ble_gattc_read(uint16_t h, uint16_t ah, void *cb, void *arg) { (void)h;(void)ah;(void)cb;(void)arg; return 0; }
int ble_gattc_write_flat(uint16_t h, uint16_t ah, const void *d, uint16_t l, void *cb, void *arg) { (void)h;(void)ah;(void)d;(void)l;(void)cb;(void)arg; return 0; }
int ble_gattc_write_no_rsp_flat(uint16_t h, uint16_t ah, const void *d, uint16_t l) { (void)h;(void)ah;(void)d;(void)l; return 0; }
int ble_gattc_notify_custom(uint16_t h, uint16_t ah, void *om) { (void)h;(void)ah;(void)om; return 0; }
int ble_gatts_count_cfg(const void *svcs) { (void)svcs; return 0; }
int ble_gatts_add_svcs(const void *svcs) { (void)svcs; return 0; }
int ble_gatts_start(void) { return 0; }
int ble_gatts_reset(void) { return 0; }
int ble_gatts_indicate_control_point_response(uint16_t h, uint8_t op, uint8_t st) { (void)h;(void)op;(void)st; return 0; }
int ble_gatts_indicate_ranging_data_ready(uint16_t h, uint16_t c) { (void)h;(void)c; return 0; }
int ble_gatts_store_ranging_data(uint16_t c, const void *d, uint16_t l) { (void)c;(void)d;(void)l; return 0; }

int ble_l2cap_create_server(uint16_t psm, uint16_t mtu, void *cb, void *arg) { (void)psm;(void)mtu;(void)cb;(void)arg; printf("l2cap:srv=%u\n", psm); return 0; }
int ble_l2cap_connect(uint16_t h, uint16_t psm, uint16_t mtu, void *sdu, void *cb, void *arg) { (void)h;(void)psm;(void)mtu;(void)sdu;(void)cb;(void)arg; return 0; }
int ble_l2cap_get_chan_info(void *c, void *i) { (void)c; if(i) memset(i,0,32); return 0; }
int ble_l2cap_recv_ready(void *c, void *sdu) { (void)c;(void)sdu; return 0; }
int ble_l2cap_send(void *c, void *sdu) { (void)c;(void)sdu; return 0; }

int ble_sm_inject_io(uint16_t h, void *io) { (void)h;(void)io; return 0; }
int ble_cs_initiator_procedure_start(const void *p) { (void)p; return 0; }
int ble_cs_reflector_setup(const void *p) { (void)p; printf("cs:reflector_setup\n"); return 0; }
int ble_uuid_cmp(const void *a, const void *b) { (void)a;(void)b; return 0; }
uint16_t ble_uuid_u16(const void *u) { (void)u; return 0; }
int ble_ead_encrypt(const void *k, const void *iv, const void *in, size_t l, void *out) { (void)k;(void)iv;(void)in;(void)l;(void)out; return 0; }
int ble_ead_decrypt(const void *k, const void *iv, const void *in, size_t l, void *out) { (void)k;(void)iv;(void)in;(void)l;(void)out; return 0; }

/* mbuf / mempool stubs */
int os_mempool_init(void *mp, uint16_t b, uint32_t sz, void *buf, const char *n) { (void)mp;(void)b;(void)sz;(void)buf;(void)n; return 0; }
int os_mbuf_pool_init(void *omp, void *mp, uint16_t sz, uint16_t b) { (void)omp;(void)mp;(void)sz;(void)b; return 0; }
void *os_mbuf_get_pkthdr(void *omp, uint8_t uhl) { (void)omp;(void)uhl; return s_mbuf_dummy; }
void *os_msys_get_pkthdr(uint16_t dsize, uint16_t uhl) { (void)dsize;(void)uhl; return s_mbuf_dummy; }
int os_mbuf_append(void *om, const void *d, uint16_t l) { (void)om;(void)d;(void)l; return 0; }
int os_mbuf_copydata(const void *om, int off, int len, void *dst) { (void)om;(void)off; if(dst) memset(dst,0,(size_t)len); return 0; }
int os_mbuf_free(void *om) { (void)om; return 0; }
int os_mbuf_free_chain(void *om) { (void)om; return 0; }

/* Weak example common utils stubs */
__attribute__((weak)) int console_printf(const char *fmt, ...) {
    va_list ap; va_start(ap, fmt); int r = vprintf(fmt, ap); va_end(ap); return r;
}
__attribute__((weak)) int esp_rom_printf(const char *fmt, ...) {
    va_list ap; va_start(ap, fmt); int r = vprintf(fmt, ap); va_end(ap); return r;
}
__attribute__((weak)) char *addr_str(const void *addr) { (void)addr; return "01:02:03:04:05:06"; }
__attribute__((weak)) void print_addr(const void *addr) { (void)addr; printf("01:02:03:04:05:06"); }
__attribute__((weak)) void print_bytes(const uint8_t *b, int l) { (void)b; printf("bytes:%d", l); }
__attribute__((weak)) void ext_print_adv_report(const void *p) { (void)p; }
__attribute__((weak)) void peer_set_addr(const uint8_t *a, int c) { (void)a;(void)c; }
__attribute__((weak)) void print_adv_fields(const void *f) { (void)f; }
__attribute__((weak)) void print_conn_desc(const void *d) { (void)d; }
__attribute__((weak)) void print_mbuf(const void *m) { (void)m; }
__attribute__((weak)) void print_mbuf_data(const void *m) { (void)m; }
__attribute__((weak)) int scli_init(void) { return 0; }
__attribute__((weak)) int scli_receive_key(int *k) { if(k)*k=0; return 0; }
__attribute__((weak)) int peer_init(int m, int s, int c, int d) { (void)m;(void)s;(void)c;(void)d; return 0; }
__attribute__((weak)) int peer_add(uint16_t h) { (void)h; return 0; }
__attribute__((weak)) int peer_delete(uint16_t h) { (void)h; return 0; }
__attribute__((weak)) void *peer_find(uint16_t h) { (void)h; return NULL; }
__attribute__((weak)) int peer_disc_all(uint16_t h, void *cb, void *arg) { (void)h;(void)cb;(void)arg; return 0; }
__attribute__((weak)) int peer_disc_svc_by_uuid(uint16_t h, const void *u, void *cb, void *arg) { (void)h;(void)u;(void)cb;(void)arg; return 0; }
__attribute__((weak)) void *peer_svc_find_uuid(const void *p, const void *u) { (void)p;(void)u; return NULL; }
__attribute__((weak)) void *peer_chr_find_uuid(const void *p, const void *su, const void *cu) { (void)p;(void)su;(void)cu; return NULL; }
__attribute__((weak)) void *peer_dsc_find_uuid(const void *p, const void *su, const void *cu, const void *du) { (void)p;(void)su;(void)cu;(void)du; return NULL; }

/* Weak example-specific callbacks/init stubs */
__attribute__((weak)) int gatt_svr_init(void) { printf("gatt:init\n"); return 0; }
__attribute__((weak)) void gatt_svr_register_cb(void *c, void *a) { (void)c;(void)a; }
__attribute__((weak)) int custom_gatt_svr_init(void) { printf("gatt:custom_init\n"); return 0; }
__attribute__((weak)) void custom_gatt_svr_register_cb(void *c, void *a) { (void)c;(void)a; }
__attribute__((weak)) void dynamic_service(int op, const void *svcs, const void *uuid) { (void)svcs;(void)uuid; printf("dyn_svc:op=%d\n", op); }
__attribute__((weak)) uint8_t gatt_svr_svcs[128];
__attribute__((weak)) void ble_receive_apple_notification_source(uint8_t *d, uint16_t l) { (void)d;(void)l; }
__attribute__((weak)) void ble_receive_apple_data_source(uint8_t *d, uint16_t l) { (void)d;(void)l; }

/* FreeRTOS / timer / random stubs */
uint32_t esp_random(void) { return 42; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) { (void)a; if(o)*o=(void*)1; return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t p) { (void)h;(void)p; return ESP_OK; }
esp_err_t esp_timer_start_once(esp_timer_handle_t h, uint64_t p) { (void)h;(void)p; return ESP_OK; }
esp_err_t esp_timer_stop(esp_timer_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_timer_delete(esp_timer_handle_t h) { (void)h; return ESP_OK; }
int64_t esp_timer_get_time(void) { return 1000; }
__attribute__((weak)) BaseType_t xTaskCreate(TaskFunction_t f, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)f;(void)s;(void)a;(void)p; if(o)*o=(void*)1; printf("task:%s\n", n?n:""); return pdPASS;
}
__attribute__((weak)) BaseType_t xTaskCreatePinnedToCore(TaskFunction_t f, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)c; return xTaskCreate(f, n, s, a, p, o);
}
__attribute__((weak)) void vTaskDelay(TickType_t t) {
    (void)t;
#ifdef NIMBLE_MAX_DELAYS
    static int s_delay_cnt = 0;
    if (++s_delay_cnt > NIMBLE_MAX_DELAYS) exit(0);
#endif
}
__attribute__((weak)) void vTaskDelete(TaskHandle_t h) { (void)h; }
SemaphoreHandle_t xSemaphoreCreateBinary(void) { return (void *)1; }
SemaphoreHandle_t xSemaphoreCreateMutex(void) { return (void *)1; }
SemaphoreHandle_t xSemaphoreCreateRecursiveMutex(void) { return (void *)1; }
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t t) { (void)s;(void)t; return pdTRUE; }
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) { (void)s; return pdTRUE; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t s) { (void)l;(void)s; return (void *)1; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *i, BaseType_t *w) { (void)q;(void)i;(void)w; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) { (void)q;(void)b;(void)t; return pdFAIL; }
void vQueueDelete(QueueHandle_t q) { (void)q; }
TimerHandle_t xTimerCreate(const char *n, TickType_t p, UBaseType_t r, void *id, TimerCallbackFunction_t cb) { (void)n;(void)p;(void)r;(void)id;(void)cb; return (void*)1; }
BaseType_t xTimerStart(TimerHandle_t t, TickType_t b) { (void)t;(void)b; return pdPASS; }
BaseType_t xTimerStop(TimerHandle_t t, TickType_t b) { (void)t;(void)b; return pdPASS; }
BaseType_t xTimerReset(TimerHandle_t t, TickType_t b) { (void)t;(void)b; return pdPASS; }
void *pvTimerGetTimerID(TimerHandle_t t) { (void)t; return NULL; }
EventGroupHandle_t xEventGroupCreate(void) { return (void *)1; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t b, BaseType_t c, BaseType_t a, TickType_t t) { (void)g;(void)b;(void)c;(void)a;(void)t; return b; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t b) { (void)g;(void)b; return b; }
"#;

pub fn run_nimble_parity_case(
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
    assert!(official_c.is_file(), "official NimBLE example missing: {}", official_c.display());
    let local_inc = official_c.parent().unwrap().to_string_lossy().to_string();

    let mut headers: Vec<(&str, &str)> = vec![
        ("sdkconfig.h", NIMBLE_SDKCONFIG_H),
        ("esp_err.h", BASE_ESP_ERR_H),
        ("esp_log.h", BASE_ESP_LOG_H),
        ("esp_check.h", BASE_ESP_CHECK_H),
        ("nvs_flash.h", NIMBLE_NVS_H),
        ("console/console.h", "#pragma once\n"),
        ("ble_svc_gap_stub.h", "#pragma once\n"),
        ("esp_timer.h", NIMBLE_ESP_TIMER_H),
        ("freertos/FreeRTOS.h", NIMBLE_FREERTOS_H),
        ("freertos/FreeRTOSConfig.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\n"),
        ("freertos/task.h", BASE_TASK_H),
        ("freertos/semphr.h", NIMBLE_SEMPHR_H),
        ("freertos/queue.h", BASE_QUEUE_H),
        ("freertos/timers.h", NIMBLE_TIMERS_H),
        ("freertos/event_groups.h", NIMBLE_EVENT_GROUPS_H),
        ("esp_heap_caps.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_system.h", "#pragma once\n#include \"esp_err.h\"\n"),
        ("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"),
    ];
    headers.extend_from_slice(extra_headers);

    let mut defs: Vec<String> = vec![
        "-w".into(),
        "-include".into(),
        "sdkconfig.h".into(),
        "-include".into(),
        "esp_nimble_cfg.h".into(),
        format!("-I{local_inc}"),
    ];
    for d in nimble_official_include_dirs() {
        defs.push(format!("-I{d}"));
    }
    for d in extra_defs {
        defs.push((*d).to_string());
    }
    let def_refs: Vec<&str> = defs.iter().map(|s| s.as_str()).collect();

    let full_mock_c = format!(
        "{NIMBLE_SHARED_MOCK_C}\n{extra_mock_c}\nint32_t {auto_fn_name}(void) {{\n{auto_body_c}\nreturn 0;\n}}\n"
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
