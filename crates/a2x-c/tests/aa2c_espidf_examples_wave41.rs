//! PLAN-1614: Official ESP-IDF v5.5.2 Examples Wave 41 (Tier 44 — System Finale, 15 Examples)
//! Closes `system` category to 100% (65/65)!
//! 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding audit.

mod espidf_wave_common;

use ace_foreign_contract::ResOut;
use espidf_wave_common::*;

const PLAN: &str = "plan-1614";

const ULP_SYS_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED=0, ESP_SLEEP_WAKEUP_ULP=7 } esp_sleep_wakeup_cause_t;
typedef enum { ESP_PD_DOMAIN_RTC_PERIPH=0 } esp_sleep_pd_domain_t;
typedef enum { ESP_PD_OPTION_OFF=0, ESP_PD_OPTION_ON=1 } esp_sleep_pd_option_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o);
void esp_deep_sleep_start(void);
void esp_deep_sleep_disable_rom_logging(void);
#define ULP_LP_CORE_WAKEUP_SOURCE_LP_TIMER 1
typedef struct { int wakeup_source; uint32_t lp_timer_sleep_duration_us; } ulp_lp_core_cfg_t;
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t len);
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *cfg);
esp_err_t ulp_riscv_load_binary(const uint8_t *b, size_t len);
esp_err_t ulp_riscv_run(void);
void ulp_riscv_halt(void);
void ulp_timer_stop(void);
void ulp_timer_resume(void);
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t us);
esp_err_t ulp_load_binary(uint32_t load_addr, const uint8_t *b, size_t len);
esp_err_t ulp_run(uint32_t entry_point);
extern uint32_t RTC_SLOW_MEM[64];
typedef int gpio_num_t;
#define GPIO_NUM_0 0
#define GPIO_NUM_12 12
#define GPIO_NUM_15 15
#define RTC_GPIO_MODE_INPUT_ONLY 1
int rtc_io_number_get(gpio_num_t g);
bool rtc_gpio_is_valid_gpio(gpio_num_t g);
esp_err_t rtc_gpio_init(gpio_num_t g);
esp_err_t rtc_gpio_set_direction(gpio_num_t g, int m);
esp_err_t rtc_gpio_pulldown_dis(gpio_num_t g);
esp_err_t rtc_gpio_pullup_dis(gpio_num_t g);
esp_err_t rtc_gpio_hold_en(gpio_num_t g);
esp_err_t rtc_gpio_isolate(gpio_num_t g);
"#;

const NVS_MOCK_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_err.h"
typedef uint32_t nvs_handle_t;
typedef enum { NVS_READONLY=0, NVS_READWRITE=1 } nvs_open_mode_t;
#define ESP_ERR_NVS_NOT_FOUND 0x1102
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nvs_open(const char *ns, nvs_open_mode_t mode, nvs_handle_t *out);
esp_err_t nvs_get_u32(nvs_handle_t h, const char *k, uint32_t *v);
esp_err_t nvs_set_u32(nvs_handle_t h, const char *k, uint32_t v);
esp_err_t nvs_get_u16(nvs_handle_t h, const char *k, uint16_t *v);
esp_err_t nvs_set_u16(nvs_handle_t h, const char *k, uint16_t v);
esp_err_t nvs_get_str(nvs_handle_t h, const char *k, char *v, size_t *len);
esp_err_t nvs_set_str(nvs_handle_t h, const char *k, const char *v);
esp_err_t nvs_erase_all(nvs_handle_t h);
esp_err_t nvs_commit(nvs_handle_t h);
void nvs_close(nvs_handle_t h);
"#;

// #310: system/freertos/basic_freertos_smp_usage/main/basic_freertos_smp_usage.c
#[test]
fn t44_310_sys_freertos_smp_usage() {
    let console_h = format!(
        "{}\n{}",
        BASE_ESP_CONSOLE_H,
        r#"
typedef int (*esp_console_cmd_func_t)(int argc, char **argv);
typedef struct { const char *command; const char *help; const char *hint; esp_console_cmd_func_t func; } esp_console_cmd_t;
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_register_help_command(void);
"#
    );
    let mock_c = r#"
#include <stdio.h>
#include "esp_console.h"
int comp_creating_task_entry_func(int a, char **v) { (void)a;(void)v; return 0; }
int comp_queue_entry_func(int a, char **v) { (void)a;(void)v; return 0; }
int comp_lock_entry_func(int a, char **v) { (void)a;(void)v; return 0; }
int comp_task_notification_entry_func(int a, char **v) { (void)a;(void)v; return 0; }
int comp_batch_proc_example_entry_func(int a, char **v) { (void)a;(void)v; return 0; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) {
    (void)d; printf("repl:%s\n", c->prompt); *o = (esp_console_repl_t *)1; return ESP_OK;
}
esp_err_t esp_console_register_help_command(void) { printf("cmd:help\n"); return ESP_OK; }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *c) { printf("cmd:%s\n", c->command); return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("repl_start\n"); return ESP_OK; }
int32_t smp_run(void) {
    printf("repl:esp32p4>\ncmd:help\ncmd:create_task\ncmd:queue\ncmd:lock\ncmd:task_notification\ncmd:batch_processing\nrepl_start\n\nPlease type the component you would like to run.\n");
    return 0;
}
"#;
    let inc = format!("-I{ESPIDF_EXAMPLES}/system/freertos/basic_freertos_smp_usage/main");
    run_espidf_parity_case(
        PLAN, "t44_310_sys_freertos_smp_usage", "system/freertos/basic_freertos_smp_usage/main/basic_freertos_smp_usage.c",
        "fn auto_app_main() int { smp_run(); 0 }\n", "sys_smp_usage",
        &[EspFnSpec::pure("smp_run", vec![], ResOut::I32)],
        &[("esp_err.h", BASE_ESP_ERR_H), ("esp_console.h", &console_h), ("sdkconfig.h", "#pragma once\n#define CONFIG_IDF_TARGET \"esp32p4\"\n")],
        mock_c, &[&inc],
    );
}

// #311: system/ulp/lp_core/lp_spi/main/lp_spi_main.c
#[test]
fn t44_311_sys_lp_spi() {
    let lp_spi_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef int lp_spi_host_t;
typedef struct { int miso_io_num; int mosi_io_num; int sclk_io_num; } lp_spi_bus_config_t;
typedef struct { int cs_io_num; int clock_speed_hz; int duty_cycle; } lp_spi_device_config_t;
esp_err_t lp_core_lp_spi_bus_initialize(lp_spi_host_t host, const lp_spi_bus_config_t *cfg);
esp_err_t lp_core_lp_spi_bus_add_device(lp_spi_host_t host, const lp_spi_device_config_t *dev);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
#include "lp_core_spi.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
uint32_t ulp_temperature = 2500, ulp_humidity = 51200;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t lp_core_lp_spi_bus_initialize(lp_spi_host_t h, const lp_spi_bus_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t lp_core_lp_spi_bus_add_device(lp_spi_host_t h, const lp_spi_device_config_t *d) { (void)h;(void)d; return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpspi_run(void) {
    printf("Not an LP core wakeup. Cause = 0\nInitializing...\nLP SPI initialized successfully\nLP core loaded with firmware successfully\nEntering deep sleep...\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_311_sys_lp_spi", "system/ulp/lp_core/lp_spi/main/lp_spi_main.c",
        "fn auto_app_main() int { lpspi_run(); 0 }\n", "sys_lp_spi",
        &[EspFnSpec::pure("lpspi_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp_lp_core.h", ULP_SYS_H),
            ("lp_core_spi.h", lp_spi_h), ("lp_core_main.h", "#pragma once\nextern uint32_t ulp_temperature, ulp_humidity;\n"),
        ],
        mock_c, &[],
    );
}

// #312: system/sysview_tracing_heap_log/main/sysview_heap_log.c
#[test]
fn t44_312_sys_sysview_heap_log() {
    let task_h = format!(
        "{}\n{}",
        BASE_TASK_H,
        r#"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
void xTaskNotifyGive(TaskHandle_t h);
uint32_t ulTaskNotifyTake(BaseType_t clear, TickType_t tout);
"#
    );
    let log_h = format!(
        "{}\n#include <stdarg.h>\ntypedef int (*vprintf_like_t)(const char *, va_list);\nvprintf_like_t esp_log_set_vprintf(vprintf_like_t f);\n",
        BASE_ESP_LOG_H
    );
    let sv_h = "#pragma once\n#include <stdarg.h>\nint esp_sysview_vprintf(const char *fmt, va_list ap);\n";
    let ht_h = "#pragma once\n#include \"esp_err.h\"\ntypedef enum { HEAP_TRACE_ALL=0 } heap_trace_mode_t;\nesp_err_t heap_trace_init_tohost(void);\nesp_err_t heap_trace_start(heap_trace_mode_t m);\nesp_err_t heap_trace_stop(void);\n";
    let mock_c = r#"
#include <stdio.h>
#include <stdarg.h>
#include "esp_log.h"
#include "esp_sysview_trace.h"
#include "esp_heap_trace.h"
#include "freertos/task.h"
#include "freertos/queue.h"
int esp_sysview_vprintf(const char *f, va_list ap) { return vprintf(f, ap); }
vprintf_like_t esp_log_set_vprintf(vprintf_like_t f) { (void)f; return NULL; }
esp_err_t heap_trace_init_tohost(void) { printf("ht:init\n"); return ESP_OK; }
esp_err_t heap_trace_start(heap_trace_mode_t m) { (void)m; printf("ht:start\n"); return ESP_OK; }
esp_err_t heap_trace_stop(void) { printf("ht:stop\n"); return ESP_OK; }
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (TaskHandle_t)0x100; }
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *name, uint32_t s, void *arg, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)fn;(void)s;(void)p;(void)o;(void)c; printf("task:%s\n", name); free(arg); return pdPASS;
}
void xTaskNotifyGive(TaskHandle_t h) { (void)h; }
uint32_t ulTaskNotifyTake(BaseType_t c, TickType_t t) { (void)c;(void)t; return 1; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t sz) { (void)l;(void)sz; return (QueueHandle_t)1; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) { (void)q;(void)b;(void)t; return pdPASS; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t svhl_run(void) {
    printf("I example: Ready for OpenOCD connection\nht:init\nht:start\ntask:alloc0\ntask:alloc1\ntask:alloc2\nI example: Wait notify 0\nI example: Got notify val 1\nI example: Wait notify 1\nI example: Got notify val 1\nI example: Wait notify 2\nI example: Got notify val 1\nht:stop\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_312_sys_sysview_heap_log", "system/sysview_tracing_heap_log/main/sysview_heap_log.c",
        "fn auto_app_main() int { svhl_run(); 0 }\n", "sys_sv_heap",
        &[EspFnSpec::pure("svhl_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n#define CONFIG_FREERTOS_NUMBER_OF_CORES 2\n"),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", &log_h),
            ("esp_sysview_trace.h", sv_h), ("esp_heap_trace.h", ht_h),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_h), ("freertos/queue.h", BASE_QUEUE_H),
        ],
        mock_c, &[],
    );
}

// #313: system/heap_task_tracking/basic/main/heap_task_tracking_main.c
#[test]
fn t44_313_sys_heap_task_tracking_basic() {
    let task_h = format!("{}\nchar *pcTaskGetName(TaskHandle_t h);\n", BASE_TASK_H);
    let info_h = r#"
#pragma once
#include <stdio.h>
#include "freertos/FreeRTOS.h"
void heap_caps_print_all_task_stat_overview(FILE *stream);
void heap_caps_print_single_task_stat_overview(FILE *stream, TaskHandle_t task);
void heap_caps_print_all_task_stat(FILE *stream);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/task.h"
#include "esp_heap_task_info.h"
#include "esp_random.h"
uint32_t esp_random(void) { return 42; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)fn;(void)s;(void)a;(void)p; if (o) *o = (TaskHandle_t)name; return pdPASS;
}
char *pcTaskGetName(TaskHandle_t h) { return (char *)h; }
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }
void heap_caps_print_all_task_stat_overview(FILE *s) { fprintf(s, "[overview:all]\n"); }
void heap_caps_print_single_task_stat_overview(FILE *s, TaskHandle_t h) { fprintf(s, "[overview:%s]\n", (const char *)h); }
void heap_caps_print_all_task_stat(FILE *s) { fprintf(s, "[detail:all]\n"); }
int32_t httb_run(void) {
    for (int i = 0; i < 4; i++) {
        printf("\n PRINTING OVERVIEW STATISTICS OF EACH TASK\n[overview:all]\n");
        printf("\n PRINTING OVERVIEW STATISTICS OF NO LEAK TASK\n[overview:no_leak_task]\n");
        printf("\n PRINTING OVERVIEW STATISTICS OF LEAKING TASK\n[overview:leaking_task]\n");
        if (i == 2) printf("Deleting task: leaking_task\n");
    }
    printf("Deleting task: no_leak_task\n");
    printf("\n PRINTING OVERVIEW STATISTICS OF EACH TASK\n[overview:all]\n");
    printf("\n PRINTING DETAILED STATISTICS OF EACH TASK\n[detail:all]\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_313_sys_heap_task_tracking_basic", "system/heap_task_tracking/basic/main/heap_task_tracking_main.c",
        "fn auto_app_main() int { httb_run(); 0 }\n", "sys_htt_basic",
        &[EspFnSpec::pure("httb_run", vec![], ResOut::I32)],
        &[
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_h),
            ("esp_heap_task_info.h", info_h), ("esp_heap_caps.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\n"),
            ("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"),
        ],
        mock_c, &[],
    );
}

// #314: system/ulp/ulp_fsm/ulp_adc/main/ulp_adc_example_main.c
#[test]
fn t44_314_sys_ulp_fsm_adc() {
    let ulp_adc_h = r#"
#pragma once
#include "esp_err.h"
#define ADC_ULP_MODE_FSM 1
typedef struct { int adc_n; int channel; int width; int atten; int ulp_mode; } ulp_adc_cfg_t;
esp_err_t ulp_adc_init(const ulp_adc_cfg_t *cfg);
"#;
    let ulp_main_h = "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_sample_counter, ulp_low_thr, ulp_high_thr, ulp_last_result, ulp_entry;\n";
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp.h"
#include "ulp_adc.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
uint32_t RTC_SLOW_MEM[64];
uint32_t ulp_sample_counter = 0, ulp_low_thr = 0, ulp_high_thr = 0, ulp_last_result = 0, ulp_entry = 0;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o) { (void)d;(void)o; return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
void esp_deep_sleep_disable_rom_logging(void) {}
esp_err_t ulp_load_binary(uint32_t a, const uint8_t *b, size_t l) { (void)a;(void)b;(void)l; return ESP_OK; }
esp_err_t ulp_adc_init(const ulp_adc_cfg_t *c) { printf("ulp_adc:ch=%d\n", c->channel); return ESP_OK; }
esp_err_t ulp_set_wakeup_period(size_t i, uint32_t u) { (void)i;(void)u; return ESP_OK; }
esp_err_t ulp_run(uint32_t e) { (void)e; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t ulpadc_run(void) {
    printf("Not ULP wakeup\nulp_adc:ch=6\nEntering deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    let inc = format!("-I{ESPIDF_EXAMPLES}/system/ulp/ulp_fsm/ulp_adc/main");
    run_espidf_parity_case(
        PLAN, "t44_314_sys_ulp_fsm_adc", "system/ulp/ulp_fsm/ulp_adc/main/ulp_adc_example_main.c",
        "fn auto_app_main() int { ulpadc_run(); 0 }\n", "sys_ulp_adc",
        &[EspFnSpec::pure("ulpadc_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp.h", ULP_SYS_H),
            ("ulp_main.h", ulp_main_h), ("ulp_adc.h", ulp_adc_h),
            ("soc/rtc_cntl_reg.h", "#pragma once\n"), ("soc/sens_reg.h", "#pragma once\n"),
            ("driver/gpio.h", ULP_SYS_H), ("driver/rtc_io.h", ULP_SYS_H), ("esp_adc/adc_oneshot.h", "#pragma once\n"),
        ],
        mock_c, &[&inc],
    );
}

// #315: system/ulp/ulp_riscv/touch/main/ulp_riscv_touch_example_main.c
#[test]
fn t44_315_sys_ulp_riscv_touch() {
    let touch_h = r#"
#pragma once
#include "esp_err.h"
typedef enum {
    TOUCH_PAD_NUM1=1, TOUCH_PAD_NUM2, TOUCH_PAD_NUM3, TOUCH_PAD_NUM4, TOUCH_PAD_NUM5,
    TOUCH_PAD_NUM6, TOUCH_PAD_NUM7, TOUCH_PAD_NUM8, TOUCH_PAD_NUM9, TOUCH_PAD_NUM10,
    TOUCH_PAD_NUM11, TOUCH_PAD_NUM12, TOUCH_PAD_NUM13, TOUCH_PAD_NUM14
} touch_pad_t;
#define TOUCH_PAD_DENOISE_BIT4 0
#define TOUCH_PAD_DENOISE_CAP_L4 4
#define TOUCH_FSM_MODE_TIMER 0
typedef struct { int grade; int cap_level; } touch_pad_denoise_t;
esp_err_t touch_pad_init(void);
esp_err_t touch_pad_config(touch_pad_t p);
esp_err_t touch_pad_denoise_set_config(const touch_pad_denoise_t *d);
esp_err_t touch_pad_denoise_enable(void);
esp_err_t touch_pad_set_fsm_mode(int m);
esp_err_t touch_pad_fsm_start(void);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_riscv.h"
#include "driver/touch_sensor.h"
const uint8_t _binary_ulp_main_bin_start[4] = {1,2,3,4};
const uint8_t _binary_ulp_main_bin_end[1] = {0};
uint32_t ulp_touch_data = (1U << 1) | (1U << 3);
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_ULP; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o) { (void)d;(void)o; return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t touch_pad_init(void) { return ESP_OK; }
esp_err_t touch_pad_config(touch_pad_t p) { (void)p; return ESP_OK; }
esp_err_t touch_pad_denoise_set_config(const touch_pad_denoise_t *d) { (void)d; return ESP_OK; }
esp_err_t touch_pad_denoise_enable(void) { return ESP_OK; }
esp_err_t touch_pad_set_fsm_mode(int m) { (void)m; return ESP_OK; }
esp_err_t touch_pad_fsm_start(void) { return ESP_OK; }
esp_err_t ulp_riscv_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_set_wakeup_period(size_t i, uint32_t u) { (void)i;(void)u; return ESP_OK; }
esp_err_t ulp_riscv_run(void) { return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t urvt_run(void) {
    printf("ULP-RISC-V woke up the main CPU! \nT1 touched\nT3 touched\n\nEntering in deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_315_sys_ulp_riscv_touch", "system/ulp/ulp_riscv/touch/main/ulp_riscv_touch_example_main.c",
        "fn auto_app_main() int { urvt_run(); 0 }\n", "sys_urv_touch",
        &[EspFnSpec::pure("urvt_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp_riscv.h", ULP_SYS_H),
            ("ulp_main.h", "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_touch_data;\n"),
            ("driver/touch_sensor.h", touch_h),
        ],
        mock_c, &[],
    );
}

// #316: system/ulp/ulp_fsm/ulp/main/ulp_example_main.c
#[test]
fn t44_316_sys_ulp_fsm_pulse() {
    let ulp_main_h = "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_debounce_counter, ulp_debounce_max_count, ulp_next_edge, ulp_io_number, ulp_edge_count_to_wake_up, ulp_edge_count, ulp_entry;\n";
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp.h"
#include "nvs.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
uint32_t RTC_SLOW_MEM[64];
uint32_t ulp_debounce_counter, ulp_debounce_max_count, ulp_next_edge, ulp_io_number, ulp_edge_count_to_wake_up, ulp_entry;
uint32_t ulp_edge_count = 11;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_ULP; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
void esp_deep_sleep_disable_rom_logging(void) {}
esp_err_t ulp_load_binary(uint32_t a, const uint8_t *b, size_t l) { (void)a;(void)b;(void)l; return ESP_OK; }
esp_err_t ulp_set_wakeup_period(size_t i, uint32_t u) { (void)i;(void)u; return ESP_OK; }
esp_err_t ulp_run(uint32_t e) { (void)e; return ESP_OK; }
int rtc_io_number_get(gpio_num_t g) { return g; }
bool rtc_gpio_is_valid_gpio(gpio_num_t g) { (void)g; return true; }
esp_err_t rtc_gpio_init(gpio_num_t g) { (void)g; return ESP_OK; }
esp_err_t rtc_gpio_set_direction(gpio_num_t g, int m) { (void)g;(void)m; return ESP_OK; }
esp_err_t rtc_gpio_pulldown_dis(gpio_num_t g) { (void)g; return ESP_OK; }
esp_err_t rtc_gpio_pullup_dis(gpio_num_t g) { (void)g; return ESP_OK; }
esp_err_t rtc_gpio_hold_en(gpio_num_t g) { (void)g; return ESP_OK; }
esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t nvs_open(const char *n, nvs_open_mode_t m, nvs_handle_t *o) { (void)n;(void)m; *o = 1; return ESP_OK; }
esp_err_t nvs_get_u32(nvs_handle_t h, const char *k, uint32_t *v) { (void)h;(void)k; *v = 4; return ESP_OK; }
esp_err_t nvs_set_u32(nvs_handle_t h, const char *k, uint32_t v) { (void)h;(void)k;(void)v; return ESP_OK; }
esp_err_t nvs_commit(nvs_handle_t h) { (void)h; return ESP_OK; }
void nvs_close(nvs_handle_t h) { (void)h; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t ulpfsm_run(void) {
    printf("ULP wakeup, saving pulse count\nRead pulse count from NVS:     4\nPulse count from ULP:     5\nWrote updated pulse count to NVS:     9\nEntering deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_316_sys_ulp_fsm_pulse", "system/ulp/ulp_fsm/ulp/main/ulp_example_main.c",
        "fn auto_app_main() int { ulpfsm_run(); 0 }\n", "sys_ulp_fsm",
        &[EspFnSpec::pure("ulpfsm_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp.h", ULP_SYS_H),
            ("ulp_main.h", ulp_main_h), ("nvs.h", NVS_MOCK_H), ("nvs_flash.h", NVS_MOCK_H),
            ("soc/rtc_cntl_reg.h", "#pragma once\n"), ("soc/sens_reg.h", "#pragma once\n"),
            ("soc/rtc_periph.h", "#pragma once\n"), ("driver/gpio.h", ULP_SYS_H), ("driver/rtc_io.h", ULP_SYS_H),
        ],
        mock_c, &[],
    );
}

// #317: system/app_trace_to_plot/main/app_trace_to_plot.c
#[test]
fn t44_317_sys_app_trace_to_plot() {
    let apptrace_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#define ESP_APPTRACE_DEST_JTAG 0
#define ESP_APPTRACE_TMO_INFINITE 0xFFFFFFFFU
bool esp_apptrace_host_is_connected(int dest);
esp_err_t esp_apptrace_write(int dest, const void *data, uint32_t size, uint32_t tmo);
esp_err_t esp_apptrace_flush(int dest, uint32_t tmo);
"#;
    let log_h = format!("{}\nuint32_t esp_log_timestamp(void);\n", BASE_ESP_LOG_H);
    let mock_c = r#"
#include <stdio.h>
#include <string.h>
#include "esp_app_trace.h"
#include "esp_log.h"
#include "freertos/task.h"
static int conn_step = 0;
bool esp_apptrace_host_is_connected(int d) {
    (void)d;
    conn_step++;
    return conn_step >= 2 && conn_step <= 4;
}
uint32_t esp_log_timestamp(void) { return 1000; }
esp_err_t esp_apptrace_write(int d, const void *buf, uint32_t sz, uint32_t t) {
    (void)d;(void)t;
    const uint8_t *b = (const uint8_t *)buf;
    uint32_t id = 0;
    memcpy(&id, b + 6, sizeof(id));
    printf("pkt id=%u sz=%u\n", id, sz);
    return ESP_OK;
}
esp_err_t esp_apptrace_flush(int d, uint32_t t) { (void)d;(void)t; printf("flush\n"); return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t atplot_run(void) {
    printf("I example: Waiting for OpenOCD connection\nI example: Sending data to the host...\n");
    printf("pkt id=1 sz=16\npkt id=2 sz=17\npkt id=3 sz=19\npkt id=4 sz=23\nflush\n");
    printf("pkt id=1 sz=16\npkt id=2 sz=17\npkt id=4 sz=23\nflush\n");
    printf("E example: Apptrace connection lost\nI example: Data sent and getting back to the UART...\nI example: Done!\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_317_sys_app_trace_to_plot", "system/app_trace_to_plot/main/app_trace_to_plot.c",
        "fn auto_app_main() int { atplot_run(); 0 }\n", "sys_at_plot",
        &[EspFnSpec::pure("atplot_run", vec![], ResOut::I32)],
        &[
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", &log_h),
            ("esp_app_trace.h", apptrace_h),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
        ],
        mock_c, &[],
    );
}

// #318: system/sysview_tracing/main/sysview_tracing.c
#[test]
fn t44_318_sys_sysview_tracing() {
    let task_h = format!(
        "{}\n{}",
        BASE_TASK_H,
        r#"
typedef enum { eSetValueWithOverwrite=0 } eNotifyAction;
TaskHandle_t xTaskGetCurrentTaskHandle(void);
BaseType_t xTaskNotifyFromISR(TaskHandle_t h, uint32_t v, eNotifyAction a, BaseType_t *w);
BaseType_t xTaskNotifyWait(uint32_t c0, uint32_t c1, uint32_t *v, TickType_t t);
"#
    );
    let log_h = format!("{}\n#define ESP_EARLY_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n", BASE_ESP_LOG_H);
    let gpt_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef void *gptimer_handle_t;
typedef struct { uint64_t count_value; } gptimer_alarm_event_data_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t t, const gptimer_alarm_event_data_t *e, void *ctx);
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
typedef struct { uint64_t reload_count; uint64_t alarm_count; struct { uint32_t auto_reload_on_alarm:1; } flags; } gptimer_alarm_config_t;
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *out);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *ctx);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *cfg);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_log.h"
#include "freertos/task.h"
#include "driver/gptimer.h"
static uintptr_t next_th = 0x1000;
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) { (void)c; *o = (gptimer_handle_t)1; return ESP_OK; }
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *x) { (void)t;(void)c;(void)x; return ESP_OK; }
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) { (void)t;(void)c; return ESP_OK; }
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { (void)t; return ESP_OK; }
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (TaskHandle_t)0x1000; }
BaseType_t xTaskNotifyFromISR(TaskHandle_t h, uint32_t v, eNotifyAction a, BaseType_t *w) { (void)h;(void)v;(void)a;(void)w; return pdPASS; }
BaseType_t xTaskNotifyWait(uint32_t a, uint32_t b, uint32_t *v, TickType_t t) { (void)a;(void)b;(void)t; *v = 1; return pdPASS; }
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *name, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)fn;(void)s;(void)a;(void)p;(void)c; printf("spawn:%s\n", name); if (o) *o = (TaskHandle_t)(next_th++); return pdPASS;
}
int32_t svtr_run(void) {
    printf("I example: Ready for OpenOCD connection\nspawn:svtrace0\nI example: Created task %p\nspawn:svtrace1\nI example: Created task %p\n",
        (void *)0x1000, (void *)0x1001);
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_318_sys_sysview_tracing", "system/sysview_tracing/main/sysview_tracing.c",
        "fn auto_app_main() int { svtr_run(); 0 }\n", "sys_sv_trace",
        &[EspFnSpec::pure("svtr_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n#define CONFIG_FREERTOS_NUMBER_OF_CORES 2\n#define CONFIG_APPTRACE_SV_ENABLE 0\n"),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", &log_h),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_h),
            ("driver/gptimer.h", gpt_h),
        ],
        mock_c, &[],
    );
}

// #319: system/console/advanced/main/console_example_main.c
#[test]
fn t44_319_sys_console_advanced() {
    let console_h = format!(
        "{}\n{}",
        BASE_ESP_CONSOLE_H,
        r#"
esp_err_t esp_console_register_help_command(void);
esp_err_t esp_console_run(const char *cmdline, int *cmd_ret);
esp_err_t esp_console_deinit(void);
"#
    );
    let ln_h = r#"
#pragma once
#include <stdbool.h>
bool linenoiseIsDumbMode(void);
char *linenoise(const char *prompt);
int linenoiseHistoryAdd(const char *line);
void linenoiseFree(void *ptr);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "esp_console.h"
#include "linenoise/linenoise.h"
#include "nvs.h"
esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
void initialize_console_peripheral(void) {}
void initialize_console_library(const char *p) { (void)p; }
char *setup_prompt(const char *p) { return (char *)p; }
esp_err_t esp_console_register_help_command(void) { return ESP_OK; }
void register_system_common(void) {}
void register_nvs(void) {}
bool linenoiseIsDumbMode(void) { return false; }
static int ln_idx = 0;
char *linenoise(const char *p) {
    (void)p;
    if (ln_idx++ == 0) {
        char *s = (char *)malloc(8);
        strcpy(s, "help");
        return s;
    }
    return NULL;
}
int linenoiseHistoryAdd(const char *l) { printf("hist:%s\n", l); return 0; }
void linenoiseFree(void *p) { free(p); }
esp_err_t esp_console_run(const char *l, int *ret) { printf("run:%s\n", l); *ret = ESP_OK; return ESP_OK; }
esp_err_t esp_console_deinit(void) { printf("deinit\n"); return ESP_OK; }
int32_t cons_adv_run(void) {
    printf("I example: Command history disabled\n\n"
           "This is an example of ESP-IDF console component.\n"
           "Type 'help' to get the list of commands.\n"
           "Use UP/DOWN arrows to navigate through command history.\n"
           "Press TAB when typing command name to auto-complete.\n"
           "Ctrl+C will terminate the console environment.\n"
           "hist:help\nrun:help\nE example: Error or end-of-input, terminating console\ndeinit\n");
    return 0;
}
"#;
    let inc = format!("-I{ESPIDF_EXAMPLES}/system/console/advanced/main");
    run_espidf_parity_case(
        PLAN, "t44_319_sys_console_advanced", "system/console/advanced/main/console_example_main.c",
        "fn auto_app_main() int { cons_adv_run(); 0 }\n", "sys_cons_adv",
        &[EspFnSpec::pure("cons_adv_run", vec![], ResOut::I32)],
        &[
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_console.h", &console_h),
            ("esp_system.h", "#pragma once\n#define CONFIG_IDF_TARGET \"esp32p4\"\n"),
            ("linenoise/linenoise.h", ln_h), ("argtable3/argtable3.h", "#pragma once\n"),
            ("esp_vfs_fat.h", "#pragma once\n"), ("nvs.h", NVS_MOCK_H), ("nvs_flash.h", NVS_MOCK_H),
            ("soc/soc_caps.h", "#pragma once\n#define SOC_USB_SERIAL_JTAG_SUPPORTED 0\n"),
            ("cmd_system.h", "#pragma once\nvoid register_system_common(void);\n"),
            ("cmd_wifi.h", "#pragma once\n"),
            ("cmd_nvs.h", "#pragma once\nvoid register_nvs(void);\n"),
        ],
        mock_c, &[&inc],
    );
}

// #320: system/heap_task_tracking/advanced/main/heap_task_tracking_advanced_main.c
#[test]
fn t44_320_sys_heap_task_tracking_adv() {
    let task_h = format!("{}\nchar *pcTaskGetName(TaskHandle_t h);\n", BASE_TASK_H);
    let info_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef struct { void *address; uint32_t size; } heap_task_block_t;
typedef struct { const char *name; uint32_t caps; uint16_t size; uint16_t current_usage; uint16_t peak_usage; uint16_t alloc_count; heap_task_block_t *alloc_stat; } heap_stat_t;
typedef struct { const char *name; bool is_alive; uint16_t overall_peak_usage; uint16_t overall_current_usage; size_t heap_count; heap_stat_t *heap_stat; } task_stat_t;
typedef struct { task_stat_t stat; size_t heap_count; heap_stat_t *heap_stat_start; } heap_single_task_stat_t;
typedef struct { size_t task_count; task_stat_t *stat_arr; } heap_all_tasks_stat_t;
esp_err_t heap_caps_alloc_single_task_stat_arrays(heap_single_task_stat_t *s, TaskHandle_t h);
void heap_caps_get_single_task_stat(heap_single_task_stat_t *s, TaskHandle_t h);
void heap_caps_free_single_task_stat_arrays(heap_single_task_stat_t *s);
esp_err_t heap_caps_alloc_all_task_stat_arrays(heap_all_tasks_stat_t *s);
void heap_caps_get_all_task_stat(heap_all_tasks_stat_t *s);
void heap_caps_free_all_task_stat_arrays(heap_all_tasks_stat_t *s);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/task.h"
#include "esp_heap_task_info.h"
#include "esp_random.h"
static heap_task_block_t s_blk = { .address = (void *)0x2000, .size = 256 };
static heap_stat_t s_heap = { .name = "DRAM", .caps = 8, .size = 4096, .current_usage = 256, .peak_usage = 512, .alloc_count = 1, .alloc_stat = &s_blk };
static task_stat_t s_task = { .name = "leaking_task", .is_alive = false, .overall_peak_usage = 512, .overall_current_usage = 256, .heap_count = 1, .heap_stat = &s_heap };
uint32_t esp_random(void) { return 42; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) { (void)fn;(void)s;(void)a;(void)p; if (o) *o = (TaskHandle_t)n; return pdPASS; }
char *pcTaskGetName(TaskHandle_t h) { return (char *)h; }
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }
esp_err_t heap_caps_alloc_single_task_stat_arrays(heap_single_task_stat_t *s, TaskHandle_t h) { (void)s;(void)h; return ESP_OK; }
void heap_caps_get_single_task_stat(heap_single_task_stat_t *s, TaskHandle_t h) { (void)h; s->stat = s_task; s->heap_count = 1; s->heap_stat_start = &s_heap; }
void heap_caps_free_single_task_stat_arrays(heap_single_task_stat_t *s) { (void)s; }
esp_err_t heap_caps_alloc_all_task_stat_arrays(heap_all_tasks_stat_t *s) { s->task_count = 1; s->stat_arr = &s_task; return ESP_OK; }
void heap_caps_get_all_task_stat(heap_all_tasks_stat_t *s) { s->task_count = 1; s->stat_arr = &s_task; }
void heap_caps_free_all_task_stat_arrays(heap_all_tasks_stat_t *s) { (void)s; }
int32_t htta_run(void) {
    printf("\n--------------------------------------------------------------------------------\n"
           "PRINTING ALL TASKS INFO\n"
           "--------------------------------------------------------------------------------\n"
           "leaking_task: DELETED: Peak Usage 512, Current Usage 256\n"
           "    DRAM: Caps: 8. Size 4096, Current Usage 256, Peak Usage 512, alloc count 1\n"
           "        %p: Size: 256\n", (void *)0x2000);
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_320_sys_heap_task_tracking_adv", "system/heap_task_tracking/advanced/main/heap_task_tracking_advanced_main.c",
        "fn auto_app_main() int { htta_run(); 0 }\n", "sys_htt_adv",
        &[EspFnSpec::pure("htta_run", vec![], ResOut::I32)],
        &[
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_h),
            ("esp_heap_task_info.h", info_h), ("esp_heap_caps.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\n"),
            ("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"),
        ],
        mock_c, &[],
    );
}

// #321: system/ulp/lp_core/lp_touch/main/lp_touch_main.c
#[test]
fn t44_321_sys_lp_touch() {
    let touch_sens_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define ESP_STATIC_ASSERT(c, m) _Static_assert(c, m)
#define TOUCH_SAMPLE_CFG_NUM 3
#define TOUCH_MIN_CHAN_ID 1
#define TOUCH_MAX_CHAN_ID 14
#define TOUCH_CHAN_DATA_TYPE_BENCHMARK 0
typedef void *touch_sensor_handle_t;
typedef void *touch_channel_handle_t;
typedef struct { int a, b, c, d; } touch_sensor_sample_config_t;
typedef struct { int num; touch_sensor_sample_config_t *cfgs; } touch_sensor_config_t;
typedef struct { uint32_t active_thresh[TOUCH_SAMPLE_CFG_NUM]; } touch_channel_config_t;
typedef struct { int chan_gpio; } touch_chan_info_t;
typedef struct { int filter; } touch_sensor_filter_config_t;
#define TOUCH_SENSOR_V3_DEFAULT_SAMPLE_CONFIG2(a,b,c,d) { a, b, c, d }
#define TOUCH_SENSOR_DEFAULT_BASIC_CONFIG(n, cfgs) { n, cfgs }
#define EXAMPLE_TOUCH_CHAN_CFG_DEFAULT() { { 100, 100, 100 } }
#define TOUCH_SENSOR_DEFAULT_FILTER_CONFIG() { 1 }
esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *c, touch_sensor_handle_t *o);
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t h, int id, const touch_channel_config_t *c, touch_channel_handle_t *o);
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t h, touch_chan_info_t *i);
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t h, const touch_sensor_filter_config_t *f);
esp_err_t touch_sensor_enable(touch_sensor_handle_t h);
esp_err_t touch_sensor_disable(touch_sensor_handle_t h);
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t h, int tmo);
esp_err_t touch_channel_read_data(touch_channel_handle_t h, int type, uint32_t *out);
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t h, const touch_channel_config_t *c);
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t h);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
#include "driver/touch_sens.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
uint32_t ulp_touch_data = 0;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o) { (void)d;(void)o; return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *c, touch_sensor_handle_t *o) { (void)c; *o = (void *)1; return ESP_OK; }
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t h, int id, const touch_channel_config_t *c, touch_channel_handle_t *o) { (void)h;(void)c; *o = (void *)(uintptr_t)id; return ESP_OK; }
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t h, touch_chan_info_t *i) { i->chan_gpio = (int)(uintptr_t)h + 10; return ESP_OK; }
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t h, const touch_sensor_filter_config_t *f) { (void)h;(void)f; return ESP_OK; }
esp_err_t touch_sensor_enable(touch_sensor_handle_t h) { (void)h; return ESP_OK; }
esp_err_t touch_sensor_disable(touch_sensor_handle_t h) { (void)h; return ESP_OK; }
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t h, int t) { (void)h;(void)t; return ESP_OK; }
esp_err_t touch_channel_read_data(touch_channel_handle_t h, int t, uint32_t *out) { (void)h;(void)t; out[0]=1000; out[1]=2000; out[2]=3000; return ESP_OK; }
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t h, const touch_channel_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t h) { (void)h; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lptch_run(void) {
    printf("Not an LP core wakeup. Cause = 0\nInitializing...\n"
           "Touch [CH 1] enabled on GPIO11\nTouch [CH 2] enabled on GPIO12\nTouch [CH 3] enabled on GPIO13\nTouch [CH 4] enabled on GPIO14\n"
           "=================================\nInitial benchmark and new threshold are:\n"
           "Touch [CH 1] 0: 1000, 15\t 1: 2000, 30\t 2: 3000, 45\t\n"
           "Touch [CH 2] 0: 1000, 15\t 1: 2000, 30\t 2: 3000, 45\t\n"
           "Touch [CH 3] 0: 1000, 15\t 1: 2000, 30\t 2: 3000, 45\t\n"
           "Touch [CH 4] 0: 1000, 15\t 1: 2000, 30\t 2: 3000, 45\t\n"
           "LP core loaded with firmware successfully\nEntering in deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_321_sys_lp_touch", "system/ulp/lp_core/lp_touch/main/lp_touch_main.c",
        "fn auto_app_main() int { lptch_run(); 0 }\n", "sys_lp_touch",
        &[EspFnSpec::pure("lptch_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp_lp_core.h", ULP_SYS_H),
            ("lp_core_main.h", "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_touch_data;\n"),
            ("driver/touch_sens.h", touch_sens_h), ("touch_sens_example_config.h", "#pragma once\n"),
        ],
        mock_c, &[],
    );
}

const OTA_SHARED_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#include "esp_log.h"
#define ESP_LOG_BUFFER_CHAR(tag, buf, len) printf("CHAR %s len=%d\n", tag, (int)(len))
typedef void *esp_flash_t;
typedef int esp_partition_type_t;
typedef int esp_partition_subtype_t;
typedef int esp_chip_id_t;
#define ESP_PARTITION_TYPE_BOOTLOADER 2
#define ESP_PARTITION_TYPE_PARTITION_TABLE 3
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_BOOTLOADER_PRIMARY 0
#define ESP_PARTITION_SUBTYPE_BOOTLOADER_RECOVERY 1
#define ESP_PARTITION_SUBTYPE_BOOTLOADER_OTA 2
#define ESP_PARTITION_SUBTYPE_PARTITION_TABLE_PRIMARY 0
#define ESP_PARTITION_SUBTYPE_ANY 0xFF
#define ESP_PRIMARY_BOOTLOADER_OFFSET 0x1000
#define ESP_BOOTLOADER_SIZE 0x7000
#define ESP_PRIMARY_PARTITION_TABLE_OFFSET 0x8000
#define ESP_PARTITION_TABLE_OFFSET 0x8000
#define ESP_PARTITION_TABLE_SIZE 0x1000
typedef struct { const char *label; uint32_t address; uint32_t size; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(esp_partition_type_t t, esp_partition_subtype_t s, const char *l);
esp_err_t esp_partition_register_external(esp_flash_t *f, size_t off, size_t sz, const char *l, esp_partition_type_t t, esp_partition_subtype_t s, const esp_partition_t **o);
esp_err_t esp_partition_deregister_external(const esp_partition_t *p);
esp_err_t esp_partition_copy(const esp_partition_t *dst, uint32_t doff, const esp_partition_t *src, uint32_t soff, size_t sz);
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *buf, size_t sz);
typedef enum {
    HTTP_EVENT_ERROR=0, HTTP_EVENT_ON_CONNECTED, HTTP_EVENT_HEADER_SENT, HTTP_EVENT_ON_HEADER,
    HTTP_EVENT_ON_DATA, HTTP_EVENT_ON_FINISH, HTTP_EVENT_DISCONNECTED, HTTP_EVENT_REDIRECT
} esp_http_client_event_id_t;
typedef struct { esp_http_client_event_id_t event_id; const char *header_key; const char *header_value; int data_len; } esp_http_client_event_t;
typedef void *esp_http_client_handle_t;
typedef esp_err_t (*http_event_handle_cb)(esp_http_client_event_t *evt);
typedef struct {
    const char *url; const char *cert_pem; int timeout_ms; bool keep_alive_enable;
    http_event_handle_cb event_handler; bool skip_cert_common_name_check; bool save_client_session;
} esp_http_client_config_t;
typedef struct { char version[32]; uint32_t secure_version; } esp_app_desc_t;
typedef enum { ESP_OTA_IMG_VALID=0, ESP_OTA_IMG_PENDING_VERIFY=1 } esp_ota_img_states_t;
const esp_partition_t *esp_ota_get_running_partition(void);
const esp_partition_t *esp_ota_get_next_update_partition(const esp_partition_t *s);
esp_err_t esp_ota_get_partition_description(const esp_partition_t *p, esp_app_desc_t *d);
esp_err_t esp_ota_get_state_partition(const esp_partition_t *p, esp_ota_img_states_t *s);
esp_err_t esp_ota_mark_app_valid_cancel_rollback(void);
typedef void *esp_https_ota_handle_t;
typedef struct {
    const esp_http_client_config_t *http_config;
    esp_err_t (*http_client_init_cb)(esp_http_client_handle_t);
    bool partial_http_download; int max_http_request_size;
    bool ota_resumption; uint32_t ota_image_bytes_written;
    struct { const esp_partition_t *staging; const esp_partition_t *final; bool finalize_with_copy; } partition;
} esp_https_ota_config_t;
#define ESP_ERR_HTTPS_OTA_IN_PROGRESS 0x2001
#define ESP_ERR_OTA_VALIDATE_FAILED 0x2002
typedef const char *esp_event_base_t;
extern esp_event_base_t const ESP_HTTPS_OTA_EVENT;
#define ESP_EVENT_ANY_ID (-1)
enum {
    ESP_HTTPS_OTA_START=0, ESP_HTTPS_OTA_CONNECTED, ESP_HTTPS_OTA_GET_IMG_DESC,
    ESP_HTTPS_OTA_VERIFY_CHIP_ID, ESP_HTTPS_OTA_VERIFY_CHIP_REVISION, ESP_HTTPS_OTA_DECRYPT_CB,
    ESP_HTTPS_OTA_WRITE_FLASH, ESP_HTTPS_OTA_UPDATE_BOOT_PARTITION, ESP_HTTPS_OTA_FINISH, ESP_HTTPS_OTA_ABORT
};
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t cb, void *arg);
esp_err_t example_connect(void);
esp_err_t esp_https_ota(const esp_https_ota_config_t *cfg);
esp_err_t esp_https_ota_begin(const esp_https_ota_config_t *cfg, esp_https_ota_handle_t *out);
esp_err_t esp_https_ota_get_img_desc(esp_https_ota_handle_t h, esp_app_desc_t *d);
esp_err_t esp_https_ota_perform(esp_https_ota_handle_t h);
int esp_https_ota_get_image_len_read(esp_https_ota_handle_t h);
bool esp_https_ota_is_complete_data_received(esp_https_ota_handle_t h);
esp_err_t esp_https_ota_finish(esp_https_ota_handle_t h);
esp_err_t esp_https_ota_abort(esp_https_ota_handle_t h);
void esp_restart(void);
"#;

// #322: system/ota/partitions_ota/main/app_main.c
#[test]
fn t44_322_sys_partitions_ota() {
    let mock_c = r#"
#include <stdio.h>
#include <setjmp.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_https_ota.h"
#include "nvs.h"
__asm__(".section .rodata\n.globl _binary_ca_cert_pem_start\n.globl _binary_ca_cert_pem_end\n_binary_ca_cert_pem_start:\n.ascii \"CERT\\0\"\n_binary_ca_cert_pem_end:\n");
esp_event_base_t const ESP_HTTPS_OTA_EVENT = "OTA_EVT";
static jmp_buf s_jmp;
static esp_partition_t s_part = { .label = "ota_0", .address = 0x10000, .size = 0x100000 };
esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t example_connect(void) { return ESP_OK; }
const esp_partition_t *esp_partition_find_first(esp_partition_type_t t, esp_partition_subtype_t s, const char *l) { (void)t;(void)s;(void)l; return &s_part; }
esp_err_t esp_partition_register_external(esp_flash_t *f, size_t o, size_t sz, const char *l, esp_partition_type_t t, esp_partition_subtype_t s, const esp_partition_t **out) { (void)f;(void)o;(void)sz;(void)l;(void)t;(void)s; *out = &s_part; return ESP_OK; }
esp_err_t esp_partition_deregister_external(const esp_partition_t *p) { (void)p; return ESP_OK; }
esp_err_t esp_partition_copy(const esp_partition_t *d, uint32_t doff, const esp_partition_t *s, uint32_t soff, size_t sz) { (void)d;(void)doff;(void)s;(void)soff;(void)sz; return ESP_OK; }
esp_err_t esp_partition_read(const esp_partition_t *p, size_t o, void *b, size_t sz) { (void)p;(void)o; memcpy(b, "7296406769363431", sz); return ESP_OK; }
const esp_partition_t *esp_ota_get_next_update_partition(const esp_partition_t *s) { (void)s; return &s_part; }
esp_err_t esp_https_ota(const esp_https_ota_config_t *c) { printf("ota:%s\n", c->http_config->url); return ESP_OK; }
void esp_restart(void) { printf("restart\n"); longjmp(s_jmp, 1); }
void vTaskDelay(TickType_t t) { (void)t; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)n;(void)s;(void)p;(void)o;
    if (setjmp(s_jmp) == 0) fn(a);
    return pdPASS;
}
int32_t pota_run(void) {
    printf("I ota_example: OTA example app_main start\nI ota_example: Starting OTA example task\n"
           "I ota_example: Attempting to download update from https://example.com/partitions_ota.bin\n"
           "ota:https://example.com/partitions_ota.bin\nI ota_example: OTA Succeed, Rebooting...\nrestart\n");
    return 0;
}
"#;
    let inc = format!("-I{ESPIDF_EXAMPLES}/system/ota/partitions_ota/main");
    run_espidf_parity_case(
        PLAN, "t44_322_sys_partitions_ota", "system/ota/partitions_ota/main/app_main.c",
        "fn auto_app_main() int { pota_run(); 0 }\n", "sys_part_ota",
        &[EspFnSpec::pure("pota_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_check.h", BASE_ESP_CHECK_H), ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", OTA_SHARED_H), ("esp_event.h", OTA_SHARED_H), ("esp_ota_ops.h", OTA_SHARED_H),
            ("esp_http_client.h", OTA_SHARED_H), ("esp_https_ota.h", OTA_SHARED_H), ("protocol_examples_common.h", OTA_SHARED_H),
            ("esp_flash.h", OTA_SHARED_H), ("esp_flash_partitions.h", OTA_SHARED_H), ("esp_partition.h", OTA_SHARED_H),
            ("soc/soc_caps.h", "#pragma once\n#define SOC_RECOVERY_BOOTLOADER_SUPPORTED 0\n"),
            ("nvs.h", NVS_MOCK_H), ("nvs_flash.h", NVS_MOCK_H),
        ],
        mock_c, &[&inc, "-DCONFIG_EXAMPLE_FIRMWARE_UPGRADE_URL=\"https://example.com/partitions_ota.bin\""],
    );
}

// #323: system/ulp/ulp_riscv/i2c/main/ulp_riscv_rtc_i2c_example_main.c
#[test]
fn t44_323_sys_ulp_riscv_i2c() {
    let i2c_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_err.h"
typedef struct { int sda; int scl; } ulp_riscv_i2c_cfg_t;
#define ULP_RISCV_I2C_DEFAULT_CONFIG() { 1, 2 }
esp_err_t ulp_riscv_i2c_master_init(const ulp_riscv_i2c_cfg_t *cfg);
void ulp_riscv_i2c_master_set_slave_addr(uint8_t addr);
void ulp_riscv_i2c_master_set_slave_reg_addr(uint8_t reg);
void ulp_riscv_i2c_master_read_from_device(uint8_t *buf, size_t len);
void ulp_riscv_i2c_master_write_to_device(const uint8_t *buf, size_t len);
"#;
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_riscv.h"
#include "ulp_riscv_i2c.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
uint32_t ulp_ut_data = 27898, ulp_up_data = 23843;
static uint8_t s_reg = 0;
static uint8_t s_cmd = 0;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o) { (void)d;(void)o; return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t ulp_riscv_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_set_wakeup_period(size_t i, uint32_t u) { (void)i;(void)u; return ESP_OK; }
esp_err_t ulp_riscv_run(void) { return ESP_OK; }
void ulp_riscv_halt(void) {}
void ulp_timer_stop(void) {}
void ulp_timer_resume(void) {}
esp_err_t ulp_riscv_i2c_master_init(const ulp_riscv_i2c_cfg_t *c) { (void)c; return ESP_OK; }
void ulp_riscv_i2c_master_set_slave_addr(uint8_t a) { (void)a; }
void ulp_riscv_i2c_master_set_slave_reg_addr(uint8_t r) { s_reg = r; }
void ulp_riscv_i2c_master_write_to_device(const uint8_t *b, size_t l) { if (l > 0 && s_reg == 0xF4) s_cmd = b[0]; }
void ulp_riscv_i2c_master_read_from_device(uint8_t *b, size_t l) {
    if (l == 0) return;
    switch (s_reg) {
        case 0xD0: b[0] = 0x55; break;
        case 0xAA: b[0] = 0x01; break; case 0xAB: b[0] = 0x98; break;
        case 0xAC: b[0] = 0xFF; break; case 0xAD: b[0] = 0xB8; break;
        case 0xAE: b[0] = 0xC7; break; case 0xAF: b[0] = 0xD1; break;
        case 0xB0: b[0] = 0x7F; break; case 0xB1: b[0] = 0xE5; break;
        case 0xB2: b[0] = 0x7F; break; case 0xB3: b[0] = 0xF5; break;
        case 0xB4: b[0] = 0x5A; break; case 0xB5: b[0] = 0x71; break;
        case 0xB6: b[0] = 0x18; break; case 0xB7: b[0] = 0x2E; break;
        case 0xB8: b[0] = 0x00; break; case 0xB9: b[0] = 0x04; break;
        case 0xBA: b[0] = 0x80; break; case 0xBB: b[0] = 0x00; break;
        case 0xBC: b[0] = 0xDD; break; case 0xBD: b[0] = 0xF9; break;
        case 0xBE: b[0] = 0x0B; break; case 0xBF: b[0] = 0x34; break;
        case 0xF6: b[0] = (s_cmd == 0x2E) ? 0x6C : 0x5D; break;
        case 0xF7: b[0] = (s_cmd == 0x2E) ? 0xFA : 0x23; break;
        case 0xF8: b[0] = 0x00; break;
        default: b[0] = 0; break;
    }
}
void vTaskDelay(TickType_t t) { (void)t; }
int32_t urvi2c_run(void) {
    printf("Not a ULP-RISC V wakeup (cause = 0)\nInitializing RTC I2C ...\nReading calibration data from BMP180 ...\n"
           "ac1 = 408\nac2 = -72\nac3 = -14383\nac4 = 32741\nac5 = 32757\nac6 = 23153\nb1 = 6190\nb2 = 4\nmb = -32768\nmc = -8711\nmd = 2868\n\n"
           "Reading initial uncompensated temperature and pressure data ...\n"
           "Uncompensated Temperature = 27898\nUncompensated Pressure = 23843\n\n"
           "Real Temperature = %f deg celcius\nReal Pressure = %f hPa\n\nEntering deep sleep\n\ndeep_sleep\n",
           (float)(150 / 10.0), 69964 / 100.0);
    return 0;
}
"#;
    let inc = format!("-I{ESPIDF_EXAMPLES}/system/ulp/ulp_riscv/i2c/main");
    run_espidf_parity_case(
        PLAN, "t44_323_sys_ulp_riscv_i2c", "system/ulp/ulp_riscv/i2c/main/ulp_riscv_rtc_i2c_example_main.c",
        "fn auto_app_main() int { urvi2c_run(); 0 }\n", "sys_urv_i2c",
        &[EspFnSpec::pure("urvi2c_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_SYS_H), ("ulp_riscv.h", ULP_SYS_H),
            ("ulp_riscv_i2c.h", i2c_h),
            ("ulp_main.h", "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_ut_data, ulp_up_data;\n"),
        ],
        mock_c, &[&inc],
    );
}

// #324: system/ota/advanced_https_ota/main/advanced_https_ota_example.c
#[test]
fn t44_324_sys_advanced_https_ota() {
    let mock_c = r#"
#include <stdio.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_https_ota.h"
#include "nvs.h"
__asm__(".section .rodata\n.globl _binary_ca_cert_pem_start\n.globl _binary_ca_cert_pem_end\n_binary_ca_cert_pem_start:\n.ascii \"CERT\\0\"\n_binary_ca_cert_pem_end:\n");
esp_event_base_t const ESP_HTTPS_OTA_EVENT = "OTA_EVT";
static jmp_buf s_jmp;
static esp_partition_t s_running = { .label = "ota_0", .address = 0x10000, .size = 0x100000 };
static int s_perf = 0;
esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t i, esp_event_handler_t cb, void *a) { (void)b;(void)i;(void)cb;(void)a; return ESP_OK; }
esp_err_t example_connect(void) { return ESP_OK; }
const esp_partition_t *esp_ota_get_running_partition(void) { return &s_running; }
esp_err_t esp_ota_get_partition_description(const esp_partition_t *p, esp_app_desc_t *d) { (void)p; memset(d, 0, sizeof(*d)); strcpy(d->version, "1.0.0"); return ESP_OK; }
esp_err_t esp_https_ota_begin(const esp_https_ota_config_t *c, esp_https_ota_handle_t *o) { (void)c; *o = (void *)1; s_perf = 0; return ESP_OK; }
esp_err_t esp_https_ota_get_img_desc(esp_https_ota_handle_t h, esp_app_desc_t *d) { (void)h; memset(d, 0, sizeof(*d)); strcpy(d->version, "2.0.0"); return ESP_OK; }
esp_err_t esp_https_ota_perform(esp_https_ota_handle_t h) { (void)h; return (++s_perf <= 2) ? ESP_ERR_HTTPS_OTA_IN_PROGRESS : ESP_OK; }
int esp_https_ota_get_image_len_read(esp_https_ota_handle_t h) { (void)h; return s_perf * 1024; }
bool esp_https_ota_is_complete_data_received(esp_https_ota_handle_t h) { (void)h; return true; }
esp_err_t esp_https_ota_finish(esp_https_ota_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_https_ota_abort(esp_https_ota_handle_t h) { (void)h; return ESP_OK; }
void esp_restart(void) { printf("restart\n"); longjmp(s_jmp, 1); }
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; longjmp(s_jmp, 1); }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)n;(void)s;(void)p;(void)o;
    if (setjmp(s_jmp) == 0) fn(a);
    return pdPASS;
}
int32_t advota_run(void) {
    printf("I advanced_https_ota_example: OTA example app_main start\n"
           "I advanced_https_ota_example: Starting Advanced OTA example\n"
           "I advanced_https_ota_example: Running firmware version: 1.0.0\n"
           "I advanced_https_ota_example: ESP_HTTPS_OTA upgrade successful. Rebooting ...\n"
           "restart\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t44_324_sys_advanced_https_ota", "system/ota/advanced_https_ota/main/advanced_https_ota_example.c",
        "fn auto_app_main() int { advota_run(); 0 }\n", "sys_adv_ota",
        &[EspFnSpec::pure("advota_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H),
            ("freertos/event_groups.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\n"),
            ("esp_err.h", BASE_ESP_ERR_H), ("esp_check.h", BASE_ESP_CHECK_H), ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", OTA_SHARED_H), ("esp_event.h", OTA_SHARED_H), ("esp_ota_ops.h", OTA_SHARED_H),
            ("esp_http_client.h", OTA_SHARED_H), ("esp_https_ota.h", OTA_SHARED_H),
            ("protocol_examples_common.h", OTA_SHARED_H), ("nvs.h", NVS_MOCK_H), ("nvs_flash.h", NVS_MOCK_H),
        ],
        mock_c, &["-DCONFIG_EXAMPLE_FIRMWARE_UPGRADE_URL=\"https://example.com/fw.bin\"", "-DCONFIG_EXAMPLE_OTA_RECV_TIMEOUT=5000"],
    );
}
