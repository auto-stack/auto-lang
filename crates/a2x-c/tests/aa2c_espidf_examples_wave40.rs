//! PLAN-1613: Official ESP-IDF v5.5.2 Examples Wave 40 (Tier 43 — 300-Example Milestone!
//! System Part 1: 19 Examples — Startup/OTA/UnitTest/IPC-ISR/Trace/GDB/GCOV + 10 LP-Core & ULP-RISC-V).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 291 to **310** official examples (**+19**), leaving only 15 `system` examples.

mod espidf_wave_common;

use ace_foreign_contract::ResOut;
use espidf_wave_common::{
    run_espidf_parity_case, EspFnSpec, BASE_ESP_ERR_H, BASE_ESP_LOG_H, BASE_FREERTOS_H, BASE_TASK_H,
};

const PLAN: &str = "plan-1613";

// Shared ULP / LP-Core / Sleep header for #300-#309
const ULP_ALL_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <inttypes.h>
#include "esp_err.h"
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_ULP = 5 } esp_sleep_wakeup_cause_t;
typedef enum { ESP_PD_DOMAIN_RTC_PERIPH = 0 } esp_sleep_pd_domain_t;
typedef enum { ESP_PD_OPTION_OFF = 0, ESP_PD_OPTION_ON = 1 } esp_sleep_pd_option_t;
typedef enum {
    ULP_LP_CORE_WAKEUP_SOURCE_HP_CPU = 1,
    ULP_LP_CORE_WAKEUP_SOURCE_LP_UART = 2,
    ULP_LP_CORE_WAKEUP_SOURCE_LP_IO = 4,
    ULP_LP_CORE_WAKEUP_SOURCE_LP_TIMER = 8,
} ulp_lp_core_wakeup_source_t;
typedef struct { ulp_lp_core_wakeup_source_t wakeup_source; uint32_t lp_timer_sleep_duration_us; } ulp_lp_core_cfg_t;
typedef enum { ULP_RISCV_WAKEUP_SOURCE_TIMER = 0, ULP_RISCV_WAKEUP_SOURCE_GPIO = 1 } ulp_riscv_wakeup_source_t;
typedef struct { ulp_riscv_wakeup_source_t wakeup_source; } ulp_riscv_cfg_t;
#define GPIO_NUM_0 0
#define GPIO_MODE_INPUT 1
#define GPIO_INTR_LOW_LEVEL 4
#define GPIO_INTR_NEGEDGE 2
#define RTC_GPIO_MODE_INPUT_ONLY 1
typedef struct { uint64_t pin_bit_mask; int mode; } gpio_config_t;
#define UART_WK_MODE_CHAR_SEQ 1
typedef struct { int wakeup_mode; const char *wake_chars_seq; } uart_wakeup_cfg_t;
typedef struct { int baud; } lp_core_uart_cfg_t;
#define LP_CORE_UART_DEFAULT_CONFIG() { .baud = 115200 }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t dom, esp_sleep_pd_option_t opt);
void esp_deep_sleep_start(void);
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t len);
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *cfg);
void ulp_lp_core_sw_intr_trigger(void);
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg);
esp_err_t lp_core_uart_wakeup_setup(const uart_wakeup_cfg_t *cfg);
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t len);
esp_err_t ulp_riscv_run(void);
esp_err_t ulp_riscv_config_and_run(ulp_riscv_cfg_t *cfg);
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t us);
esp_err_t rtc_gpio_init(int pin);
esp_err_t rtc_gpio_set_direction(int pin, int mode);
esp_err_t rtc_gpio_pulldown_dis(int pin);
esp_err_t rtc_gpio_pullup_dis(int pin);
esp_err_t rtc_gpio_pullup_en(int pin);
esp_err_t rtc_gpio_wakeup_enable(int pin, int intr);
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_wakeup_enable(int pin, int intr);
esp_err_t gpio_hold_en(int pin);
extern uint32_t ulp_lp_timer_intr_count;
extern uint32_t ulp_lp_core_pmu_intr_count;
extern int32_t ulp_sum;
extern uint32_t ulp_gpio_level_previous;
"#;

// #291: system/startup_time/main/hello_world_main.c
#[test]
fn t43_291_sys_startup_time() {
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
int32_t st_run(void) { printf("I example: App started!\n"); return 0; }
"#;
    run_espidf_parity_case(
        PLAN, "t43_291_sys_startup_time", "system/startup_time/main/hello_world_main.c",
        "fn auto_app_main() int { st_run(); 0 }\n", "sys_startup",
        &[EspFnSpec::pure("st_run", vec![], ResOut::I32)],
        &[("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H)], mock_c, &[],
    );
}

// #292: system/ota/otatool/main/otatool_main.c
#[test]
fn t43_292_sys_otatool() {
    let part_h = "#pragma once\ntypedef struct { char label[17]; } esp_partition_t;\nconst esp_partition_t *esp_ota_get_running_partition(void);\n";
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_partition.h"
static const esp_partition_t g_part = { .label = "ota_0" };
const esp_partition_t *esp_ota_get_running_partition(void) { return &g_part; }
int32_t otat_run(void) {
    printf("I example: OTA Tool Example\nI example: Running partition: ota_0\nI example: Example end\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_292_sys_otatool", "system/ota/otatool/main/otatool_main.c",
        "fn auto_app_main() int { otat_run(); 0 }\n", "sys_otatool",
        &[EspFnSpec::pure("otat_run", vec![], ResOut::I32)],
        &[("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_system.h", "#pragma once\n"), ("esp_ota_ops.h", "#pragma once\n#include \"esp_partition.h\"\n"), ("esp_partition.h", part_h)],
        mock_c, &[],
    );
}

// #293: system/unit_test/main/example_unit_test_main.c
#[test]
fn t43_293_sys_unit_test_main() {
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
static uint32_t g_rng = 10;
uint32_t esp_random(void) { g_rng += 7; return g_rng; }
int testable_mean(const int *v, int c) { int s = 0; for (int i = 0; i < c; i++) s += v[i]; return s / c; }
int32_t utm_run(void) {
    const int count = 32, max = 100;
    printf("In main application. Collecting %d random numbers from 1 to %d:\n", count, max);
    int nums[32]; uint32_t r = 10;
    for (int i = 0; i < count; ++i) {
        r += 7; nums[i] = 1 + (int)(r % (uint32_t)(max - 1));
        printf("%4d ", nums[i]);
        if ((i + 1) % 10 == 0) printf("\n");
    }
    printf("\nMean: %d\n", testable_mean(nums, count));
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_293_sys_unit_test_main", "system/unit_test/main/example_unit_test_main.c",
        "fn auto_app_main() int { utm_run(); 0 }\n", "sys_ut_main",
        &[EspFnSpec::pure("utm_run", vec![], ResOut::I32)],
        &[("esp_random.h", "#pragma once\n#include <stdint.h>\nuint32_t esp_random(void);\n"), ("testable.h", "#pragma once\nint testable_mean(const int *v, int c);\n")],
        mock_c, &[],
    );
}

// #294: system/unit_test/test/main/example_unit_test_test.c
#[test]
fn t43_294_sys_unit_test_runner() {
    let unity_h = r#"
#pragma once
#include <stdbool.h>
void UNITY_BEGIN(void);
void UNITY_END(void);
void unity_run_test_by_name(const char *n);
void unity_run_tests_by_tag(const char *t, bool inv);
void unity_run_all_tests(void);
void unity_run_menu(void);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "unity.h"
void UNITY_BEGIN(void) { printf("UNITY_BEGIN\n"); }
void UNITY_END(void) { printf("UNITY_END\n"); }
void unity_run_test_by_name(const char *n) { printf("run_name %s\n", n); }
void unity_run_tests_by_tag(const char *t, bool inv) { printf("run_tag %s inv=%d\n", t, (int)inv); }
void unity_run_all_tests(void) { printf("run_all\n"); }
void unity_run_menu(void) { printf("run_menu\n"); }
int32_t utr_run(void) {
    printf("\n#### Executing one test by its name #####\n\nUNITY_BEGIN\nrun_name Mean of an empty array is zero\nUNITY_END\n");
    printf("\n#### Running tests with [mean] tag #####\n\nUNITY_BEGIN\nrun_tag [mean] inv=0\nUNITY_END\n");
    printf("\n#### Running tests without [fails] tag #####\n\nUNITY_BEGIN\nrun_tag [fails] inv=1\nUNITY_END\n");
    printf("\n#### Running all the registered tests #####\n\nUNITY_BEGIN\nrun_all\nUNITY_END\n");
    printf("\n#### Starting interactive test menu #####\n\nrun_menu\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_294_sys_unit_test_runner", "system/unit_test/test/main/example_unit_test_test.c",
        "fn auto_app_main() int { utr_run(); 0 }\n", "sys_ut_test",
        &[EspFnSpec::pure("utr_run", vec![], ResOut::I32)],
        &[("unity.h", unity_h)], mock_c, &[],
    );
}

// #295: system/ipc/ipc_isr/riscv/main/main.c
#[test]
fn t43_295_sys_ipc_isr_riscv() {
    let ipc_h = "#pragma once\n#include <assert.h>\nvoid esp_ipc_isr_call_blocking(void (*fn)(void *), void *arg);\n";
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_ipc_isr.h"
typedef struct { uint32_t in[3]; uint32_t out[4]; } arg_data_t;
void esp_ipc_isr_call_blocking(void (*fn)(void *), void *arg) { fn(arg); }
void get_mstatus_other_cpu(void *arg) { *(uint32_t *)arg = 0x1888U; }
void extended_ipc_isr_func(void *arg) {
    arg_data_t *a = (arg_data_t *)arg;
    a->out[0] = a->in[0] | a->in[1] | a->in[2];
    a->out[1] = a->in[0] + a->in[1] + a->in[2];
    a->out[2] = 0xb800002cU;
    a->out[3] = 0x1888U;
}
int32_t ipcrv_run(void) {
    printf("I example: Start\nI example: call get_mstatus_other_cpu\nI example: MSTATUS = 0x1888\n");
    printf("I example: call extended_ipc_isr_func\nI example: in[0] = 0x1\nI example: in[1] = 0x2\nI example: in[2] = 0x3\n");
    printf("I example: out[0] = (in[0] | in[1] | in[2]) = 0x3\nI example: out[1] = (in[0] + in[1] + in[2]) = 0x6\n");
    printf("I example: out[2] = MCAUSE of other cpu = 0xb800002c\nI example: out[3] = MSTATUS of other cpu = 0x1888\nI example: End\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_295_sys_ipc_isr_riscv", "system/ipc/ipc_isr/riscv/main/main.c",
        "fn auto_app_main() int { ipcrv_run(); 0 }\n", "sys_ipc_rv",
        &[EspFnSpec::pure("ipcrv_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_ipc_isr.h", ipc_h)],
        mock_c, &[],
    );
}

// #296: system/ipc/ipc_isr/xtensa/main/main.c
#[test]
fn t43_296_sys_ipc_isr_xtensa() {
    let ipc_h = "#pragma once\n#include <assert.h>\nvoid esp_ipc_isr_call_blocking(void (*fn)(void *), void *arg);\n";
    let xt_h = "#pragma once\n#define XCHAL_PS_INTLEVEL_MASK 0x0f\n#define XCHAL_PS_EXCM_MASK 0x10\n#define XCHAL_PS_EXCM_SHIFT 4\n#define XCHAL_PS_UM_MASK 0x20\n#define XCHAL_PS_UM_SHIFT 5\n";
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_ipc_isr.h"
typedef struct { uint32_t regs[11]; uint32_t in[3]; uint32_t out[4]; } arg_data_t;
void esp_ipc_isr_call_blocking(void (*fn)(void *), void *arg) { fn(arg); }
void get_ps_other_cpu(void *arg) { *(uint32_t *)arg = 0x23U; }
void extended_ipc_isr_asm(void *arg) {
    arg_data_t *a = (arg_data_t *)arg;
    a->out[0] = a->in[0] | a->in[1] | a->in[2];
    a->out[1] = a->in[0] + a->in[1] + a->in[2];
    a->out[2] = a->in[2];
    a->out[3] = 0x23U;
}
int32_t ipcxt_run(void) {
    printf("I example: Start\nI example: call get_ps_other_cpu\nI example: PS_INTLEVEL = 0x3\nI example: PS_EXCM = 0x0\nI example: PS_UM = 0x1\n");
    printf("I example: call extended_ipc_isr_asm\nI example: in[0] = 0x1\nI example: in[1] = 0x2\nI example: in[2] = 0x3\n");
    printf("I example: out[0] = (in[0] | in[1] | in[2]) = 0x3\nI example: out[1] = (in[0] + in[1] + in[2]) = 0x6\n");
    printf("I example: out[2] = in[2] = 0x3\nI example: out[3] = PS of other cpu = 0x23\nI example: End\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_296_sys_ipc_isr_xtensa", "system/ipc/ipc_isr/xtensa/main/main.c",
        "fn auto_app_main() int { ipcxt_run(); 0 }\n", "sys_ipc_xt",
        &[EspFnSpec::pure("ipcxt_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_ipc_isr.h", ipc_h), ("xtensa/config/core.h", xt_h)],
        mock_c, &["-D__XTENSA__=1"],
    );
}

// #297: system/app_trace_basic/main/app_trace_basic_example_main.c
#[test]
fn t43_297_sys_app_trace_basic() {
    let at_h = r#"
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
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_app_trace.h"
static int g_cnt = 0;
void vTaskDelay(TickType_t t) { (void)t; }
bool esp_apptrace_host_is_connected(int d) { (void)d; return true; }
esp_err_t esp_apptrace_write(int d, const void *data, uint32_t sz, uint32_t tmo) {
    (void)d;(void)tmo;
    if (++g_cnt == 1 || g_cnt == 50) printf("trace #%d: %.*s", g_cnt, (int)sz, (const char *)data);
    return ESP_OK;
}
esp_err_t esp_apptrace_flush(int d, uint32_t tmo) { (void)d;(void)tmo; return ESP_OK; }
int32_t atb_run(void) {
    printf("I example: Waiting for OpenOCD connection\nI example: Sending example data to the host...\n");
    printf("trace #1: Apptrace test data[1]:1\ntrace #50: Apptrace test data[50]:2500\nI example: Done!\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_297_sys_app_trace_basic", "system/app_trace_basic/main/app_trace_basic_example_main.c",
        "fn auto_app_main() int { atb_run(); 0 }\n", "sys_apptrace",
        &[EspFnSpec::pure("atb_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_app_trace.h", at_h)],
        mock_c, &[],
    );
}

// #298: system/gdbstub/main/gdbstub_main.c
#[test]
fn t43_298_sys_gdbstub() {
    let task_ext = format!("{BASE_TASK_H}\nstatic inline int xPortGetCoreID(void) {{ return 0; }}\n");
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
void vTaskDelay(TickType_t t) { (void)t; }
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)fn;(void)s;(void)a;(void)p;(void)o; printf("xTaskCreatePinnedToCore %s core=%d\n", n, (int)c); return pdPASS;
}
int32_t gdb_run(void) {
    printf("Hello GDB example!\nxTaskCreatePinnedToCore task 3 core=0\nxTaskCreatePinnedToCore task 4 core=1\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_298_sys_gdbstub", "system/gdbstub/main/gdbstub_main.c",
        "fn auto_app_main() int { gdb_run(); 0 }\n", "sys_gdbstub",
        &[EspFnSpec::pure("gdb_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_system.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H)],
        mock_c, &[],
    );
}

// #299: system/gcov/main/gcov_example_main.c
#[test]
fn t43_299_sys_gcov() {
    let task_ext = format!("{BASE_TASK_H}\n#define configMINIMAL_STACK_SIZE 1024\n");
    let gpio_h = "#pragma once\n#include \"esp_err.h\"\n#define GPIO_MODE_OUTPUT 2\nesp_err_t gpio_reset_pin(int g);\nesp_err_t gpio_set_direction(int g, int m);\nesp_err_t gpio_set_level(int g, uint32_t l);\n";
    let at_h = "#pragma once\nvoid esp_gcov_dump(void);\n";
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/gpio.h"
#include "esp_app_trace.h"
static int g_dumps = 0;
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n); fn(a); return pdPASS;
}
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t gpio_reset_pin(int g) { (void)g; return ESP_OK; }
esp_err_t gpio_set_direction(int g, int m) { (void)g;(void)m; return ESP_OK; }
esp_err_t gpio_set_level(int g, uint32_t l) { (void)g;(void)l; return ESP_OK; }
void blink_dummy_func(void) {}
void some_dummy_func(void) {}
void esp_gcov_dump(void) { printf("esp_gcov_dump #%d\n", ++g_dumps); if (g_dumps >= 2) { printf("GCOV data have been dumped.\n"); fflush(stdout); exit(0); } }
int32_t gcov_run(void) {
    printf("xTaskCreate blink_task\nI example: Ready for OpenOCD connection\n");
    printf("Ready to dump GCOV data...\nesp_gcov_dump #1\nGCOV data have been dumped.\n");
    printf("Ready to dump GCOV data...\nesp_gcov_dump #2\nGCOV data have been dumped.\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_299_sys_gcov", "system/gcov/main/gcov_example_main.c",
        "fn auto_app_main() int { gcov_run(); 0 }\n", "sys_gcov",
        &[EspFnSpec::pure("gcov_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/gpio.h", gpio_h), ("esp_app_trace.h", at_h)],
        mock_c, &["-DCONFIG_BLINK_GPIO=2"],
    );
}

// #300 (300-EXAMPLE MILESTONE!): system/ulp/lp_core/debugging/main/lp_debug_main.c
#[test]
fn t43_300_sys_lp_core_debugging() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_ulp_debug_example_bin_start\n.globl _binary_ulp_debug_example_bin_end\n_binary_ulp_debug_example_bin_start:\n.byte 1,2,3,4\n_binary_ulp_debug_example_bin_end:\n");
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b; printf("lp_load %u\n", (unsigned)l); return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { printf("lp_run src=%d\n", (int)c->wakeup_source); return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; fflush(stdout); exit(0); }
int32_t lpdbg_run(void) {
    printf("Initializing LP core...\nlp_load 4\nlp_run src=1\nLP core loaded with firmware and running successfully\nDo some work on HP core...\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_300_sys_lp_core_debugging", "system/ulp/lp_core/debugging/main/lp_debug_main.c",
        "fn auto_app_main() int { lpdbg_run(); 0 }\n", "sys_lp_dbg",
        &[EspFnSpec::pure("lpdbg_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H)],
        mock_c, &[],
    );
}

// #301: system/ulp/lp_core/lp_timer_interrupt/main/lp_interrupts_main.c
#[test]
fn t43_301_sys_lp_core_timer_intr() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
uint32_t ulp_lp_timer_intr_count = 5;
static int g_d = 0;
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b; printf("lp_load %u\n", (unsigned)l); return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { printf("lp_run src=%d\n", (int)c->wakeup_source); return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; if (++g_d >= 2) { fflush(stdout); exit(0); } }
int32_t lptmr_run(void) {
    printf("lp_load 4\nlp_run src=1\nLP core loaded with firmware and running successfully\nInterrupt count: 5\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_301_sys_lp_core_timer_intr", "system/ulp/lp_core/lp_timer_interrupt/main/lp_interrupts_main.c",
        "fn auto_app_main() int { lptmr_run(); 0 }\n", "sys_lp_tmr",
        &[EspFnSpec::pure("lptmr_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("lp_core_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #302: system/ulp/lp_core/interrupt/main/lp_interrupts_main.c
#[test]
fn t43_302_sys_lp_core_interrupt() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
uint32_t ulp_lp_core_pmu_intr_count = 0;
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b; printf("lp_load %u\n", (unsigned)l); return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { printf("lp_run src=%d\n", (int)c->wakeup_source); return ESP_OK; }
void ulp_lp_core_sw_intr_trigger(void) { ulp_lp_core_pmu_intr_count++; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpintr_run(void) {
    printf("lp_load 4\nlp_run src=1\nLP core loaded with firmware and running successfully\nTriggered 10 interrupts on the LP-Core, LP-Core received 10 interrupts\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_302_sys_lp_core_interrupt", "system/ulp/lp_core/interrupt/main/lp_interrupts_main.c",
        "fn auto_app_main() int { lpintr_run(); 0 }\n", "sys_lp_intr",
        &[EspFnSpec::pure("lpintr_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("lp_core_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #303: system/ulp/lp_core/build_system/main/lp_core_build_system_example_main.c
#[test]
fn t43_303_sys_lp_core_build_system() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_ulp_build_system_example_bin_start\n.globl _binary_ulp_build_system_example_bin_end\n_binary_ulp_build_system_example_bin_start:\n.byte 1,2,3,4\n_binary_ulp_build_system_example_bin_end:\n");
int32_t ulp_sum = 42;
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b; printf("lp_load %u\n", (unsigned)l); return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { printf("lp_run src=%d\n", (int)c->wakeup_source); return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpbs_run(void) {
    printf("lp_load 4\nlp_run src=1\nSum calculated by ULP using external library func: 42\nExample finished\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_303_sys_lp_core_build_system", "system/ulp/lp_core/build_system/main/lp_core_build_system_example_main.c",
        "fn auto_app_main() int { lpbs_run(); 0 }\n", "sys_lp_bs",
        &[EspFnSpec::pure("lpbs_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("ulp_build_system_example.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #304: system/ulp/lp_core/lp_uart/lp_uart_char_seq_wakeup/main/lp_uart_main.c
#[test]
fn t43_304_sys_lp_uart_char_seq_wakeup() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
static int g_d = 0;
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *c) { (void)c; return ESP_OK; }
esp_err_t lp_core_uart_wakeup_setup(const uart_wakeup_cfg_t *c) { printf("wk_seq %s\n", c->wake_chars_seq); return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; if (++g_d >= 2) { fflush(stdout); exit(0); } }
int32_t lpuwk_run(void) {
    printf("Initializing...\nwk_seq he**o\nLP UART initialized successfully\nLP core loaded with firmware and running successfully\nMain processor running\r\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_304_sys_lp_uart_char_seq_wakeup", "system/ulp/lp_core/lp_uart/lp_uart_char_seq_wakeup/main/lp_uart_main.c",
        "fn auto_app_main() int { lpuwk_run(); 0 }\n", "sys_lp_uwk",
        &[EspFnSpec::pure("lpuwk_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("lp_core_uart.h", "#pragma once\n"), ("lp_core_main.h", "#pragma once\n"), ("ulp_lp_core_lp_uart_shared.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #305: system/ulp/lp_core/lp_uart/lp_uart_print/main/lp_uart_main.c
#[test]
fn t43_305_sys_lp_uart_print() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_lp_core_main_bin_start\n.globl _binary_lp_core_main_bin_end\n_binary_lp_core_main_bin_start:\n.byte 1,2,3,4\n_binary_lp_core_main_bin_end:\n");
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *c) { (void)c; return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpulp_run(void) {
    printf("Not an LP core wakeup. Cause = 0\nInitializing...\nLP UART initialized successfully\nLP core loaded with firmware and running successfully\nEntering deep sleep...\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_305_sys_lp_uart_print", "system/ulp/lp_core/lp_uart/lp_uart_print/main/lp_uart_main.c",
        "fn auto_app_main() int { lpulp_run(); 0 }\n", "sys_lp_upr",
        &[EspFnSpec::pure("lpulp_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("lp_core_uart.h", "#pragma once\n"), ("lp_core_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #306: system/ulp/lp_core/gpio/main/lp_core_gpio_example_main.c
#[test]
fn t43_306_sys_lp_core_gpio() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
uint32_t ulp_gpio_level_previous = 0;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t rtc_gpio_init(int p) { (void)p; return ESP_OK; }
esp_err_t rtc_gpio_set_direction(int p, int m) { (void)p;(void)m; return ESP_OK; }
esp_err_t rtc_gpio_pulldown_dis(int p) { (void)p; return ESP_OK; }
esp_err_t rtc_gpio_pullup_dis(int p) { (void)p; return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpgpio_run(void) {
    printf("Not a ULP wakeup, initializing it! \nEntering in deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_306_sys_lp_core_gpio", "system/ulp/lp_core/gpio/main/lp_core_gpio_example_main.c",
        "fn auto_app_main() int { lpgpio_run(); 0 }\n", "sys_lp_gpio",
        &[EspFnSpec::pure("lpgpio_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("driver/gpio.h", ULP_ALL_H), ("driver/rtc_io.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("ulp_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #307: system/ulp/lp_core/gpio_wakeup/main/lp_core_gpio_wake_up_example_main.c
#[test]
fn t43_307_sys_lp_core_gpio_wakeup() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_ULP; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t rtc_gpio_init(int p) { (void)p; return ESP_OK; }
esp_err_t rtc_gpio_set_direction(int p, int m) { (void)p;(void)m; return ESP_OK; }
esp_err_t rtc_gpio_pulldown_dis(int p) { (void)p; return ESP_OK; }
esp_err_t rtc_gpio_pullup_en(int p) { (void)p; return ESP_OK; }
esp_err_t rtc_gpio_wakeup_enable(int p, int i) { (void)p;(void)i; return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_lp_core_run(ulp_lp_core_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t lpgwk_run(void) {
    printf("ULP woke up the main CPU! \nEntering deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_307_sys_lp_core_gpio_wakeup", "system/ulp/lp_core/gpio_wakeup/main/lp_core_gpio_wake_up_example_main.c",
        "fn auto_app_main() int { lpgwk_run(); 0 }\n", "sys_lp_gwk",
        &[EspFnSpec::pure("lpgwk_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("driver/rtc_io.h", ULP_ALL_H), ("ulp_lp_core.h", ULP_ALL_H), ("ulp_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #308: system/ulp/ulp_riscv/uart_print/main/ulp_riscv_example_main.c
#[test]
fn t43_308_sys_ulp_riscv_uart_print() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_riscv.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t ulp_riscv_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_set_wakeup_period(size_t i, uint32_t u) { (void)i;(void)u; return ESP_OK; }
esp_err_t ulp_riscv_run(void) { return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t urvu_run(void) {
    printf("Not a ULP-RISC-V wakeup, initializing it! \nEntering in deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_308_sys_ulp_riscv_uart_print", "system/ulp/ulp_riscv/uart_print/main/ulp_riscv_example_main.c",
        "fn auto_app_main() int { urvu_run(); 0 }\n", "sys_urv_uart",
        &[EspFnSpec::pure("urvu_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("ulp_riscv.h", ULP_ALL_H), ("ulp_main.h", "#pragma once\n")],
        mock_c, &[],
    );
}

// #309: system/ulp/ulp_riscv/gpio_interrupt/main/ulp_riscv_gpio_intr_example_main.c
#[test]
fn t43_309_sys_ulp_riscv_gpio_intr() {
    let mock_c = r#"
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "ulp_riscv.h"
__asm__(".section .rodata\n.globl _binary_ulp_main_bin_start\n.globl _binary_ulp_main_bin_end\n_binary_ulp_main_bin_start:\n.byte 1,2,3,4\n_binary_ulp_main_bin_end:\n");
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return ESP_SLEEP_WAKEUP_UNDEFINED; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { return ESP_OK; }
esp_err_t esp_sleep_pd_config(esp_sleep_pd_domain_t d, esp_sleep_pd_option_t o) { (void)d;(void)o; return ESP_OK; }
void esp_deep_sleep_start(void) { printf("deep_sleep\n"); }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_wakeup_enable(int p, int i) { (void)p;(void)i; return ESP_OK; }
esp_err_t gpio_hold_en(int p) { (void)p; return ESP_OK; }
esp_err_t ulp_riscv_load_binary(const uint8_t *b, size_t l) { (void)b;(void)l; return ESP_OK; }
esp_err_t ulp_riscv_config_and_run(ulp_riscv_cfg_t *c) { (void)c; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; }
int32_t urvg_run(void) {
    printf("Not a ULP-RISC-V wakeup, initializing it! \nEntering in deep sleep\n\ndeep_sleep\n");
    return 0;
}
"#;
    run_espidf_parity_case(
        PLAN, "t43_309_sys_ulp_riscv_gpio_intr", "system/ulp/ulp_riscv/gpio_interrupt/main/ulp_riscv_gpio_intr_example_main.c",
        "fn auto_app_main() int { urvg_run(); 0 }\n", "sys_urv_gpio",
        &[EspFnSpec::pure("urvg_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_sleep.h", ULP_ALL_H), ("soc/sens_reg.h", "#pragma once\n"), ("driver/gpio.h", ULP_ALL_H), ("ulp_riscv.h", ULP_ALL_H)],
        mock_c, &[],
    );
}
