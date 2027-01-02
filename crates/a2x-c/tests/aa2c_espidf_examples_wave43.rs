//! PLAN-1616: Official ESP-IDF v5.5.2 Examples Wave 43 (Tier 46 — Bluetooth NimBLE Finale, 19 Examples)
//! Closes ALL 41/41 official NimBLE examples to 100%!
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use espidf_wave_common::bt_nimble::run_nimble_parity_case;
use espidf_wave_common::BASE_ESP_CONSOLE_H;

const PLAN: &str = "plan-1616";

// #344: bluetooth/nimble/ble_pawr_adv/ble_pawr_sync/main/main.c
#[test]
fn t46_344_bt_nimble_pawr_sync() {
    run_nimble_parity_case(
        PLAN, "t46_344_bt_nimble_pawr_sync", "bluetooth/nimble/ble_pawr_adv/ble_pawr_sync/main/main.c",
        "bt_nimble_pawr_s", "nimble_pawr_s_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_BLE_PAwR: BLE Host Task Started\nnimble:run\ngap:ext_disc\nnimble:freertos_deinit\n");"#,
        "", &[], &["-DCONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES=1"],
    );
}

// #345: bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_adv_conn/main/main.c
#[test]
fn t46_345_bt_nimble_pawr_adv_conn() {
    run_nimble_parity_case(
        PLAN, "t46_345_bt_nimble_pawr_adv_conn", "bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_adv_conn/main/main.c",
        "bt_nimble_pawr_ac", "nimble_pawr_ac_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_BLE_PAwR_CONN: BLE Host Task Started\nnimble:run\nI NimBLE_BLE_PAwR_CONN: Device Address 06:05:04:03:02:01\ngap:ext_adv_cfg=0\ngap:per_adv_cfg=0\ngap:per_adv_start=0\ngap:ext_adv_start=0\nI NimBLE_BLE_PAwR_CONN: instance 0 started (periodic)\n\nnimble:freertos_deinit\n");"#,
        "", &[], &["-DCONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES=1"],
    );
}

// #346: bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_sync_conn/main/main.c
#[test]
fn t46_346_bt_nimble_pawr_sync_conn() {
    run_nimble_parity_case(
        PLAN, "t46_346_bt_nimble_pawr_sync_conn", "bluetooth/nimble/ble_pawr_adv_conn/ble_pawr_sync_conn/main/main.c",
        "bt_nimble_pawr_sc", "nimble_pawr_sc_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_BLE_PAwR_CONN: BLE Host Task Started\nnimble:run\ngap:ext_disc\nnimble:freertos_deinit\n");"#,
        "", &[], &["-DCONFIG_BT_NIMBLE_PERIODIC_ADV_WITH_RESPONSES=1"],
    );
}

// #347: bluetooth/nimble/ble_periodic_adv/main/main.c
#[test]
fn t46_347_bt_nimble_periodic_adv() {
    run_nimble_parity_case(
        PLAN, "t46_347_bt_nimble_periodic_adv", "bluetooth/nimble/ble_periodic_adv/main/main.c",
        "bt_nimble_padv", "nimble_padv_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble_periodic_adv\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PERIODIC_ADV: BLE Host Task Started\nnimble:run\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #348: bluetooth/nimble/ble_periodic_sync/main/main.c
#[test]
fn t46_348_bt_nimble_periodic_sync() {
    run_nimble_parity_case(
        PLAN, "t46_348_bt_nimble_periodic_sync", "bluetooth/nimble/ble_periodic_sync/main/main.c",
        "bt_nimble_psync", "nimble_psync_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble_periodic_sync\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PERIODIC_SYNC: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #349: bluetooth/nimble/ble_phy/phy_cent/main/main.c
#[test]
fn t46_349_bt_nimble_phy_cent() {
    run_nimble_parity_case(
        PLAN, "t46_349_bt_nimble_phy_cent", "bluetooth/nimble/ble_phy/phy_cent/main/main.c",
        "bt_nimble_phy_c", "nimble_phy_c_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=blecent-phy\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PHY_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #350: bluetooth/nimble/ble_phy/phy_prph/main/main.c
#[test]
fn t46_350_bt_nimble_phy_prph() {
    run_nimble_parity_case(
        PLAN, "t46_350_bt_nimble_phy_prph", "bluetooth/nimble/ble_phy/phy_prph/main/main.c",
        "bt_nimble_phy_p", "nimble_phy_p_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=bleprph-phy\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PHY_PRPH: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:ext_adv_cfg=1\ngap:ext_adv_start=1\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #351: bluetooth/nimble/ble_proximity_sensor/proximity_sensor_cent/main/main.c
#[test]
fn t46_351_bt_nimble_prox_cent() {
    run_nimble_parity_case(
        PLAN, "t46_351_bt_nimble_prox_cent", "bluetooth/nimble/ble_proximity_sensor/proximity_sensor_cent/main/main.c",
        "bt_nimble_prox_c", "nimble_prox_c_run",
        r#"printf("nvs:init\nnimble:init\ntask:ble_prox_cent_path_loss_task\ntask:ble_prox_cent_link_loss_task\ngap:name=nimble-prox-cent\nstore:init\nnimble:freertos_init\nI NimBLE_PROX_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #352: bluetooth/nimble/ble_proximity_sensor/proximity_sensor_prph/main/main.c
#[test]
fn t46_352_bt_nimble_prox_prph() {
    run_nimble_parity_case(
        PLAN, "t46_352_bt_nimble_prox_prph", "bluetooth/nimble/ble_proximity_sensor/proximity_sensor_prph/main/main.c",
        "bt_nimble_prox_p", "nimble_prox_p_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=ble_prox_prph\nnimble:freertos_init\nI NimBLE_PROX_PRPH: BLE Host Task Started\nnimble:run\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #353: bluetooth/nimble/ble_spp/spp_client/main/main.c
#[test]
fn t46_353_bt_nimble_spp_client() {
    let uart_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define UART_NUM_0 0
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_HW_FLOWCTRL_RTS 1
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE (-1)
typedef enum { UART_DATA=0, UART_BREAK, UART_BUFFER_FULL, UART_FIFO_OVF, UART_FRAME_ERR, UART_PARITY_ERR, UART_DATA_BREAK, UART_PATTERN_DET, UART_EVENT_MAX } uart_event_type_t;
typedef struct { uart_event_type_t type; size_t size; } uart_event_t;
typedef struct { int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; int rx_flow_ctrl_thresh; int source_clk; } uart_config_t;
esp_err_t uart_driver_install(int port, int rx, int tx, int qsz, QueueHandle_t *q, int flags);
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
int uart_read_bytes(int port, void *buf, uint32_t len, TickType_t tout);
int uart_write_bytes(int port, const void *buf, size_t len);
esp_err_t uart_flush_input(int port);
"#;
    let extra_c = r#"
esp_err_t uart_driver_install(int p, int rx, int tx, int q, QueueHandle_t *qh, int f) { (void)p;(void)rx;(void)tx;(void)q;(void)f; if(qh)*qh=(void*)1; return ESP_OK; }
esp_err_t uart_param_config(int p, const void *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t uart_set_pin(int p, int a, int b, int c, int d) { (void)p;(void)a;(void)b;(void)c;(void)d; return ESP_OK; }
int uart_read_bytes(int p, void *b, uint32_t l, TickType_t t) { (void)p;(void)b;(void)l;(void)t; return 0; }
int uart_write_bytes(int p, const void *b, size_t l) { (void)p;(void)b;(void)l; return 0; }
esp_err_t uart_flush_input(int p) { (void)p; return ESP_OK; }
"#;
    run_nimble_parity_case(
        PLAN, "t46_353_bt_nimble_spp_client", "bluetooth/nimble/ble_spp/spp_client/main/main.c",
        "bt_nimble_spp_c", "nimble_spp_c_run",
        r#"printf("nvs:init\nnimble:init\ntask:uTask\ngap:name=nimble-ble-spp-client\nstore:init\nnimble:freertos_init\nI NimBLE_SPP_BLE_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        extra_c, &[("driver/uart.h", uart_h)], &[],
    );
}

// #354: bluetooth/nimble/blecent/main/main.c
#[test]
fn t46_354_bt_nimble_blecent() {
    run_nimble_parity_case(
        PLAN, "t46_354_bt_nimble_blecent", "bluetooth/nimble/blecent/main/main.c",
        "bt_nimble_cent", "nimble_cent_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble-blecent\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_CENT: BLE Host Task Started\nnimble:run\ngap:disc\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #355: bluetooth/nimble/blecsc/main/main.c
#[test]
fn t46_355_bt_nimble_blecsc() {
    let extra_c = "uint16_t csc_measurement_handle = 1; uint16_t csc_control_point_handle = 2; int gatt_svr_chr_notify_csc_measurement(uint16_t h) { (void)h; return 0; } void gatt_svr_set_cp_indicate(uint8_t s) { (void)s; }\n";
    run_nimble_parity_case(
        PLAN, "t46_355_bt_nimble_blecsc", "bluetooth/nimble/blecsc/main/main.c",
        "bt_nimble_csc", "nimble_csc_run",
        r#"printf("nvs:init\nnimble:init\nnimble:freertos_init\nI NimBLE_BLE_CSC: BLE Host Task Started\nnimble:run\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        extra_c, &[], &[],
    );
}

// #356: bluetooth/nimble/blemesh/main/app_mesh.c
#[test]
fn t46_356_bt_nimble_blemesh() {
    let extra_c = "int bt_mesh_cfg_cli_comp_data_get(uint16_t a, uint16_t b, uint8_t c, uint8_t *d, void *e) { (void)a;(void)b;(void)c;(void)d;(void)e; return 0; }\n";
    run_nimble_parity_case(
        PLAN, "t46_356_bt_nimble_blemesh", "bluetooth/nimble/blemesh/main/app_mesh.c",
        "bt_nimble_mesh", "nimble_mesh_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nnimble:run\nI NimBLE_MESH: Bluetooth initialized\nmesh:init\nI NimBLE_MESH: Mesh initialized\nnimble:freertos_deinit\n");"#,
        extra_c, &[], &[],
    );
}

// #357: bluetooth/nimble/bleprph/main/main.c
#[test]
fn t46_357_bt_nimble_bleprph() {
    run_nimble_parity_case(
        PLAN, "t46_357_bt_nimble_bleprph", "bluetooth/nimble/bleprph/main/main.c",
        "bt_nimble_prph", "nimble_prph_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=nimble-bleprph\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PRPH: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        "", &[], &[],
    );
}

// #358: bluetooth/nimble/bleprph_host_only/main/main.c
#[test]
fn t46_358_bt_nimble_bleprph_host_only() {
    let extra_c = "void uart_driver_init(void) { printf(\"uart:drv_init\\n\"); }\nvoid hci_uart_init(void) { printf(\"hci_uart:init\\n\"); }\nint hci_uart_open(void) { printf(\"hci_uart:open\\n\"); return 0; }\n";
    run_nimble_parity_case(
        PLAN, "t46_358_bt_nimble_bleprph_host_only", "bluetooth/nimble/bleprph_host_only/main/main.c",
        "bt_nimble_prph_ho", "nimble_prph_ho_run",
        r#"printf("nvs:init\nhci_uart:open\nnimble:init\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PRPH: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        extra_c, &[], &[],
    );
}

// #359: bluetooth/nimble/bleprph_wifi_coex/main/main.c
#[test]
fn t46_359_bt_nimble_bleprph_wifi_coex() {
    let wifi_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "esp_event.h"
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define WIFI_AUTH_WPA2_PSK 3
#define WIFI_AUTH_WEP 1
#define WIFI_AUTH_WPA_WPA2_PSK 4
#define WIFI_AUTH_WPA3_PSK 6
#define WIFI_AUTH_OPEN 0
#define WIFI_PS_MIN_MODEM 1
#define WIFI_STORAGE_RAM 0
#define WIFI_EVENT_STA_START 2
#define WIFI_EVENT_STA_DISCONNECTED 5
#define IP_EVENT_STA_GOT_IP 0
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%d.%d.%d.%d"
#define IP2STR(ip) 192,168,1,2
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { 0 }
typedef struct {
    struct {
        uint8_t ssid[32]; uint8_t password[64];
        struct { int authmode; } threshold;
        struct { bool capable; bool required; } pmf_cfg;
        int sae_pwe_h2e;
    } sta;
} wifi_config_t;
#define WPA3_SAE_PWE_BOTH 2
typedef void *esp_netif_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *c);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int i, wifi_config_t *c);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_set_ps(int ps);
"#;
    let event_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *a, esp_event_base_t b, int32_t i, void *d);
#define ESP_EVENT_ANY_ID (-1)
extern esp_event_base_t const WIFI_EVENT;
extern esp_event_base_t const IP_EVENT;
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t i, esp_event_handler_t h, void *a, esp_event_handler_instance_t *o);
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t b, int32_t i, esp_event_handler_instance_t o);
"#;
    let ping_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef struct { uint32_t addr; } ip4_addr_t;
typedef struct { union { ip4_addr_t ip4; } u_addr; uint8_t type; } ip_addr_t;
#define IPADDR_TYPE_V4 0
#define ip_2_ip4(ip) (&(ip)->u_addr.ip4)
#define ip_2_ip6(ip) (&(ip)->u_addr.ip4)
#define inet6_ntoa(x) ((void)(x), "::1")
#define IP_IS_V4(ip) ((ip)->type == IPADDR_TYPE_V4)
#define CONFIG_EXAMPLE_ESP_PING_COUNT 2
#define CONFIG_EXAMPLE_ESP_PING_IP "127.0.0.1"
#define ip4addr_ntoa(ip) "192.168.1.1"
#define ipaddr_ntoa(ip) "192.168.1.1"
#define inet_addr_to_ip4addr(dst, src) do { (dst)->addr = (src)->s_addr; } while(0)
#define IP_SET_TYPE_VAL(ip, t) do { (ip).type = (t); } while(0)
typedef void *esp_ping_handle_t;
typedef struct { uint32_t count; uint32_t interval_ms; uint32_t timeout_ms; uint32_t data_size; uint8_t tos; uint8_t ttl; ip_addr_t target_addr; uint32_t task_stack_size; uint32_t task_prio; uint32_t interface; } esp_ping_config_t;
#define ESP_PING_DEFAULT_CONFIG() { .count = 5, .interval_ms = 1000, .timeout_ms = 1000, .data_size = 64 }
typedef struct {
    void *cb_args;
    void (*on_ping_success)(esp_ping_handle_t h, void *args);
    void (*on_ping_timeout)(esp_ping_handle_t h, void *args);
    void (*on_ping_end)(esp_ping_handle_t h, void *args);
} esp_ping_callbacks_t;
enum { ESP_PING_PROF_SEQNO=0, ESP_PING_PROF_TTL, ESP_PING_PROF_REQUEST, ESP_PING_PROF_REPLY, ESP_PING_PROF_DURATION, ESP_PING_PROF_SIZE, ESP_PING_PROF_IPADDR, ESP_PING_PROF_TIMEGAP };
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *out);
esp_err_t esp_ping_start(esp_ping_handle_t h);
esp_err_t esp_ping_delete_session(esp_ping_handle_t h);
esp_err_t esp_ping_get_profile(esp_ping_handle_t h, int prof, void *data, uint32_t sz);
"#;
    let extra_c = r#"
#include "esp_event.h"
#include "esp_wifi.h"
#include "ping/ping_sock.h"
esp_event_base_t const WIFI_EVENT = "WIFI";
esp_event_base_t const IP_EVENT = "IP";
esp_err_t esp_netif_init(void) { return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { return (esp_netif_t *)1; }
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t i, esp_event_handler_t h, void *a, esp_event_handler_instance_t *o) { (void)b;(void)i;(void)h;(void)a; if(o)*o=(void*)1; return ESP_OK; }
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t b, int32_t i, esp_event_handler_instance_t o) { (void)b;(void)i;(void)o; return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { (void)m; return ESP_OK; }
esp_err_t esp_wifi_set_config(int i, wifi_config_t *c) { (void)i;(void)c; return ESP_OK; }
esp_err_t esp_wifi_start(void) { return ESP_OK; }
esp_err_t esp_wifi_connect(void) { return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { (void)ps; return ESP_OK; }
esp_err_t esp_ping_new_session(const esp_ping_config_t *c, const esp_ping_callbacks_t *cb, esp_ping_handle_t *o) { (void)c;(void)cb; if(o)*o=(void*)1; return ESP_OK; }
esp_err_t esp_ping_start(esp_ping_handle_t h) { (void)h; printf("ping:start\n"); return ESP_OK; }
esp_err_t esp_ping_delete_session(esp_ping_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_ping_get_profile(esp_ping_handle_t h, int p, void *d, uint32_t s) { (void)h;(void)p; if(d) memset(d,0,s); return ESP_OK; }
void vEventGroupDelete(EventGroupHandle_t g) { (void)g; }
void inet6_addr_to_ip6addr(void *d, const void *s) { (void)d;(void)s; }
"#;
    run_nimble_parity_case(
        PLAN, "t46_359_bt_nimble_bleprph_wifi_coex", "bluetooth/nimble/bleprph_wifi_coex/main/main.c",
        "bt_nimble_wcoex", "nimble_wcoex_run",
        r#"printf("nvs:init\nI wifi_prph_coex: ESP_WIFI_MODE_STA\nI wifi_prph_coex: wifi_init_sta finished.\nI wifi_prph_coex: connected to ap SSID:test_ssid password:test_pass\nping:start\nnimble:init\nstore:init\nnimble:freertos_init\nI wifi_prph_coex: BLE Host Task Started\nnimble:run\nI wifi_prph_coex: Device Address:06:05:04:03:02:01\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        extra_c,
        &[
            ("esp_wifi.h", wifi_h), ("esp_event.h", event_h), ("ping/ping_sock.h", ping_h),
            ("lwip/err.h", "#pragma once\n"), ("lwip/sys.h", "#pragma once\n"),
            ("lwip/inet.h", "#pragma once\n#include <arpa/inet.h>\n#undef inet_ntoa\n#define inet_ntoa(x) ((void)(x), \"192.168.1.1\")\n"),
            ("lwip/netdb.h", "#pragma once\n#include <netdb.h>\n"),
            ("lwip/sockets.h", "#pragma once\n#include <sys/socket.h>\n"),
        ],
        &[],
    );
}

// #360: bluetooth/nimble/power_save/main/main.c
#[test]
fn t46_360_bt_nimble_power_save() {
    let pm_h = r#"
#pragma once
#include <stdbool.h>
#include "esp_err.h"
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;
esp_err_t esp_pm_configure(const void *cfg);
"#;
    let extra_c = "esp_err_t esp_pm_configure(const void *c) { (void)c; printf(\"pm:cfg\\n\"); return ESP_OK; }\n";
    run_nimble_parity_case(
        PLAN, "t46_360_bt_nimble_power_save", "bluetooth/nimble/power_save/main/main.c",
        "bt_nimble_psave", "nimble_psave_run",
        r#"printf("nvs:init\nnimble:init\nstore:init\nnimble:freertos_init\nI NimBLE_BLE_PRPH: BLE Host Task Started\nnimble:run\n01:02:03:04:05:06gap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        extra_c, &[("esp_pm.h", pm_h)], &[],
    );
}

// #361: bluetooth/nimble/throughput_app/blecent_throughput/main/main.c
#[test]
fn t46_361_bt_nimble_cent_throughput() {
    let console_h = format!(
        "{}\n{}",
        BASE_ESP_CONSOLE_H,
        r#"
typedef int (*esp_console_cmd_func_t)(int argc, char **argv);
typedef struct { const char *command; const char *help; const char *hint; esp_console_cmd_func_t func; void *argtable; } esp_console_cmd_t;
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_register_help_command(void);
"#
    );
    let extra_c = r#"
#include "esp_console.h"
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) { (void)d;(void)c; *o=(void*)1; return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("repl:start\n"); return ESP_OK; }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_console_register_help_command(void) { return ESP_OK; }
esp_err_t esp_console_run(const char *l, int *r) { (void)l; if(r)*r=0; return ESP_OK; }
char *linenoise(const char *p) { (void)p; exit(0); return NULL; }
int linenoiseHistoryAdd(const char *l) { (void)l; return 0; }
void linenoiseFree(void *p) { (void)p; }
int scli_receive_yesno(bool *c) { if(c)*c=false; return 0; }
void scli_reset_queue(void) {}
int cli_receive_key(int *k) { if(k)*k=0; return 0; }
void register_system(void) {}
void ble_register_cli(void) {}
"#;
    run_nimble_parity_case(
        PLAN, "t46_361_bt_nimble_cent_throughput", "bluetooth/nimble/throughput_app/blecent_throughput/main/main.c",
        "bt_nimble_cthru", "nimble_cthru_run",
        r#"printf("nvs:init\nnimble:init\ngap:name=gattc-throughput\nstore:init\nnimble:freertos_init\nI blecent_throughput: BLE Host Task Started\nnimble:run\nI blecent_throughput: Do you want to configure connection params ? \nI blecent_throughput: If yes then enter in this format: `Insert Yes` \ngap:disc\nnimble:freertos_deinit\n\n ===============================================================================================\n |                         Steps to test nimble throughput                                       |\n |                                                                                               |\n |  1. Print 'help' to gain overview of commands                                                 |\n |                                                                                               |\n\n ===============================================================================================\n");"#,
        extra_c,
        &[
            ("esp_console.h", &console_h), ("linenoise/linenoise.h", "#pragma once\n"),
            ("driver/uart.h", "#pragma once\n"), ("esp_vfs_dev.h", "#pragma once\n"),
            ("argtable3/argtable3.h", "#pragma once\n"), ("cmd_system.h", "#pragma once\nvoid register_system(void);\n"),
            ("../src/ble_hs_hci_priv.h", "#pragma once\n"),
        ],
        &[],
    );
}

// #362: bluetooth/nimble/throughput_app/bleprph_throughput/main/main.c
#[test]
fn t46_362_bt_nimble_prph_throughput() {
    let extra_c = "uint16_t notify_handle = 1;\n";
    run_nimble_parity_case(
        PLAN, "t46_362_bt_nimble_prph_throughput", "bluetooth/nimble/throughput_app/bleprph_throughput/main/main.c",
        "bt_nimble_pthru", "nimble_pthru_run",
        r#"printf("nvs:init\nnimble:init\ntask:notify_task\nnimble:freertos_init\nI bleprph_throughput: BLE Host Task Started\nnimble:run\nI bleprph_throughput: Device Address: \nI bleprph_throughput: 06:05:04:03:02:01\ngap:adv_fields\ngap:adv_start\nnimble:freertos_deinit\n");"#,
        extra_c, &[], &[],
    );
}
