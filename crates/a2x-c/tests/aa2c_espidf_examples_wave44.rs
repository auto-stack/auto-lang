//! PLAN-1617: Official ESP-IDF v5.5.2 Examples Wave 44 (Tier 47 — ESP-BLE-Mesh Finale, 16 Examples)
//! Closes ALL 16/16 official `bluetooth/esp_ble_mesh/*` examples to 100%!
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use espidf_wave_common::bt_ble_mesh::run_ble_mesh_parity_case;
use espidf_wave_common::BASE_ESP_CONSOLE_H;

const PLAN: &str = "plan-1617";

// #363: bluetooth/esp_ble_mesh/aligenie_demo/main/aligenie_demo.c
#[test]
fn t47_363_bt_mesh_aligenie() {
    let lb_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#define EFFECT_BLINK 0
#define EFFECT_BREATH 1
#define WORK_COLOR 0
#define WORK_WHITE 1
typedef struct { uint8_t red, green, blue, max_brightness, min_brightness; uint32_t effect_cycle_ms; int effect_type; int mode; uint16_t cct; uint32_t total_ms; bool interrupt_forbidden; } lightbulb_effect_config_t;
esp_err_t lightbulb_set_switch(bool s);
esp_err_t lightbulb_set_hsv(uint16_t h, uint8_t s, uint8_t v);
esp_err_t lightbulb_set_cctb(uint16_t c, uint8_t b);
esp_err_t lightbulb_set_brightness(uint8_t b);
esp_err_t lightbulb_set_cct(uint16_t c);
esp_err_t lightbulb_basic_effect_start(const lightbulb_effect_config_t *c);
esp_err_t lightbulb_basic_effect_stop(void);
esp_err_t lightbulb_basic_effect_stop_and_restore(void);
bool lightbulb_get_switch(void);
uint16_t lightbulb_get_hue(void);
uint8_t lightbulb_get_saturation(void);
uint8_t lightbulb_get_value(void);
uint16_t lightbulb_get_cct_percentage(void);
uint8_t lightbulb_get_brightness(void);
int lightbulb_get_mode(void);
"#;
    let sha_h = r#"
#pragma once
#include <stddef.h>
typedef struct { int x; } mbedtls_sha256_context;
void mbedtls_sha256_init(mbedtls_sha256_context *c);
void mbedtls_sha256_free(mbedtls_sha256_context *c);
int mbedtls_sha256_starts(mbedtls_sha256_context *c, int i);
int mbedtls_sha256_update(mbedtls_sha256_context *c, const unsigned char *d, size_t l);
int mbedtls_sha256_finish(mbedtls_sha256_context *c, unsigned char o[32]);
"#;
    let extra_c = r#"
#include "lightbulb.h"
#include "mbedtls/sha256.h"
esp_err_t lightbulb_set_switch(bool s) { (void)s; return ESP_OK; }
esp_err_t lightbulb_set_hsv(uint16_t h, uint8_t s, uint8_t v) { (void)h;(void)s;(void)v; return ESP_OK; }
esp_err_t lightbulb_set_cctb(uint16_t c, uint8_t b) { (void)c;(void)b; return ESP_OK; }
esp_err_t lightbulb_set_brightness(uint8_t b) { (void)b; return ESP_OK; }
esp_err_t lightbulb_set_cct(uint16_t c) { (void)c; return ESP_OK; }
esp_err_t lightbulb_basic_effect_start(const lightbulb_effect_config_t *c) { (void)c; return ESP_OK; }
esp_err_t lightbulb_basic_effect_stop(void) { return ESP_OK; }
esp_err_t lightbulb_basic_effect_stop_and_restore(void) { return ESP_OK; }
bool lightbulb_get_switch(void) { return false; }
uint16_t lightbulb_get_hue(void) { return 0; }
uint8_t lightbulb_get_saturation(void) { return 0; }
uint8_t lightbulb_get_value(void) { return 0; }
uint16_t lightbulb_get_cct_percentage(void) { return 50; }
uint8_t lightbulb_get_brightness(void) { return 50; }
int lightbulb_get_mode(void) { return 0; }
void mbedtls_sha256_init(mbedtls_sha256_context *c) { (void)c; }
void mbedtls_sha256_free(mbedtls_sha256_context *c) { (void)c; }
int mbedtls_sha256_starts(mbedtls_sha256_context *c, int i) { (void)c;(void)i; return 0; }
int mbedtls_sha256_update(mbedtls_sha256_context *c, const unsigned char *d, size_t l) { (void)c;(void)d;(void)l; return 0; }
int mbedtls_sha256_finish(mbedtls_sha256_context *c, unsigned char o[32]) { (void)c; memset(o,0x11,32); return 0; }
esp_err_t esp_read_mac(uint8_t *m, int t) { (void)t; memset(m,0xAA,6); return ESP_OK; }
esp_err_t genie_mesh_init(void *cb) { (void)cb; printf("genie:init\n"); return ESP_OK; }
void genie_event_send(int e, void *a) { (void)e;(void)a; }
esp_err_t genie_reset_by_repeat_init(void) { return ESP_OK; }
esp_err_t genie_indicate_publish(uint16_t a, uint8_t *d, uint8_t l) { (void)a;(void)d;(void)l; return ESP_OK; }
esp_err_t genie_vendor_model_send(void *m, void *c, uint32_t op, uint8_t *d, uint16_t l) { (void)m;(void)c;(void)op;(void)d;(void)l; return ESP_OK; }
uint32_t g_indication_flag = 0;
void genie_model_dispatch(void *a, void *b) { (void)a;(void)b; }
void genie_event(int e, void *a) { (void)e;(void)a; }
const char *util_hex2str(const uint8_t *b, size_t l) { (void)b;(void)l; return "00"; }
esp_err_t ble_mesh_nvs_erase(uint32_t h, const char *k) { (void)h;(void)k; return ESP_OK; }
void board_led_hsl(uint16_t h, uint16_t s, uint16_t l) { (void)h;(void)s;(void)l; }
void board_led_lightness(uint16_t l) { (void)l; }
void board_led_switch(bool on) { (void)on; }
esp_err_t esp_ble_mesh_model_subscribe_group_addr(uint16_t a, uint16_t c, uint16_t m, uint16_t g) { (void)a;(void)c;(void)m;(void)g; return ESP_OK; }
uint16_t convert_lightness_linear_to_actual(uint16_t v) { return v; }
uint16_t convert_lightness_actual_to_linear(uint16_t v) { return v; }
esp_err_t esp_ble_mesh_server_model_update_state(void *m, int t, void *v) { (void)m;(void)t;(void)v; return ESP_OK; }
int mbedtls_sha256(const unsigned char *in, size_t ilen, unsigned char out[32], int is224) { (void)in;(void)ilen;(void)is224; memset(out,0x11,32); return 0; }
int mac_str2hex(const char *s, uint8_t *o) { (void)s; memset(o,0xAA,6); return 0; }
void swap_buf(uint8_t *d, const uint8_t *s, uint16_t l) { if(d&&s) memcpy(d,s,l); }
esp_err_t esp_base_mac_addr_set(const uint8_t *m) { (void)m; return ESP_OK; }
"#;
    run_ble_mesh_parity_case(
        PLAN, "t47_363_bt_mesh_aligenie", "bluetooth/esp_ble_mesh/aligenie_demo/main/aligenie_demo.c",
        "bt_mesh_genie", "mesh_genie_run",
        r#"printf("I genie_demo: Initializing...\nboard:init\nnvs:init\nI genie_demo: authvalue_string: 000003e9,aabbccddeeff,0123456789abcdef0123456789abcdef\nbt:init\nmesh:init\nmesh:node_prov=3\nW genie_demo: node not provisioned\n");"#,
        extra_c, &[("lightbulb.h", lb_h), ("mbedtls/sha256.h", sha_h)], &[],
    );
}

// #364: bluetooth/esp_ble_mesh/directed_forwarding/df_client/main/main.c
#[test]
fn t47_364_bt_mesh_df_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_364_bt_mesh_df_client", "bluetooth/esp_ble_mesh/directed_forwarding/df_client/main/main.c",
        "bt_mesh_df_c", "mesh_df_c_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nHEX EXAMPLE:Provisioner bd address:  len=6\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: BLE Mesh Provisioner initialized\n");"#,
        "", &[], &[],
    );
}

// #365: bluetooth/esp_ble_mesh/directed_forwarding/df_server/main/main.c
#[test]
fn t47_365_bt_mesh_df_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_365_bt_mesh_df_server", "bluetooth/esp_ble_mesh/directed_forwarding/df_server/main/main.c",
        "bt_mesh_df_s", "mesh_df_s_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nHEX EXAMPLE:Provisioner bd address:  len=6\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #366: bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_client/main/main.c
#[test]
fn t47_366_bt_mesh_fast_prov_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_366_bt_mesh_fast_prov_client", "bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_client/main/main.c",
        "bt_mesh_fp_c", "mesh_fp_c_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: BLE Mesh Provisioner initialized\n");"#,
        "", &[], &[],
    );
}

// #367: bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_server/main/main.c
#[test]
fn t47_367_bt_mesh_fast_prov_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_367_bt_mesh_fast_prov_server", "bluetooth/esp_ble_mesh/fast_provisioning/fast_prov_server/main/main.c",
        "bt_mesh_fp_s", "mesh_fp_s_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Fast Prov Node initialized\n");"#,
        "", &[], &[],
    );
}

// #368: bluetooth/esp_ble_mesh/onoff_models/onoff_client/main/main.c
#[test]
fn t47_368_bt_mesh_onoff_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_368_bt_mesh_onoff_client", "bluetooth/esp_ble_mesh/onoff_models/onoff_client/main/main.c",
        "bt_mesh_oo_c", "mesh_oo_c_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #369: bluetooth/esp_ble_mesh/onoff_models/onoff_server/main/main.c
#[test]
fn t47_369_bt_mesh_onoff_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_369_bt_mesh_onoff_server", "bluetooth/esp_ble_mesh/onoff_models/onoff_server/main/main.c",
        "bt_mesh_oo_s", "mesh_oo_s_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #370: bluetooth/esp_ble_mesh/provisioner/main/main.c
#[test]
fn t47_370_bt_mesh_provisioner() {
    run_ble_mesh_parity_case(
        PLAN, "t47_370_bt_mesh_provisioner", "bluetooth/esp_ble_mesh/provisioner/main/main.c",
        "bt_mesh_prov", "mesh_prov_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: BLE Mesh Provisioner initialized\n");"#,
        "", &[], &[],
    );
}

// #371: bluetooth/esp_ble_mesh/remote_provisioning/rpr_client/main/main.c
#[test]
fn t47_371_bt_mesh_rpr_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_371_bt_mesh_rpr_client", "bluetooth/esp_ble_mesh/remote_provisioning/rpr_client/main/main.c",
        "bt_mesh_rpr_c", "mesh_rpr_c_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: BLE Mesh Provisioner initialized\n");"#,
        "", &[], &[],
    );
}

// #372: bluetooth/esp_ble_mesh/remote_provisioning/rpr_server/main/main.c
#[test]
fn t47_372_bt_mesh_rpr_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_372_bt_mesh_rpr_server", "bluetooth/esp_ble_mesh/remote_provisioning/rpr_server/main/main.c",
        "bt_mesh_rpr_s", "mesh_rpr_s_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nHEX EXAMPLE:uuid len=16\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #373: bluetooth/esp_ble_mesh/remote_provisioning/unprov_dev/main/main.c
#[test]
fn t47_373_bt_mesh_rpr_unprov_dev() {
    run_ble_mesh_parity_case(
        PLAN, "t47_373_bt_mesh_rpr_unprov_dev", "bluetooth/esp_ble_mesh/remote_provisioning/unprov_dev/main/main.c",
        "bt_mesh_rpr_u", "mesh_rpr_u_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #374: bluetooth/esp_ble_mesh/sensor_models/sensor_client/main/main.c
#[test]
fn t47_374_bt_mesh_sensor_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_374_bt_mesh_sensor_client", "bluetooth/esp_ble_mesh/sensor_models/sensor_client/main/main.c",
        "bt_mesh_sens_c", "mesh_sens_c_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nboard:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: BLE Mesh sensor client initialized\n");"#,
        "", &[], &[],
    );
}

// #375: bluetooth/esp_ble_mesh/sensor_models/sensor_server/main/main.c
#[test]
fn t47_375_bt_mesh_sensor_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_375_bt_mesh_sensor_server", "bluetooth/esp_ble_mesh/sensor_models/sensor_server/main/main.c",
        "bt_mesh_sens_s", "mesh_sens_s_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nboard:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh sensor server initialized\n");"#,
        "", &[], &[],
    );
}

// #376: bluetooth/esp_ble_mesh/vendor_models/vendor_client/main/main.c
#[test]
fn t47_376_bt_mesh_vendor_client() {
    run_ble_mesh_parity_case(
        PLAN, "t47_376_bt_mesh_vendor_client", "bluetooth/esp_ble_mesh/vendor_models/vendor_client/main/main.c",
        "bt_mesh_vend_c", "mesh_vend_c_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nboard:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:prov_en=3\nI EXAMPLE: ESP BLE Mesh Provisioner initialized\n");"#,
        "", &[], &[],
    );
}

// #377: bluetooth/esp_ble_mesh/vendor_models/vendor_server/main/main.c
#[test]
fn t47_377_bt_mesh_vendor_server() {
    run_ble_mesh_parity_case(
        PLAN, "t47_377_bt_mesh_vendor_server", "bluetooth/esp_ble_mesh/vendor_models/vendor_server/main/main.c",
        "bt_mesh_vend_s", "mesh_vend_s_run",
        r#"printf("I EXAMPLE: Initializing...\nnvs:init\nboard:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Node initialized\n");"#,
        "", &[], &[],
    );
}

// #378: bluetooth/esp_ble_mesh/wifi_coexist/main/main.c
#[test]
fn t47_378_bt_mesh_wifi_coexist() {
    let extra_c = r#"
#include "esp_console.h"
void initialise_wifi(void) { printf("wifi:init\n"); }
void register_wifi(void) { printf("wifi:reg\n"); }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) { (void)d;(void)c; *o=(void*)1; return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("repl:start\n"); return ESP_OK; }
"#;
    run_ble_mesh_parity_case(
        PLAN, "t47_378_bt_mesh_wifi_coexist", "bluetooth/esp_ble_mesh/wifi_coexist/main/main.c",
        "bt_mesh_wcoex", "mesh_wcoex_run",
        r#"printf("I EXAMPLE: Initializing...\nboard:init\nnvs:init\nbt:init\nmesh:uuid\nmesh:init\nmesh:node_prov=3\nI EXAMPLE: BLE Mesh Wi-Fi Coexist Node initialized\nwifi:init\nwifi:reg\n\n ==================================================\n |       Steps to test WiFi throughput            |\n |                                                |\n |  1. Print 'help' to gain overview of commands  |\n |  2. Configure device to station or soft-AP     |\n |  3. Setup WiFi connection                      |\n |  4. Run iperf to test UDP/TCP RX/TX throughput |\n |                                                |\n =================================================\n\nrepl:start\n");"#,
        extra_c,
        &[
            ("esp_console.h", BASE_ESP_CONSOLE_H), ("esp_wifi.h", "#pragma once\n#include \"esp_err.h\"\n"),
            ("esp_vfs_dev.h", "#pragma once\n"), ("driver/uart.h", "#pragma once\n"),
            ("linenoise/linenoise.h", "#pragma once\n"), ("argtable3/argtable3.h", "#pragma once\n"),
        ],
        &[],
    );
}
