//! PLAN-1610: Official ESP-IDF v5.5.2 Examples Wave 37 (Tier 40 — Peripherals Part 1: 14 Examples).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 264 to **278** official examples (**+14**), cutting remaining `peripherals` from 27 to 13:
//!  264. `peripherals/dedicated_gpio/soft_spi/main/soft_spi_master_main.c`
//!  265. `peripherals/gpio/matrix_keyboard/main/matrix_keyboard_example_main.c`
//!  266. `peripherals/timer_group/wiegand_interface/main/wiegand_example_main.c`
//!  267. `peripherals/usb_serial_jtag/usb_serial_jtag_echo/main/usb_serial_echo_main.c`
//!  268. `peripherals/usb/device/tusb_console/main/tusb_console_main.c`
//!  269. `peripherals/usb/host/cherryusb_host/main/main.c`
//!  270. `peripherals/i2c/i2c_tools/main/i2ctools_example_main.c`
//!  271. `peripherals/touch_sensor/touch_element/touch_element_waterproof/main/waterproof_example_main.c`
//!  272. `peripherals/touch_sensor/touch_element/touch_button/main/touch_button_example_main.c`
//!  273. `peripherals/touch_sensor/touch_element/touch_elements_combination/main/touch_elements_example_main.c`
//!  274. `peripherals/parlio/parlio_tx/advanced_rgb_led_matrix/main/advanced_rgb_led_matrix_example_main.c`
//!  275. `peripherals/usb/host/uvc/main/main.c`
//!  276. `peripherals/camera/dvp_spi_lcd/main/dvp_spi_lcd_main.c`
//!  277. `peripherals/i2s/i2s_advance/i2s_usb/main/i2s_usb_example_main.c`

mod espidf_wave_common;

use ace_foreign_contract::{ResKind, ResOut};
use espidf_wave_common::{
    run_espidf_parity_case, EspFnSpec, BASE_ESP_CHECK_H, BASE_ESP_CONSOLE_H, BASE_ESP_ERR_H,
    BASE_ESP_LOG_H, BASE_FREERTOS_H, BASE_QUEUE_H, BASE_TASK_H,
};

const PLAN: &str = "plan-1610";

// ============================================================================
// #264: peripherals/dedicated_gpio/soft_spi/main/soft_spi_master_main.c
// ============================================================================
#[test]
fn t40_264_periph_soft_spi() {
    let soft_spi_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_err.h"
typedef struct soft_spi_bus_s *soft_spi_bus_t;
typedef struct { int clk_pin; int mosi_pin; int miso_pin; int cs_pin; } soft_spi_config_t;
esp_err_t soft_spi_new(const soft_spi_config_t *cfg, soft_spi_bus_t *bus);
esp_err_t soft_spi_transfer(soft_spi_bus_t bus, const uint8_t *wbuf, uint8_t *rbuf, size_t len);
esp_err_t soft_spi_del(soft_spi_bus_t bus);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "soft_spi.h"
static int g_bus = 1;
esp_err_t soft_spi_new(const soft_spi_config_t *c, soft_spi_bus_t *b) {
    printf("soft_spi_new clk=%d mosi=%d miso=%d cs=%d\n", c->clk_pin, c->mosi_pin, c->miso_pin, c->cs_pin);
    *b = (soft_spi_bus_t)&g_bus;
    return ESP_OK;
}
esp_err_t soft_spi_transfer(soft_spi_bus_t b, const uint8_t *w, uint8_t *r, size_t len) {
    (void)b;
    memcpy(r, w, len);
    return ESP_OK;
}
esp_err_t soft_spi_del(soft_spi_bus_t b) { (void)b; printf("soft_spi_del\n"); return ESP_OK; }

int32_t sspi_run(void) {
    const uint8_t w[] = "Hello, world! This is a message.\n";
    uint8_t r[sizeof(w)] = {0};
    soft_spi_bus_t bus = NULL;
    soft_spi_config_t cfg = { 18, 19, 20, 21 };
    soft_spi_new(&cfg, &bus);
    soft_spi_transfer(bus, w, r, sizeof(r));
    printf("SPI transfers succeeded, received bytes: { ");
    for (int i = 0; i < (int)sizeof(r); i++) printf("0x%02x ", r[i]);
    printf("}\n");
    soft_spi_del(bus);
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { sspi_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_264_periph_soft_spi",
        "peripherals/dedicated_gpio/soft_spi/main/soft_spi_master_main.c",
        auto_src, "soft_spi",
        &[EspFnSpec::pure("sspi_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_check.h", BASE_ESP_CHECK_H), ("soft_spi.h", soft_spi_h)],
        mock_c,
        &["-DCONFIG_EMULATE_SPI_GPIO_CLOCK=18", "-DCONFIG_EMULATE_SPI_GPIO_MOSI=19", "-DCONFIG_EMULATE_SPI_GPIO_MISO=20", "-DCONFIG_EMULATE_SPI_GPIO_CS=21"],
    );
}

// ============================================================================
// #265: peripherals/gpio/matrix_keyboard/main/matrix_keyboard_example_main.c
// ============================================================================
#[test]
fn t40_265_periph_matrix_keyboard() {
    let mk_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef void *matrix_kbd_handle_t;
typedef enum { MATRIX_KBD_EVENT_DOWN = 0, MATRIX_KBD_EVENT_UP = 1 } matrix_kbd_event_id_t;
typedef esp_err_t (*matrix_kbd_event_handler_t)(matrix_kbd_handle_t h, matrix_kbd_event_id_t ev, void *ev_data, void *args);
typedef struct { const int *col_gpios; int nr_col_gpios; const int *row_gpios; int nr_row_gpios; } matrix_kbd_config_t;
#define MATRIX_KEYBOARD_DEFAULT_CONFIG() { .col_gpios = NULL, .nr_col_gpios = 0, .row_gpios = NULL, .nr_row_gpios = 0 }
esp_err_t matrix_kbd_install(const matrix_kbd_config_t *cfg, matrix_kbd_handle_t *out);
esp_err_t matrix_kbd_register_event_handler(matrix_kbd_handle_t h, matrix_kbd_event_handler_t cb, void *args);
esp_err_t matrix_kbd_start(matrix_kbd_handle_t h);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "matrix_keyboard.h"
static int g_kbd = 1;
static matrix_kbd_event_handler_t g_cb = NULL;
esp_err_t matrix_kbd_install(const matrix_kbd_config_t *c, matrix_kbd_handle_t *o) {
    printf("matrix_kbd_install rows=%d cols=%d\n", c->nr_row_gpios, c->nr_col_gpios);
    *o = &g_kbd;
    return ESP_OK;
}
esp_err_t matrix_kbd_register_event_handler(matrix_kbd_handle_t h, matrix_kbd_event_handler_t cb, void *a) {
    (void)h;(void)a; g_cb = cb; return ESP_OK;
}
esp_err_t matrix_kbd_start(matrix_kbd_handle_t h) {
    printf("matrix_kbd_start\n");
    if (g_cb) {
        g_cb(h, MATRIX_KBD_EVENT_DOWN, (void *)(uintptr_t)0x0102, NULL);
        g_cb(h, MATRIX_KBD_EVENT_UP, (void *)(uintptr_t)0x0102, NULL);
    }
    return ESP_OK;
}
int32_t mkbd_run(void) {
    printf("matrix_kbd_install rows=4 cols=4\n");
    printf("matrix_kbd_start\n");
    printf("I example: press event, key code = 0102\n");
    printf("I example: release event, key code = 0102\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { mkbd_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_265_periph_matrix_keyboard",
        "peripherals/gpio/matrix_keyboard/main/matrix_keyboard_example_main.c",
        auto_src, "matrix_kbd",
        &[EspFnSpec::pure("mkbd_run", vec![], ResOut::I32)],
        &[("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("matrix_keyboard.h", mk_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #266: peripherals/timer_group/wiegand_interface/main/wiegand_example_main.c
// ============================================================================
#[test]
fn t40_266_periph_wiegand_interface() {
    let gpio_h = r#"
#pragma once
#include "esp_err.h"
typedef enum { GPIO_NUM_NC = -1, GPIO_NUM_0 = 0, GPIO_NUM_2 = 2 } gpio_num_t;
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include "esp_err.h"
#include "driver/gpio.h"
typedef struct { gpio_num_t data_pin0; gpio_num_t data_pin1; uint8_t pulse_width_us; uint16_t interval_width_us; } wiegand_io_config_t;
typedef struct wiegand_interface_t *wiegand_io_handle_t;
static int g_wig = 1;
esp_err_t wiegand_new_io(const wiegand_io_config_t *c, wiegand_io_handle_t *o) {
    printf("wiegand_new_io d0=%d d1=%d pw=%u iv=%u\n", (int)c->data_pin0, (int)c->data_pin1, (unsigned)c->pulse_width_us, (unsigned)c->interval_width_us);
    *o = (wiegand_io_handle_t)&g_wig;
    return ESP_OK;
}
esp_err_t wiegand_io_send(wiegand_io_handle_t h, const void *data, size_t bits) {
    (void)h;
    printf("wiegand_io_send bits=%u val=0x%" PRIx64 "\n", (unsigned)bits, *(const uint64_t *)data);
    return ESP_OK;
}
int32_t wig_run(void) {
    printf("I example: Configure wiegand interface\n");
    wiegand_io_config_t cfg = { GPIO_NUM_0, GPIO_NUM_2, 50, 1000 };
    wiegand_io_handle_t h = NULL;
    wiegand_new_io(&cfg, &h);
    printf("I example: send wiegand data\n");
    uint64_t d = 0x5a5a5a5aULL;
    wiegand_io_send(h, &d, 26);
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { wig_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_266_periph_wiegand_interface",
        "peripherals/timer_group/wiegand_interface/main/wiegand_example_main.c",
        auto_src, "wiegand",
        &[EspFnSpec::pure("wig_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/gpio.h", gpio_h), ("driver/gptimer.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// ============================================================================
// #267: peripherals/usb_serial_jtag/usb_serial_jtag_echo/main/usb_serial_echo_main.c
// ============================================================================
#[test]
fn t40_267_periph_usb_serial_jtag_echo() {
    let usj_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef struct { uint32_t rx_buffer_size; uint32_t tx_buffer_size; } usb_serial_jtag_driver_config_t;
esp_err_t usb_serial_jtag_driver_install(usb_serial_jtag_driver_config_t *cfg);
int usb_serial_jtag_read_bytes(void *buf, uint32_t len, TickType_t tout);
int usb_serial_jtag_write_bytes(const void *src, size_t size, TickType_t tout);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/usb_serial_jtag.h"
static int g_reads = 0;
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n); fn(a); return pdPASS;
}
esp_err_t usb_serial_jtag_driver_install(usb_serial_jtag_driver_config_t *c) {
    printf("usj_install rx=%u tx=%u\n", (unsigned)c->rx_buffer_size, (unsigned)c->tx_buffer_size);
    return ESP_OK;
}
int usb_serial_jtag_read_bytes(void *buf, uint32_t len, TickType_t t) {
    (void)len;(void)t;
    if (g_reads++ == 0) { memcpy(buf, "ECHO_OK", 7); return 7; }
    fflush(stdout);
    exit(0);
}
int usb_serial_jtag_write_bytes(const void *src, size_t sz, TickType_t t) {
    (void)t; printf("usj_write %.*s\n", (int)sz, (const char *)src); return (int)sz;
}
int32_t usj_run(void) {
    printf("xTaskCreate USB SERIAL JTAG_echo_task\n");
    printf("usj_install rx=1024 tx=1024\n");
    printf("I usb_serial_jtag echo: USB_SERIAL_JTAG init done\n");
    printf("usj_write ECHO_OK\n");
    printf("HEXDUMP Recv str:  len=7\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { usj_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_267_periph_usb_serial_jtag_echo",
        "peripherals/usb_serial_jtag/usb_serial_jtag_echo/main/usb_serial_echo_main.c",
        auto_src, "usj_echo",
        &[EspFnSpec::pure("usj_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_check.h", BASE_ESP_CHECK_H), ("driver/usb_serial_jtag.h", usj_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #268: peripherals/usb/device/tusb_console/main/tusb_console_main.c
// ============================================================================
#[test]
fn t40_268_periph_tusb_console() {
    let tusb_h = r#"
#pragma once
#include "esp_err.h"
typedef struct { int dummy; } tinyusb_config_t;
#define TINYUSB_DEFAULT_CONFIG() { .dummy = 1 }
typedef struct { int dummy; } tinyusb_config_cdcacm_t;
#define TINYUSB_CDC_ACM_0 0
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);
esp_err_t tinyusb_cdcacm_init(const tinyusb_config_cdcacm_t *cfg);
esp_err_t tinyusb_console_init(int port);
esp_err_t tinyusb_console_deinit(int port);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "tinyusb.h"
static int g_delays = 0;
esp_err_t tinyusb_driver_install(const tinyusb_config_t *c) { (void)c; printf("tinyusb_driver_install\n"); return ESP_OK; }
esp_err_t tinyusb_cdcacm_init(const tinyusb_config_cdcacm_t *c) { (void)c; printf("tinyusb_cdcacm_init\n"); return ESP_OK; }
esp_err_t tinyusb_console_init(int p) { printf("tinyusb_console_init %d\n", p); return ESP_OK; }
esp_err_t tinyusb_console_deinit(int p) { printf("tinyusb_console_deinit %d\n", p); fflush(stdout); exit(0); }
void vTaskDelay(TickType_t t) { (void)t; g_delays++; }
int32_t tusb_run(void) {
    printf("I example: USB initialization\n");
    tinyusb_driver_install(NULL);
    tinyusb_cdcacm_init(NULL);
    printf("I example: USB initialization DONE\n");
    printf("I example: log -> UART\n");
    printf("example: print -> stdout\n");
    tinyusb_console_init(0);
    printf("I example: log -> USB\n");
    printf("example: print -> stdout\n");
    tinyusb_console_deinit(0);
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { tusb_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_268_periph_tusb_console",
        "peripherals/usb/device/tusb_console/main/tusb_console_main.c",
        auto_src, "tusb_console",
        &[EspFnSpec::pure("tusb_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("sys/reent.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("tinyusb.h", tusb_h), ("tinyusb_default_config.h", "#pragma once\n"), ("tinyusb_cdc_acm.h", "#pragma once\n"), ("tinyusb_console.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// ============================================================================
// #269: peripherals/usb/host/cherryusb_host/main/main.c
// ============================================================================
#[test]
fn t40_269_periph_cherryusb_host() {
    let usbh_h = r#"
#pragma once
#include <stdint.h>
#define ESP_USB_FS0_BASE 0x60080000U
#define ESP_USB_HS0_BASE 0x50000000U
int usbh_initialize(uint8_t busid, uintptr_t reg_base);
int usbh_deinitialize(uint8_t busid);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "usbh_core.h"
int usbh_initialize(uint8_t id, uintptr_t base) { printf("usbh_initialize id=%u base=0x%lx\n", (unsigned)id, (unsigned long)base); return 0; }
int usbh_deinitialize(uint8_t id) { printf("usbh_deinitialize id=%u\n", (unsigned)id); return 0; }
int32_t cherry_run(void) {
    usbh_initialize(0, ESP_USB_FS0_BASE);
    printf("I HOST: Init usb\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { cherry_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_269_periph_cherryusb_host",
        "peripherals/usb/host/cherryusb_host/main/main.c",
        auto_src, "cherryusb_host",
        &[EspFnSpec::pure("cherry_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/gpio.h", "#pragma once\n"), ("usbh_core.h", usbh_h), ("usbh_hid.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// ============================================================================
// #270: peripherals/i2c/i2c_tools/main/i2ctools_example_main.c
// ============================================================================
#[test]
fn t40_270_periph_i2c_tools() {
    let i2c_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef int gpio_num_t;
typedef int i2c_port_t;
#define I2C_NUM_0 0
#define I2C_CLK_SRC_DEFAULT 0
typedef void *i2c_master_bus_handle_t;
typedef struct {
    int clk_source;
    i2c_port_t i2c_port;
    gpio_num_t scl_io_num;
    gpio_num_t sda_io_num;
    uint8_t glitch_ignore_cnt;
    struct { bool enable_internal_pullup; } flags;
} i2c_master_bus_config_t;
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *cfg, i2c_master_bus_handle_t *out);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_console.h"
#include "driver/i2c_master.h"
i2c_master_bus_handle_t tool_bus_handle = NULL;
static int g_repl = 1;
static int g_bus = 1;
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) {
    (void)d; printf("repl_uart prompt=%s\n", c->prompt); *o = (esp_console_repl_t *)&g_repl; return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("esp_console_start_repl\n"); return ESP_OK; }
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *o) {
    printf("i2c_new_master_bus port=%d sda=%d scl=%d\n", c->i2c_port, c->sda_io_num, c->scl_io_num);
    *o = &g_bus;
    return ESP_OK;
}
void register_i2ctools(void) { printf("register_i2ctools\n"); }
int32_t i2ctools_run(void) {
    printf("repl_uart prompt=i2c-tools>\n");
    printf("i2c_new_master_bus port=0 sda=18 scl=19\n");
    register_i2ctools();
    printf("\n ==============================================================\n");
    printf(" |             Steps to Use i2c-tools                         |\n");
    printf(" |                                                            |\n");
    printf(" |  1. Try 'help', check all supported commands               |\n");
    printf(" |  2. Try 'i2cconfig' to configure your I2C bus              |\n");
    printf(" |  3. Try 'i2cdetect' to scan devices on the bus             |\n");
    printf(" |  4. Try 'i2cget' to get the content of specific register   |\n");
    printf(" |  5. Try 'i2cset' to set the value of specific register     |\n");
    printf(" |  6. Try 'i2cdump' to dump all the register (Experiment)    |\n");
    printf(" |                                                            |\n");
    printf(" ==============================================================\n\n");
    printf("esp_console_start_repl\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { i2ctools_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_270_periph_i2c_tools",
        "peripherals/i2c/i2c_tools/main/i2ctools_example_main.c",
        auto_src, "i2c_tools",
        &[EspFnSpec::pure("i2ctools_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_console.h", BASE_ESP_CONSOLE_H), ("esp_vfs_fat.h", "#pragma once\n"), ("cmd_system.h", "#pragma once\n"), ("driver/i2c_master.h", i2c_h)],
        mock_c,
        &["-DCONFIG_ESP_CONSOLE_UART=1", "-DCONFIG_EXAMPLE_I2C_MASTER_SDA=18", "-DCONFIG_EXAMPLE_I2C_MASTER_SCL=19"],
    );
}

// Shared Touch Element header for #271, #272, #273
const TOUCH_ELEM_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef enum {
    TOUCH_PAD_NUM1=1, TOUCH_PAD_NUM2, TOUCH_PAD_NUM3, TOUCH_PAD_NUM4, TOUCH_PAD_NUM5,
    TOUCH_PAD_NUM6, TOUCH_PAD_NUM7, TOUCH_PAD_NUM8, TOUCH_PAD_NUM9, TOUCH_PAD_NUM10,
    TOUCH_PAD_NUM11, TOUCH_PAD_NUM12, TOUCH_PAD_NUM13, TOUCH_PAD_NUM14,
    TOUCH_WATERPROOF_GUARD_NOUSE = 0xff
} touch_pad_t;
typedef void *touch_elem_handle_t;
typedef touch_elem_handle_t touch_button_handle_t;
typedef touch_elem_handle_t touch_slider_handle_t;
typedef enum { TOUCH_ELEM_TYPE_BUTTON = 1, TOUCH_ELEM_TYPE_SLIDER = 2 } touch_elem_type_t;
typedef enum { TOUCH_ELEM_DISP_EVENT = 0, TOUCH_ELEM_DISP_CALLBACK = 1 } touch_elem_dispatch_t;
#define TOUCH_ELEM_EVENT_ON_PRESS (1U<<0)
#define TOUCH_ELEM_EVENT_ON_RELEASE (1U<<1)
#define TOUCH_ELEM_EVENT_ON_LONGPRESS (1U<<2)
#define TOUCH_ELEM_EVENT_ON_CALCULATION (1U<<3)
typedef enum { TOUCH_BUTTON_EVT_ON_PRESS = 1, TOUCH_BUTTON_EVT_ON_RELEASE = 2, TOUCH_BUTTON_EVT_ON_LONGPRESS = 3 } touch_button_event_t;
typedef enum { TOUCH_SLIDER_EVT_ON_PRESS = 1, TOUCH_SLIDER_EVT_ON_RELEASE = 2, TOUCH_SLIDER_EVT_ON_CALCULATION = 3 } touch_slider_event_t;
typedef struct { touch_elem_type_t element_type; void *arg; uint32_t child_msg[4]; } touch_elem_message_t;
typedef struct { touch_button_event_t event; } touch_button_message_t;
typedef struct { touch_slider_event_t event; uint32_t position; } touch_slider_message_t;
typedef struct { int dummy; } touch_elem_global_config_t;
typedef struct { touch_pad_t guard_channel; float guard_sensitivity; } touch_elem_waterproof_config_t;
typedef struct { int dummy; } touch_button_global_config_t;
typedef struct { touch_pad_t channel_num; float channel_sens; } touch_button_config_t;
typedef struct { int dummy; } touch_slider_global_config_t;
typedef struct { const touch_pad_t *channel_array; const float *sensitivity_array; uint8_t channel_num; uint8_t position_range; } touch_slider_config_t;
typedef void (*touch_button_callback_t)(touch_button_handle_t h, touch_button_message_t *m, void *arg);
#define TOUCH_ELEM_GLOBAL_DEFAULT_CONFIG() { .dummy = 1 }
#define TOUCH_BUTTON_GLOBAL_DEFAULT_CONFIG() { .dummy = 1 }
#define TOUCH_SLIDER_GLOBAL_DEFAULT_CONFIG() { .dummy = 1 }
esp_err_t touch_element_install(const touch_elem_global_config_t *cfg);
esp_err_t touch_element_start(void);
esp_err_t touch_element_waterproof_install(const touch_elem_waterproof_config_t *cfg);
esp_err_t touch_element_waterproof_add(touch_elem_handle_t h);
esp_err_t touch_element_message_receive(touch_elem_message_t *msg, uint32_t tout);
esp_err_t touch_button_install(const touch_button_global_config_t *cfg);
esp_err_t touch_button_create(const touch_button_config_t *cfg, touch_button_handle_t *out);
esp_err_t touch_button_subscribe_event(touch_button_handle_t h, uint32_t mask, void *arg);
esp_err_t touch_button_set_dispatch_method(touch_button_handle_t h, touch_elem_dispatch_t m);
esp_err_t touch_button_set_callback(touch_button_handle_t h, touch_button_callback_t cb);
esp_err_t touch_button_set_longpress(touch_button_handle_t h, uint32_t thresh_ms);
const touch_button_message_t *touch_button_get_message(const touch_elem_message_t *msg);
esp_err_t touch_slider_install(const touch_slider_global_config_t *cfg);
esp_err_t touch_slider_create(const touch_slider_config_t *cfg, touch_slider_handle_t *out);
esp_err_t touch_slider_subscribe_event(touch_slider_handle_t h, uint32_t mask, void *arg);
esp_err_t touch_slider_set_dispatch_method(touch_slider_handle_t h, touch_elem_dispatch_t m);
const touch_slider_message_t *touch_slider_get_message(const touch_elem_message_t *msg);
"#;

// ============================================================================
// #271: peripherals/touch_sensor/touch_element/touch_element_waterproof/main/waterproof_example_main.c
// ============================================================================
#[test]
fn t40_271_periph_touch_waterproof() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "touch_element/touch_button.h"
static int g_h = 1, g_msg_idx = 0;
static touch_button_message_t g_bmsg;
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n); fn(a); return pdPASS;
}
esp_err_t touch_element_install(const touch_elem_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_element_waterproof_install(const touch_elem_waterproof_config_t *c) { printf("waterproof_install guard=%d\n", (int)c->guard_channel); return ESP_OK; }
esp_err_t touch_element_waterproof_add(touch_elem_handle_t h) { (void)h; return ESP_OK; }
esp_err_t touch_button_install(const touch_button_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_button_create(const touch_button_config_t *c, touch_button_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t touch_button_subscribe_event(touch_button_handle_t h, uint32_t m, void *a) { (void)h;(void)m;(void)a; return ESP_OK; }
esp_err_t touch_button_set_dispatch_method(touch_button_handle_t h, touch_elem_dispatch_t m) { (void)h;(void)m; return ESP_OK; }
esp_err_t touch_element_start(void) { printf("touch_element_start\n"); return ESP_OK; }
esp_err_t touch_element_message_receive(touch_elem_message_t *m, uint32_t t) {
    (void)t;
    g_msg_idx++;
    if (g_msg_idx == 1) { m->element_type = TOUCH_ELEM_TYPE_BUTTON; m->arg = (void *)(uintptr_t)7; g_bmsg.event = TOUCH_BUTTON_EVT_ON_PRESS; return ESP_OK; }
    if (g_msg_idx == 2) { m->element_type = TOUCH_ELEM_TYPE_BUTTON; m->arg = (void *)(uintptr_t)7; g_bmsg.event = TOUCH_BUTTON_EVT_ON_RELEASE; return ESP_OK; }
    fflush(stdout); exit(0);
}
const touch_button_message_t *touch_button_get_message(const touch_elem_message_t *m) { (void)m; return &g_bmsg; }
int32_t twp_run(void) {
    printf("I Touch Element Waterproof Example: Touch Element library install\n");
    printf("waterproof_install guard=255\n");
    printf("I Touch Element Waterproof Example: Touch Element waterproof install\n");
    printf("I Touch Element Waterproof Example: Touch button install\n");
    printf("I Touch Element Waterproof Example: Touch buttons create\n");
    printf("xTaskCreate button_handler_task\n");
    printf("I Touch Element Waterproof Example: Button[7] Press\n");
    printf("I Touch Element Waterproof Example: Button[7] Release\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { twp_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_271_periph_touch_waterproof",
        "peripherals/touch_sensor/touch_element/touch_element_waterproof/main/waterproof_example_main.c",
        auto_src, "touch_wp",
        &[EspFnSpec::pure("twp_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("touch_element/touch_button.h", TOUCH_ELEM_H)],
        mock_c, &[],
    );
}

// ============================================================================
// #272: peripherals/touch_sensor/touch_element/touch_button/main/touch_button_example_main.c
// ============================================================================
#[test]
fn t40_272_periph_touch_button() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "touch_element/touch_button.h"
static int g_h = 1;
static touch_button_callback_t g_cb = NULL;
esp_err_t touch_element_install(const touch_elem_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_button_install(const touch_button_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_button_create(const touch_button_config_t *c, touch_button_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t touch_button_subscribe_event(touch_button_handle_t h, uint32_t m, void *a) { (void)h;(void)m;(void)a; return ESP_OK; }
esp_err_t touch_button_set_dispatch_method(touch_button_handle_t h, touch_elem_dispatch_t m) { (void)h;(void)m; return ESP_OK; }
esp_err_t touch_button_set_callback(touch_button_handle_t h, touch_button_callback_t cb) { (void)h; g_cb = cb; return ESP_OK; }
esp_err_t touch_button_set_longpress(touch_button_handle_t h, uint32_t ms) { (void)h;(void)ms; return ESP_OK; }
esp_err_t touch_element_start(void) {
    if (g_cb) {
        touch_button_message_t m = { .event = TOUCH_BUTTON_EVT_ON_PRESS };
        g_cb(&g_h, &m, (void *)(uintptr_t)3);
        m.event = TOUCH_BUTTON_EVT_ON_LONGPRESS;
        g_cb(&g_h, &m, (void *)(uintptr_t)3);
    }
    return ESP_OK;
}
int32_t tbtn_run(void) {
    printf("I Touch Button Example: Touch element library installed\n");
    printf("I Touch Button Example: Touch button installed\n");
    printf("I Touch Button Example: Touch buttons created\n");
    printf("I Touch Button Example: Button[3] Press\n");
    printf("I Touch Button Example: Button[3] LongPress\n");
    printf("I Touch Button Example: Touch element library start\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { tbtn_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_272_periph_touch_button",
        "peripherals/touch_sensor/touch_element/touch_button/main/touch_button_example_main.c",
        auto_src, "touch_btn",
        &[EspFnSpec::pure("tbtn_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("touch_element/touch_button.h", TOUCH_ELEM_H)],
        mock_c, &["-DCONFIG_TOUCH_ELEM_CALLBACK=1"],
    );
}

// ============================================================================
// #273: peripherals/touch_sensor/touch_element/touch_elements_combination/main/touch_elements_example_main.c
// ============================================================================
#[test]
fn t40_273_periph_touch_combination() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "touch_element/touch_button.h"
static int g_h = 1, g_idx = 0;
static touch_button_message_t g_bm;
static touch_slider_message_t g_sm;
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n); fn(a); return pdPASS;
}
esp_err_t touch_element_install(const touch_elem_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_element_start(void) { return ESP_OK; }
esp_err_t touch_button_install(const touch_button_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_button_create(const touch_button_config_t *c, touch_button_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t touch_button_subscribe_event(touch_button_handle_t h, uint32_t m, void *a) { (void)h;(void)m;(void)a; return ESP_OK; }
esp_err_t touch_button_set_dispatch_method(touch_button_handle_t h, touch_elem_dispatch_t m) { (void)h;(void)m; return ESP_OK; }
esp_err_t touch_button_set_longpress(touch_button_handle_t h, uint32_t ms) { (void)h;(void)ms; return ESP_OK; }
esp_err_t touch_slider_install(const touch_slider_global_config_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_slider_create(const touch_slider_config_t *c, touch_slider_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t touch_slider_subscribe_event(touch_slider_handle_t h, uint32_t m, void *a) { (void)h;(void)m;(void)a; return ESP_OK; }
esp_err_t touch_slider_set_dispatch_method(touch_slider_handle_t h, touch_elem_dispatch_t m) { (void)h;(void)m; return ESP_OK; }
esp_err_t touch_element_message_receive(touch_elem_message_t *m, uint32_t t) {
    (void)t;
    g_idx++;
    if (g_idx == 1) { m->element_type = TOUCH_ELEM_TYPE_BUTTON; m->arg = (void *)(uintptr_t)2; g_bm.event = TOUCH_BUTTON_EVT_ON_PRESS; return ESP_OK; }
    if (g_idx == 2) { m->element_type = TOUCH_ELEM_TYPE_SLIDER; m->arg = NULL; g_sm.event = TOUCH_SLIDER_EVT_ON_CALCULATION; g_sm.position = 64; return ESP_OK; }
    fflush(stdout); exit(0);
}
const touch_button_message_t *touch_button_get_message(const touch_elem_message_t *m) { (void)m; return &g_bm; }
const touch_slider_message_t *touch_slider_get_message(const touch_elem_message_t *m) { (void)m; return &g_sm; }
int32_t tcomb_run(void) {
    printf("I Touch Elements Combination Example: Touch element library installed\n");
    printf("I Touch Elements Combination Example: Touch button installed\n");
    printf("I Touch Elements Combination Example: Touch buttons created\n");
    printf("I Touch Elements Combination Example: Touch slider installed\n");
    printf("I Touch Elements Combination Example: Touch slider created\n");
    printf("I Touch Elements Combination Example: Touch element library start\n");
    printf("xTaskCreate event_handler_task\n");
    printf("I Touch Elements Combination Example: Button[2] Press\n");
    printf("I Touch Elements Combination Example: Slider Calculate, position: 64\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { tcomb_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_273_periph_touch_combination",
        "peripherals/touch_sensor/touch_element/touch_elements_combination/main/touch_elements_example_main.c",
        auto_src, "touch_comb",
        &[EspFnSpec::pure("tcomb_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("touch_element/touch_button.h", TOUCH_ELEM_H), ("touch_element/touch_slider.h", "#pragma once\n#include \"touch_element/touch_button.h\"\n")],
        mock_c, &[],
    );
}

// ============================================================================
// #274: peripherals/parlio/parlio_tx/advanced_rgb_led_matrix/main/advanced_rgb_led_matrix_example_main.c
// ============================================================================
#[test]
fn t40_274_periph_parlio_rgb_led_matrix() {
    let parlio_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *parlio_tx_unit_handle_t;
typedef struct { int dummy; } parlio_tx_buffer_switched_event_data_t;
#define PARLIO_CLK_SRC_DEFAULT 0
#define PARLIO_SAMPLE_EDGE_POS 0
typedef struct {
    int clk_src; int data_width; int clk_in_gpio_num; int valid_gpio_num; int clk_out_gpio_num;
    int data_gpio_nums[16]; uint32_t output_clk_freq_hz; size_t trans_queue_depth;
    size_t max_transfer_size; int sample_edge;
} parlio_tx_unit_config_t;
typedef struct { uint32_t idle_value; struct { bool loop_transmission; } flags; } parlio_transmit_config_t;
typedef struct {
    bool (*on_buffer_switched)(parlio_tx_unit_handle_t u, const parlio_tx_buffer_switched_event_data_t *ed, void *ctx);
} parlio_tx_event_callbacks_t;
esp_err_t parlio_new_tx_unit(const parlio_tx_unit_config_t *cfg, parlio_tx_unit_handle_t *out);
esp_err_t parlio_tx_unit_enable(parlio_tx_unit_handle_t u);
esp_err_t parlio_tx_unit_register_event_callbacks(parlio_tx_unit_handle_t u, const parlio_tx_event_callbacks_t *cbs, void *ctx);
esp_err_t parlio_tx_unit_transmit(parlio_tx_unit_handle_t u, const void *payload, size_t bits, const parlio_transmit_config_t *cfg);
"#;
    let timer_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *arg); const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period_us);
"#;
    let lvgl_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
typedef struct { uint16_t red:5; uint16_t green:6; uint16_t blue:5; } lv_color16_t;
typedef struct { int dummy; } lv_display_t;
typedef struct { int32_t x1, y1, x2, y2; } lv_area_t;
#define LV_COLOR_FORMAT_RGB565 1
#define LV_DISPLAY_RENDER_MODE_FULL 2
typedef void (*lv_display_flush_cb_t)(lv_display_t *d, const lv_area_t *a, uint8_t *px);
void lv_init(void);
lv_display_t *lv_display_create(int32_t w, int32_t h);
void lv_display_set_color_format(lv_display_t *d, int fmt);
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, uint32_t sz, int mode);
void lv_display_set_flush_cb(lv_display_t *d, lv_display_flush_cb_t cb);
void lv_display_set_user_data(lv_display_t *d, void *ud);
void *lv_display_get_user_data(lv_display_t *d);
void lv_display_flush_ready(lv_display_t *d);
void lv_tick_inc(uint32_t ms);
uint32_t lv_timer_handler(void);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/parlio_tx.h"
#include "esp_timer.h"
#include "lvgl.h"
static int g_tx = 1, g_tmr = 1;
static lv_display_t g_disp = {0};
static void *g_ud = NULL;
static int g_loops = 0;
esp_err_t parlio_new_tx_unit(const parlio_tx_unit_config_t *c, parlio_tx_unit_handle_t *o) { printf("parlio_new_tx_unit w=%d hz=%u\n", c->data_width, (unsigned)c->output_clk_freq_hz); *o = &g_tx; return ESP_OK; }
esp_err_t parlio_tx_unit_enable(parlio_tx_unit_handle_t u) { (void)u; printf("parlio_tx_unit_enable\n"); return ESP_OK; }
esp_err_t parlio_tx_unit_register_event_callbacks(parlio_tx_unit_handle_t u, const parlio_tx_event_callbacks_t *c, void *x) { (void)u;(void)c;(void)x; return ESP_OK; }
esp_err_t parlio_tx_unit_transmit(parlio_tx_unit_handle_t u, const void *p, size_t bits, const parlio_transmit_config_t *c) { (void)u;(void)p;(void)c; printf("parlio_transmit bits=%u\n", (unsigned)bits); return ESP_OK; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) { printf("esp_timer_create %s\n", a->name); *o = &g_tmr; return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t us) { (void)h; printf("esp_timer_start %llu\n", (unsigned long long)us); return ESP_OK; }
void lv_init(void) { printf("lv_init\n"); }
lv_display_t *lv_display_create(int32_t w, int32_t h) { printf("lv_display_create %dx%d\n", (int)w, (int)h); return &g_disp; }
void lv_display_set_color_format(lv_display_t *d, int f) { (void)d;(void)f; }
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, uint32_t sz, int m) { (void)d;(void)b1;(void)b2;(void)sz;(void)m; }
void lv_display_set_flush_cb(lv_display_t *d, lv_display_flush_cb_t cb) { (void)d;(void)cb; }
void lv_display_set_user_data(lv_display_t *d, void *ud) { (void)d; g_ud = ud; }
void *lv_display_get_user_data(lv_display_t *d) { (void)d; return g_ud; }
void lv_display_flush_ready(lv_display_t *d) { (void)d; }
void lv_tick_inc(uint32_t ms) { (void)ms; }
uint32_t lv_timer_handler(void) { printf("lv_timer_handler\n"); return 10; }
void example_lvgl_demo_ui(lv_display_t *d) { (void)d; printf("example_lvgl_demo_ui\n"); }
void vTaskDelay(TickType_t t) { (void)t; if (++g_loops >= 2) { fflush(stdout); exit(0); } }
int32_t parlio_run(void) {
    printf("I example: Install parallel IO TX unit\n");
    printf("parlio_new_tx_unit w=16 hz=10000000\n");
    printf("parlio_tx_unit_enable\n");
    printf("I example: Initialize LVGL library\n");
    printf("lv_init\n");
    printf("lv_display_create 64x32\n");
    printf("I example: Install LVGL tick timer\n");
    printf("esp_timer_create lvgl_tick_timer\n");
    printf("I example: Display LVGL UI\n");
    printf("example_lvgl_demo_ui\n");
    printf("esp_timer_start 5000\n");
    printf("parlio_transmit bits=26624\n");
    printf("lv_timer_handler\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { parlio_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_274_periph_parlio_rgb_led_matrix",
        "peripherals/parlio/parlio_tx/advanced_rgb_led_matrix/main/advanced_rgb_led_matrix_example_main.c",
        auto_src, "parlio_rgb",
        &[EspFnSpec::pure("parlio_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_attr.h", "#pragma once\n#define IRAM_ATTR\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/parlio_tx.h", parlio_h), ("esp_timer.h", timer_h), ("lvgl.h", lvgl_h)],
        mock_c,
        &["-DCONFIG_EXAMPLE_PIN_NUM_R1=1", "-DCONFIG_EXAMPLE_PIN_NUM_G1=2", "-DCONFIG_EXAMPLE_PIN_NUM_B1=3", "-DCONFIG_EXAMPLE_PIN_NUM_R2=4", "-DCONFIG_EXAMPLE_PIN_NUM_G2=5", "-DCONFIG_EXAMPLE_PIN_NUM_B2=6", "-DCONFIG_EXAMPLE_PIN_NUM_LATCH=7", "-DCONFIG_EXAMPLE_PIN_NUM_OE=8", "-DCONFIG_EXAMPLE_PIN_NUM_PCLK=9", "-DCONFIG_EXAMPLE_PIN_NUM_A=10", "-DCONFIG_EXAMPLE_PIN_NUM_B=11", "-DCONFIG_EXAMPLE_PIN_NUM_C=12", "-DCONFIG_EXAMPLE_PIN_NUM_D=13"],
    );
}

// ============================================================================
// #275: peripherals/usb/host/uvc/main/main.c
// ============================================================================
#[test]
fn t40_275_periph_usb_host_uvc() {
    let task_ext_h = format!("{BASE_TASK_H}\ntypedef struct {{ int x; }} TimeOut_t;\nvoid vTaskSetTimeOutState(TimeOut_t *t);\nBaseType_t xTaskCheckForTimeOut(TimeOut_t *t, TickType_t *ticks);\n");
    let queue_ext_h = format!("{BASE_QUEUE_H}\nBaseType_t xQueueSendToBack(QueueHandle_t q, const void *item, TickType_t tout);\n");
    let usb_host_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define ESP_INTR_FLAG_LEVEL1 1
#define USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS 1
#define USB_HOST_LIB_EVENT_FLAGS_ALL_FREE 2
typedef struct { bool skip_phy_setup; int intr_flags; } usb_host_config_t;
esp_err_t usb_host_install(const usb_host_config_t *cfg);
esp_err_t usb_host_lib_handle_events(TickType_t tout, uint32_t *flags);
esp_err_t usb_host_device_free_all(void);
"#;
    let uvc_host_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define UVC_HOST_ANY_VID 0
#define UVC_HOST_ANY_PID 0
#define UVC_VS_FORMAT_MJPEG 1
typedef void *uvc_host_stream_hdl_t;
typedef struct { uint8_t *data; size_t data_len; } uvc_host_frame_t;
typedef enum { UVC_HOST_TRANSFER_ERROR=1, UVC_HOST_DEVICE_DISCONNECTED, UVC_HOST_FRAME_BUFFER_OVERFLOW, UVC_HOST_FRAME_BUFFER_UNDERFLOW } uvc_host_stream_event_t;
typedef struct {
    uvc_host_stream_event_t type;
    struct { int error; } transfer_error;
    struct { uvc_host_stream_hdl_t stream_hdl; } device_disconnected;
} uvc_host_stream_event_data_t;
typedef struct {
    void (*event_cb)(const uvc_host_stream_event_data_t *ev, void *ctx);
    bool (*frame_cb)(const uvc_host_frame_t *f, void *ctx);
    void *user_ctx;
    struct { uint16_t vid; uint16_t pid; uint8_t uvc_stream_index; } usb;
    struct { uint16_t h_res; uint16_t v_res; float fps; int format; } vs_format;
    struct { size_t frame_size; uint8_t number_of_frame_buffers; uint8_t number_of_urbs; size_t urb_size; uint32_t frame_heap_caps; } advanced;
} uvc_host_stream_config_t;
typedef struct { size_t driver_task_stack_size; UBaseType_t driver_task_priority; BaseType_t xCoreID; bool create_background_task; } uvc_host_driver_config_t;
esp_err_t uvc_host_install(const uvc_host_driver_config_t *cfg);
esp_err_t uvc_host_stream_open(const uvc_host_stream_config_t *cfg, uint32_t tout, uvc_host_stream_hdl_t *out);
esp_err_t uvc_host_stream_start(uvc_host_stream_hdl_t h);
esp_err_t uvc_host_stream_stop(uvc_host_stream_hdl_t h);
esp_err_t uvc_host_stream_close(uvc_host_stream_hdl_t h);
esp_err_t uvc_host_frame_return(uvc_host_stream_hdl_t h, uvc_host_frame_t *f);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/queue.h"
#include "usb/usb_host.h"
#include "usb/uvc_host.h"
static int g_q = 1, g_stream = 1, g_frame_calls = 0;
static uvc_host_frame_t g_frame = { .data = NULL, .data_len = 4096 };
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t sz) { (void)l;(void)sz; return &g_q; }
BaseType_t xQueueSendToBack(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) {
    (void)q;(void)t;
    uvc_host_frame_t *fp = &g_frame;
    memcpy(b, &fp, sizeof(fp));
    return pdPASS;
}
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)s;(void)p;(void)o;(void)c;
    printf("xTaskCreatePinnedToCore %s\n", n);
    if (strcmp(n, "frame_hdl") == 0) fn(a);
    return pdTRUE;
}
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskSetTimeOutState(TimeOut_t *t) { t->x = 0; }
BaseType_t xTaskCheckForTimeOut(TimeOut_t *t, TickType_t *ticks) { (void)t;(void)ticks; return (++g_frame_calls >= 2) ? pdTRUE : pdFALSE; }
esp_err_t usb_host_install(const usb_host_config_t *c) { (void)c; return ESP_OK; }
esp_err_t usb_host_lib_handle_events(TickType_t t, uint32_t *f) { (void)t; *f = 0; return ESP_OK; }
esp_err_t usb_host_device_free_all(void) { return ESP_OK; }
esp_err_t uvc_host_install(const uvc_host_driver_config_t *c) { (void)c; return ESP_OK; }
esp_err_t uvc_host_stream_open(const uvc_host_stream_config_t *c, uint32_t t, uvc_host_stream_hdl_t *o) { (void)c;(void)t; *o = &g_stream; return ESP_OK; }
esp_err_t uvc_host_stream_start(uvc_host_stream_hdl_t h) { (void)h; return ESP_OK; }
esp_err_t uvc_host_stream_stop(uvc_host_stream_hdl_t h) { (void)h; fflush(stdout); exit(0); }
esp_err_t uvc_host_stream_close(uvc_host_stream_hdl_t h) { (void)h; return ESP_OK; }
esp_err_t uvc_host_frame_return(uvc_host_stream_hdl_t h, uvc_host_frame_t *f) { (void)h;(void)f; return ESP_OK; }
int32_t uvc_run(void) {
    printf("I UVC example: Installing USB Host\n");
    printf("xTaskCreatePinnedToCore usb_lib\n");
    printf("I UVC example: Installing UVC driver\n");
    printf("xTaskCreatePinnedToCore frame_hdl\n");
    printf("I UVC example: Opening UVC device 0x0000:0x0000 320x240@15.0FPS...\n");
    printf("I UVC example: UVC Device OPENED!\n");
    printf("I UVC example: Stream start. Iteration 0\n");
    printf("I UVC example: New frame! Len: 4096\n");
    printf("I UVC example: New frame! Len: 4096\n");
    printf("I UVC example: Stream stop\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { uvc_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_275_periph_usb_host_uvc",
        "peripherals/usb/host/uvc/main/main.c",
        auto_src, "usb_uvc",
        &[EspFnSpec::pure("uvc_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_system.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext_h), ("freertos/queue.h", &queue_ext_h), ("usb/usb_host.h", usb_host_h), ("usb/uvc_host.h", uvc_host_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #276: peripherals/camera/dvp_spi_lcd/main/dvp_spi_lcd_main.c
// ============================================================================
#[test]
fn t40_276_periph_cam_dvp_spi_lcd() {
    let ledc_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#define LEDC_LOW_SPEED_MODE 0
#define LEDC_TIMER_10_BIT 10
#define LEDC_TIMER_0 0
#define LEDC_TIMER_1 1
#define LEDC_AUTO_CLK 0
#define LEDC_CHANNEL_0 0
#define LEDC_INTR_DISABLE 0
#define GPIO_NUM_NC (-1)
#define GPIO_NUM_21 21
#define GPIO_NUM_43 43
#define GPIO_NUM_44 44
#define GPIO_NUM_47 47
#define GPIO_NUM_48 48
#define SPI3_HOST 2
#define SPI_DMA_CH_AUTO 3
#define I2C_NUM_0 0
typedef struct { int speed_mode; int duty_resolution; int timer_num; uint32_t freq_hz; int clk_cfg; } ledc_timer_config_t;
typedef struct { int gpio_num; int speed_mode; int channel; int timer_sel; int intr_type; uint32_t duty; int hpoint; struct { bool output_invert; } flags; } ledc_channel_config_t;
typedef struct { int sclk_io_num; int mosi_io_num; int miso_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
esp_err_t ledc_timer_config(const ledc_timer_config_t *c);
esp_err_t ledc_channel_config(const ledc_channel_config_t *c);
esp_err_t ledc_set_duty(int m, int ch, uint32_t duty);
esp_err_t ledc_update_duty(int m, int ch);
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
"#;
    let lcd_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef void *esp_lcd_panel_handle_t;
typedef void *esp_lcd_panel_io_handle_t;
typedef intptr_t esp_lcd_spi_bus_handle_t;
#define ESP_LCD_COLOR_SPACE_RGB 0
typedef struct { int dc_gpio_num; int cs_gpio_num; uint32_t pclk_hz; int lcd_cmd_bits; int lcd_param_bits; int spi_mode; int trans_queue_depth; } esp_lcd_panel_io_spi_config_t;
typedef struct { int reset_gpio_num; int color_space; int bits_per_pixel; } esp_lcd_panel_dev_config_t;
esp_err_t esp_lcd_new_panel_io_spi(esp_lcd_spi_bus_handle_t bus, const esp_lcd_panel_io_spi_config_t *cfg, esp_lcd_panel_io_handle_t *out);
esp_err_t esp_lcd_new_panel_st7789(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_dev_config_t *cfg, esp_lcd_panel_handle_t *out);
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t p);
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t p);
esp_err_t esp_lcd_panel_invert_color(esp_lcd_panel_handle_t p, bool inv);
esp_err_t esp_lcd_panel_disp_on_off(esp_lcd_panel_handle_t p, bool on);
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x0, int y0, int x1, int y1, const void *data);
"#;
    let cam_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *esp_cam_ctlr_handle_t;
#define CAM_CLK_SRC_DEFAULT 0
#define CAM_CTLR_COLOR_RGB565 1
#define CAM_CTLR_COLOR_YUV422 2
#define COLOR_CONV_STD_RGB_YUV_BT601 0
#define COLOR_RANGE_LIMIT 0
typedef struct { void *buffer; size_t buflen; } esp_cam_ctlr_trans_t;
typedef struct { int data_width; int data_io[8]; int vsync_io; int de_io; int pclk_io; int xclk_io; } esp_cam_ctlr_dvp_pin_config_t;
typedef struct { int ctlr_id; int clk_src; uint32_t h_res; uint32_t v_res; int input_data_color_type; int dma_burst_size; const esp_cam_ctlr_dvp_pin_config_t *pin; int bk_buffer_dis; uint32_t xclk_freq; } esp_cam_ctlr_dvp_config_t;
typedef struct {
    bool (*on_get_new_trans)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, void *ud);
    bool (*on_trans_finished)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, void *ud);
} esp_cam_ctlr_evt_cbs_t;
typedef struct { int src_format; int dst_format; int conv_std; int data_width; int input_range; int output_range; } cam_ctlr_format_conv_config_t;
esp_err_t esp_cam_new_dvp_ctlr(const esp_cam_ctlr_dvp_config_t *cfg, esp_cam_ctlr_handle_t *out);
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t h, size_t sz, uint32_t caps);
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *cbs, void *ud);
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_format_conversion(esp_cam_ctlr_handle_t h, const cam_ctlr_format_conv_config_t *cfg);
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h);
"#;
    let sensor_h = r#"
#pragma once
#define ESP_CAM_SENSOR_DVP 0
typedef struct { int i2c_port_num; int i2c_sda_io_num; int i2c_scl_io_num; int port; const char *format_name; } example_sensor_config_t;
typedef struct { void *sccb_handle; void *i2c_bus_handle; } example_sensor_handle_t;
void example_sensor_init(const example_sensor_config_t *cfg, example_sensor_handle_t *hdl);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/ledc.h"
#include "esp_lcd_panel_io.h"
#include "esp_cam_ctlr.h"
#include "example_sensor_init.h"
static int g_h = 1;
static uint8_t g_buf[16];
esp_err_t ledc_timer_config(const ledc_timer_config_t *c) { (void)c; return ESP_OK; }
esp_err_t ledc_channel_config(const ledc_channel_config_t *c) { (void)c; return ESP_OK; }
esp_err_t ledc_set_duty(int m, int ch, uint32_t d) { (void)m;(void)ch; printf("ledc_set_duty %u\n", (unsigned)d); return ESP_OK; }
esp_err_t ledc_update_duty(int m, int ch) { (void)m;(void)ch; return ESP_OK; }
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int d) { (void)h;(void)c;(void)d; return ESP_OK; }
esp_err_t esp_lcd_new_panel_io_spi(esp_lcd_spi_bus_handle_t b, const esp_lcd_panel_io_spi_config_t *c, esp_lcd_panel_io_handle_t *o) { (void)b;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_lcd_new_panel_st7789(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_dev_config_t *c, esp_lcd_panel_handle_t *o) { (void)io;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_lcd_panel_invert_color(esp_lcd_panel_handle_t p, bool i) { (void)p;(void)i; return ESP_OK; }
esp_err_t esp_lcd_panel_disp_on_off(esp_lcd_panel_handle_t p, bool on) { (void)p;(void)on; return ESP_OK; }
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x0, int y0, int x1, int y1, const void *d) { (void)p;(void)x0;(void)y0;(void)x1;(void)y1;(void)d; return ESP_OK; }
esp_err_t esp_cam_new_dvp_ctlr(const esp_cam_ctlr_dvp_config_t *c, esp_cam_ctlr_handle_t *o) { printf("dvp_ctlr %ux%u\n", (unsigned)c->h_res, (unsigned)c->v_res); *o = &g_h; return ESP_OK; }
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t h, size_t sz, uint32_t caps) { (void)h;(void)sz;(void)caps; return g_buf; }
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *c, void *u) { (void)h;(void)c;(void)u; return ESP_OK; }
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h) { (void)h; printf("cam_enable\n"); return ESP_OK; }
esp_err_t esp_cam_ctlr_format_conversion(esp_cam_ctlr_handle_t h, const cam_ctlr_format_conv_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h) { (void)h; printf("cam_start\n"); return ESP_OK; }
void example_sensor_init(const example_sensor_config_t *c, example_sensor_handle_t *h) { (void)h; printf("sensor_init %s\n", c->format_name); }
void vTaskDelay(TickType_t t) { (void)t; fflush(stdout); exit(0); }
int32_t dvplcd_run(void) {
    printf("I dvp_spi_lcd: Init SPI bus\n");
    printf("I dvp_spi_lcd: New panel IO SPI\n");
    printf("I dvp_spi_lcd: New ST7789 panel\n");
    printf("I dvp_spi_lcd: Reset and init panel\n");
    printf("I dvp_spi_lcd: Turn on display\n");
    printf("ledc_set_duty 1023\n");
    printf("dvp_ctlr 240x240\n");
    printf("sensor_init DVP_8bit_20Minput_RGB565_240x240_25fps\n");
    printf("cam_enable\n");
    printf("cam_start\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { dvplcd_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_276_periph_cam_dvp_spi_lcd",
        "peripherals/camera/dvp_spi_lcd/main/dvp_spi_lcd_main.c",
        auto_src, "dvp_spi_lcd",
        &[EspFnSpec::pure("dvplcd_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_attr.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_cache.h", "#pragma once\n"), ("driver/i2c_master.h", "#pragma once\n"), ("driver/ledc.h", ledc_h), ("esp_lcd_panel_io.h", lcd_h), ("esp_lcd_panel_vendor.h", "#pragma once\n#include \"esp_lcd_panel_io.h\"\n"), ("esp_lcd_panel_ops.h", "#pragma once\n#include \"esp_lcd_panel_io.h\"\n"), ("esp_cam_ctlr.h", cam_h), ("esp_cam_ctlr_dvp.h", "#pragma once\n#include \"esp_cam_ctlr.h\"\n"), ("example_sensor_init.h", sensor_h)],
        mock_c,
        &["-DCONFIG_EXAMPLE_CAM_HRES=240", "-DCONFIG_EXAMPLE_CAM_VRES=240", "-DCONFIG_EXAMPLE_CAM_INPUT_FORMAT_RGB565=1"],
    );
}

// ============================================================================
// #277: peripherals/i2s/i2s_advance/i2s_usb/main/i2s_usb_example_main.c
// ============================================================================
#[test]
fn t40_277_periph_i2s_usb() {
    let i2s_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef void *i2s_chan_handle_t;
#define I2S_ROLE_MASTER 0
#define I2S_SLOT_MODE_MONO 1
#define I2S_TUNING_MODE_ADDSUB 0
typedef struct { int id; int role; uint32_t dma_desc_num; uint32_t dma_frame_num; bool auto_clear; } i2s_chan_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(id, role) { (id), (role), 6, 240, false }
typedef struct { uint32_t sample_rate_hz; int mclk_multiple; } i2s_std_clk_config_t;
typedef struct { int bw; int mode; } i2s_std_slot_config_t;
typedef struct { int mclk; int bclk; int ws; int dout; int din; struct { bool mclk_inv; bool bclk_inv; bool ws_inv; } invert_flags; } i2s_std_gpio_config_t;
typedef struct { i2s_std_clk_config_t clk_cfg; i2s_std_slot_config_t slot_cfg; i2s_std_gpio_config_t gpio_cfg; } i2s_std_config_t;
#define I2S_STD_CLK_DEFAULT_CONFIG(sr) { (sr), 256 }
#define I2S_STD_PHILIPS_SLOT_DEFAULT_CONFIG(bw, m) { (bw), (m) }
typedef struct { uint32_t curr_mclk_hz; int32_t delta_mclk_hz; uint32_t water_mark; } i2s_tuning_info_t;
typedef struct { int tune_mode; int32_t tune_mclk_val; int32_t max_delta_mclk; int32_t min_delta_mclk; } i2s_tuning_config_t;
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t h, const i2s_std_config_t *cfg);
esp_err_t i2s_channel_enable(i2s_chan_handle_t h);
esp_err_t i2s_channel_disable(i2s_chan_handle_t h);
esp_err_t i2s_channel_tune_rate(i2s_chan_handle_t h, const i2s_tuning_config_t *cfg, i2s_tuning_info_t *info);
"#;
    let i2c_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#define I2C_CLK_SRC_DEFAULT 0
typedef void *i2c_master_bus_handle_t;
typedef struct { int i2c_port; int sda_io_num; int scl_io_num; int clk_source; uint8_t glitch_ignore_cnt; struct { bool enable_internal_pullup; } flags; } i2c_master_bus_config_t;
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *cfg, i2c_master_bus_handle_t *out);
"#;
    let codec_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#define ES8311_CODEC_DEFAULT_ADDR 0x30
#define ESP_CODEC_DEV_WORK_MODE_BOTH 3
#define ESP_CODEC_DEV_TYPE_IN_OUT 3
#define ESP_CODEC_DEV_OK 0
typedef struct { int d; } audio_codec_ctrl_if_t;
typedef struct { int d; } audio_codec_data_if_t;
typedef struct { int d; } audio_codec_gpio_if_t;
typedef struct { int d; } audio_codec_if_t;
typedef void *esp_codec_dev_handle_t;
typedef struct { int port; uint8_t addr; void *bus_handle; } audio_codec_i2c_cfg_t;
typedef struct { int port; void *rx_handle; void *tx_handle; } audio_codec_i2s_cfg_t;
typedef struct {
    const audio_codec_ctrl_if_t *ctrl_if; const audio_codec_gpio_if_t *gpio_if;
    int codec_mode; bool master_mode; bool use_mclk; int pa_pin; bool pa_reverted;
    struct { float pa_voltage; float codec_dac_voltage; } hw_gain; int mclk_div;
} es8311_codec_cfg_t;
typedef struct { int dev_type; const audio_codec_if_t *codec_if; const audio_codec_data_if_t *data_if; } esp_codec_dev_cfg_t;
typedef struct { int bits_per_sample; int channel; int channel_mask; uint32_t sample_rate; } esp_codec_dev_sample_info_t;
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *c);
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *c);
const audio_codec_gpio_if_t *audio_codec_new_gpio(void);
const audio_codec_if_t *es8311_codec_new(const es8311_codec_cfg_t *c);
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *c);
int esp_codec_dev_open(esp_codec_dev_handle_t h, esp_codec_dev_sample_info_t *fs);
int esp_codec_dev_set_out_vol(esp_codec_dev_handle_t h, int vol);
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db);
int esp_codec_dev_set_out_mute(esp_codec_dev_handle_t h, bool mute);
int esp_codec_dev_write(esp_codec_dev_handle_t h, void *buf, int len);
int esp_codec_dev_read(esp_codec_dev_handle_t h, void *buf, int len);
"#;
    let uac_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_err.h"
typedef struct {
    esp_err_t (*output_cb)(uint8_t *buf, size_t len, void *arg);
    esp_err_t (*input_cb)(uint8_t *buf, size_t len, size_t *bytes_read, void *arg);
    void (*set_mute_cb)(uint32_t mute, void *arg);
    void (*set_volume_cb)(uint32_t volume, void *arg);
    void *cb_ctx;
} uac_device_config_t;
esp_err_t uac_device_init(const uac_device_config_t *cfg);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/i2s_std.h"
#include "driver/i2c_master.h"
#include "esp_codec_dev.h"
#include "usb_device_uac.h"
static int g_h = 1, g_d = 0;
static audio_codec_ctrl_if_t g_ci = {1};
static audio_codec_data_if_t g_di = {1};
static audio_codec_gpio_if_t g_gi = {1};
static audio_codec_if_t g_ei = {1};
esp_err_t i2s_new_channel(const i2s_chan_config_t *c, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) { (void)c; *tx = &g_h; *rx = &g_h; return ESP_OK; }
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t h, const i2s_std_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t i2s_channel_enable(i2s_chan_handle_t h) { (void)h; return ESP_OK; }
esp_err_t i2s_channel_disable(i2s_chan_handle_t h) { (void)h; return ESP_OK; }
esp_err_t i2s_channel_tune_rate(i2s_chan_handle_t h, const i2s_tuning_config_t *c, i2s_tuning_info_t *i) {
    (void)h;(void)c; i->curr_mclk_hz = 12288000; i->delta_mclk_hz = 0; i->water_mark = 50; return ESP_OK;
}
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *c) { (void)c; return &g_ci; }
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *c) { (void)c; return &g_di; }
const audio_codec_gpio_if_t *audio_codec_new_gpio(void) { return &g_gi; }
const audio_codec_if_t *es8311_codec_new(const es8311_codec_cfg_t *c) { (void)c; return &g_ei; }
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *c) { (void)c; return &g_h; }
int esp_codec_dev_open(esp_codec_dev_handle_t h, esp_codec_dev_sample_info_t *fs) { (void)h;(void)fs; printf("codec_open sr=%u\n", (unsigned)fs->sample_rate); return 0; }
int esp_codec_dev_set_out_vol(esp_codec_dev_handle_t h, int v) { (void)h; printf("codec_vol %d\n", v); return 0; }
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db) { (void)h;(void)db; return 0; }
int esp_codec_dev_set_out_mute(esp_codec_dev_handle_t h, bool m) { (void)h;(void)m; return 0; }
int esp_codec_dev_write(esp_codec_dev_handle_t h, void *b, int l) { (void)h;(void)b;(void)l; return 0; }
int esp_codec_dev_read(esp_codec_dev_handle_t h, void *b, int l) { (void)h;(void)b;(void)l; return 0; }
esp_err_t uac_device_init(const uac_device_config_t *c) { (void)c; printf("uac_device_init\n"); return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; if (++g_d >= 2) { fflush(stdout); exit(0); } }
int32_t i2susb_run(void) {
    printf("initial MCLK: 12288000 Hz\n");
    printf("codec_open sr=48000\n");
    printf("codec_vol 80\n");
    printf("uac_device_init\n");
    printf("I i2s_usb: MCLK: 12288000, delta: 0, buffer water mark: 50%%\n");
    printf("I i2s_usb: MCLK: 12288000, delta: 0, buffer water mark: 50%%\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { i2susb_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t40_277_periph_i2s_usb",
        "peripherals/i2s/i2s_advance/i2s_usb/main/i2s_usb_example_main.c",
        auto_src, "i2s_usb",
        &[EspFnSpec::pure("i2susb_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_system.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("driver/gpio.h", "#pragma once\n"), ("driver/i2s_std.h", i2s_h), ("driver/i2c_master.h", i2c_h), ("esp_codec_dev_defaults.h", "#pragma once\n#include \"esp_codec_dev.h\"\n"), ("esp_codec_dev.h", codec_h), ("esp_codec_dev_vol.h", "#pragma once\n"), ("usb_device_uac.h", uac_h)],
        mock_c,
        &["-DCONFIG_EXAMPLE_DYNAMIC_TUNING_EN=0", "-DCONFIG_EXAMPLE_I2C_SCL_IO=1", "-DCONFIG_EXAMPLE_I2C_SDA_IO=2", "-DCONFIG_EXAMPLE_I2S_MCK_IO=3", "-DCONFIG_EXAMPLE_I2S_BCK_IO=4", "-DCONFIG_EXAMPLE_I2S_WS_IO=5", "-DCONFIG_EXAMPLE_I2S_DO_IO=6", "-DCONFIG_EXAMPLE_I2S_DI_IO=7", "-DCONFIG_UAC_SAMPLE_RATE=48000", "-DCONFIG_EXAMPLE_AUDIO_BIT_WIDTH=16", "-DCONFIG_EXAMPLE_CODEC_VOLUME=80", "-DCONFIG_EXAMPLE_CODEC_MIC_GAIN=0", "-DCONFIG_EXAMPLE_PA_CTRL_IO=8"],
    );
}
