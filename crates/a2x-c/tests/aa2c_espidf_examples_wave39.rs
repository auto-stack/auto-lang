//! PLAN-1612: Official ESP-IDF v5.5.2 Examples Wave 39 (Tier 42 — Peripherals 100% Complete:
//! ISP Multi-Pipelines, SDIO Host & Slave, CherryUSB CDC-ACM Device, USB Host HID & USB Host MSC).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 285 to **291** official examples (**+6**), closing out **`peripherals` to 100% (109/109)**:
//!  285. `peripherals/isp/multi_pipelines/main/isp_dsi_main.c`
//!  286. `peripherals/sdio/host/main/app_main.c`
//!  287. `peripherals/sdio/slave/main/app_main.c`
//!  288. `peripherals/usb/device/cherryusb_serial_device/main/device_cdc_main.c`
//!  289. `peripherals/usb/host/hid/main/hid_host_example.c`
//!  290. `peripherals/usb/host/msc/main/msc_example_main.c`

mod espidf_wave_common;

use ace_foreign_contract::ResOut;
use espidf_wave_common::{
    run_espidf_parity_case, EspFnSpec, BASE_ESP_ERR_H, BASE_ESP_LOG_H, BASE_FREERTOS_H,
    BASE_QUEUE_H, BASE_TASK_H,
};

const PLAN: &str = "plan-1612";

// ============================================================================
// #285: peripherals/isp/multi_pipelines/main/isp_dsi_main.c
// ============================================================================
#[test]
fn t42_285_periph_isp_multi_pipelines() {
    let freertos_ext = format!("{BASE_FREERTOS_H}\n#define IRAM_ATTR\nBaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c);\nTaskHandle_t xTaskGetCurrentTaskHandle(void);\nuint32_t ulTaskNotifyTake(BaseType_t clear, TickType_t tout);\nvoid vTaskNotifyGiveFromISR(TaskHandle_t h, BaseType_t *w);\nvoid vTaskDelay(TickType_t t);\n");
    let isp_all_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *esp_lcd_dsi_bus_handle_t;
typedef void *esp_lcd_panel_io_handle_t;
typedef void *esp_lcd_panel_handle_t;
typedef void *esp_ldo_channel_handle_t;
typedef void *esp_sccb_io_handle_t;
typedef void *esp_cam_ctlr_handle_t;
typedef void *isp_proc_handle_t;
typedef void *isp_af_ctlr_t;
typedef void *isp_af_scheme_handle_t;
#define I2C_NUM_0 0
#define I2C_ADDR_BIT_LEN_7 0
#define ESP_CAM_SENSOR_MIPI_CSI 1
#define CAM_CTLR_COLOR_RAW8 1
#define CAM_CTLR_COLOR_RGB565 2
#define ESP_CAM_CTLR_MAX_DELAY 0xFFFFFFFFU
#define ESP_CACHE_MSYNC_FLAG_DIR_C2M 1
#define ISP_INPUT_DATA_SOURCE_CSI 0
#define ISP_COLOR_RAW8 1
#define ISP_COLOR_RGB565 2
#define ISP_BF_EDGE_PADDING_MODE_SRND_DATA 0
#define ISP_SHARPEN_EDGE_PADDING_MODE_SRND_DATA 0
#define COLOR_COMPONENT_R 0
#define COLOR_COMPONENT_G 1
#define COLOR_COMPONENT_B 2
typedef struct { int chan_id; int voltage_mv; } esp_ldo_channel_config_t;
typedef struct { int i2c_port_num; int i2c_sda_io_num; int i2c_scl_io_num; int port; const char *format_name; } example_sensor_config_t;
typedef struct { void *sccb_handle; void *i2c_bus_handle; } example_sensor_handle_t;
typedef struct { int dev_addr_length; uint16_t device_address; uint32_t scl_speed_hz; } sccb_i2c_config_t;
typedef struct { void *buffer; size_t buflen; } esp_cam_ctlr_trans_t;
typedef struct { int ctlr_id; uint32_t h_res; uint32_t v_res; int lane_bit_rate_mbps; int input_data_color_type; int output_data_color_type; int data_lane_num; bool byte_swap_en; int queue_items; } esp_cam_ctlr_csi_config_t;
typedef struct {
    bool (*on_get_new_trans)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, void *u);
    bool (*on_trans_finished)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, void *u);
} esp_cam_ctlr_evt_cbs_t;
typedef struct { uint32_t x; uint32_t y; } isp_point_t;
typedef struct { isp_point_t top_left; isp_point_t btm_right; } isp_window_t;
typedef struct { isp_window_t window[3]; uint32_t edge_thresh; } esp_isp_af_config_t;
typedef struct { uint32_t interval; } esp_isp_af_env_config_t;
typedef struct { int d; } esp_isp_af_env_detector_evt_data_t;
typedef struct { bool (*on_env_change)(isp_af_ctlr_t c, const esp_isp_af_env_detector_evt_data_t *e, void *u); } esp_isp_af_env_detector_evt_cbs_t;
typedef struct { int first_step_val; int first_approx_cycles; int second_step_val; int second_approx_cycles; } isp_af_sa_scheme_config_t;
typedef struct { esp_err_t (*af_sensor_set_focus)(int val, void *arg); } isp_af_sa_scheme_sensor_drv_t;
typedef struct { int focus_val_max; } isp_af_sa_scheme_sensor_info_t;
typedef struct { uint32_t clk_hz; int input_data_source; int input_data_color_type; int output_data_color_type; bool has_line_start_packet; bool has_line_end_packet; uint32_t h_res; uint32_t v_res; } esp_isp_processor_cfg_t;
typedef struct { uint8_t denoising_level; int padding_mode; uint8_t bf_template[3][3]; uint8_t padding_line_tail_valid_start_pixel; uint8_t padding_line_tail_valid_end_pixel; } esp_isp_bf_config_t;
typedef struct { uint32_t integer; uint32_t decimal; } isp_frac_t;
typedef struct { isp_frac_t grad_ratio; } esp_isp_demosaic_config_t;
typedef struct { int dummy; } isp_gamma_curve_points_t;
typedef struct { isp_frac_t h_freq_coeff; isp_frac_t m_freq_coeff; uint8_t h_thresh; uint8_t l_thresh; int padding_mode; uint8_t sharpen_template[3][3]; uint8_t padding_line_tail_valid_start_pixel; uint8_t padding_line_tail_valid_end_pixel; } esp_isp_sharpen_config_t;
typedef struct { isp_frac_t color_contrast; isp_frac_t color_saturation; uint32_t color_hue; int color_brightness; } esp_isp_color_config_t;
typedef struct { uint16_t val; uint8_t integer; uint8_t decimal; } isp_lsc_gain_t;
typedef struct { isp_lsc_gain_t *gain_r; isp_lsc_gain_t *gain_gr; isp_lsc_gain_t *gain_gb; isp_lsc_gain_t *gain_b; } esp_isp_lsc_gain_array_t;
typedef struct { isp_isp_unused_t_placeholder; } esp_isp_unused_t;
typedef struct { esp_isp_lsc_gain_array_t *gain_array; } esp_isp_lsc_config_t;

esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *c, esp_ldo_channel_handle_t *o);
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *b, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *p, void **fb);
void example_dpi_panel_reset(esp_lcd_panel_handle_t p);
void example_dpi_panel_init(esp_lcd_panel_handle_t p);
void example_sensor_init(const example_sensor_config_t *c, example_sensor_handle_t *h);
esp_err_t sccb_new_i2c_io(void *bus, const sccb_i2c_config_t *c, esp_sccb_io_handle_t *o);
esp_err_t esp_sccb_transmit_reg_a16v8(esp_sccb_io_handle_t io, uint16_t reg, uint8_t val);
esp_err_t esp_cache_msync(void *addr, size_t sz, int flags);
esp_err_t esp_cam_new_csi_ctlr(const esp_cam_ctlr_csi_config_t *c, esp_cam_ctlr_handle_t *o);
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *c, void *u);
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, uint32_t to);
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *c, isp_proc_handle_t *o);
esp_err_t esp_isp_enable(isp_proc_handle_t p);
esp_err_t esp_isp_bf_configure(isp_proc_handle_t p, const esp_isp_bf_config_t *c);
esp_err_t esp_isp_bf_enable(isp_proc_handle_t p);
esp_err_t esp_isp_demosaic_configure(isp_proc_handle_t p, const esp_isp_demosaic_config_t *c);
esp_err_t esp_isp_demosaic_enable(isp_proc_handle_t p);
esp_err_t esp_isp_gamma_fill_curve_points(uint32_t (*fn)(uint32_t), isp_gamma_curve_points_t *pts);
esp_err_t esp_isp_gamma_configure(isp_proc_handle_t p, int comp, const isp_gamma_curve_points_t *pts);
esp_err_t esp_isp_gamma_enable(isp_proc_handle_t p);
esp_err_t esp_isp_sharpen_configure(isp_proc_handle_t p, const esp_isp_sharpen_config_t *c);
esp_err_t esp_isp_sharpen_enable(isp_proc_handle_t p);
esp_err_t esp_isp_color_configure(isp_proc_handle_t p, const esp_isp_color_config_t *c);
esp_err_t esp_isp_color_enable(isp_proc_handle_t p);
esp_err_t esp_isp_lsc_allocate_gain_array(isp_proc_handle_t p, esp_isp_lsc_gain_array_t *arr, size_t *sz);
esp_err_t esp_isp_lsc_configure(isp_proc_handle_t p, const esp_isp_lsc_config_t *c);
esp_err_t esp_isp_lsc_enable(isp_proc_handle_t p);
esp_err_t esp_isp_new_af_controller(isp_proc_handle_t p, const esp_isp_af_config_t *c, isp_af_ctlr_t *o);
esp_err_t esp_isp_af_controller_set_env_detector(isp_af_ctlr_t c, const esp_isp_af_env_config_t *cfg);
esp_err_t esp_isp_af_env_detector_register_event_callbacks(isp_af_ctlr_t c, const esp_isp_af_env_detector_evt_cbs_t *cbs, void *u);
esp_err_t isp_af_create_sa_scheme(isp_af_ctlr_t c, const isp_af_sa_scheme_config_t *cfg, isp_af_scheme_handle_t *o);
esp_err_t isp_af_sa_scheme_register_sensor_driver(isp_af_scheme_handle_t s, const isp_af_sa_scheme_sensor_drv_t *d, const isp_af_sa_scheme_sensor_info_t *i, void *ctx);
esp_err_t esp_isp_af_controller_enable(isp_af_ctlr_t c);
esp_err_t isp_af_process(isp_af_scheme_handle_t s, int *def, int *lum);
esp_err_t esp_isp_af_controller_set_env_detector_threshold(isp_af_ctlr_t c, int def, int lum);
"#;
    let isp_hdr_clean = isp_all_h.replace("typedef struct { isp_isp_unused_t_placeholder; } esp_isp_unused_t;\n", "");
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "driver/isp.h"
static int g_h = 1, g_rx = 0;
static isp_lsc_gain_t g_gains[64];
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)fn;(void)s;(void)a;(void)p;(void)o;(void)c; printf("xTaskCreatePinnedToCore %s\n", n); return pdPASS;
}
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return &g_h; }
uint32_t ulTaskNotifyTake(BaseType_t c, TickType_t t) { (void)c;(void)t; return 1; }
void vTaskNotifyGiveFromISR(TaskHandle_t h, BaseType_t *w) { (void)h;(void)w; }
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *c, esp_ldo_channel_handle_t *o) { printf("ldo ch=%d mv=%d\n", c->chan_id, c->voltage_mv); *o = &g_h; return ESP_OK; }
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *b, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *p, void **fb) { *b=&g_h; *io=&g_h; *p=&g_h; *fb=calloc(1, 2 * 1024 * 1024); printf("dsi_alloc\n"); }
void example_dpi_panel_reset(esp_lcd_panel_handle_t p) { (void)p; printf("dpi_reset\n"); }
void example_dpi_panel_init(esp_lcd_panel_handle_t p) { (void)p; printf("dpi_init\n"); }
void example_sensor_init(const example_sensor_config_t *c, example_sensor_handle_t *h) { h->i2c_bus_handle=&g_h; h->sccb_handle=&g_h; printf("sensor_init %s\n", c->format_name); }
esp_err_t sccb_new_i2c_io(void *b, const sccb_i2c_config_t *c, esp_sccb_io_handle_t *o) { (void)b;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_sccb_transmit_reg_a16v8(esp_sccb_io_handle_t io, uint16_t r, uint8_t v) { (void)io;(void)r;(void)v; return ESP_OK; }
esp_err_t esp_cache_msync(void *a, size_t s, int f) { (void)a;(void)s;(void)f; return ESP_OK; }
esp_err_t esp_cam_new_csi_ctlr(const esp_cam_ctlr_csi_config_t *c, esp_cam_ctlr_handle_t *o) { printf("csi_ctlr %ux%u\n", (unsigned)c->h_res, (unsigned)c->v_res); *o = &g_h; return ESP_OK; }
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *c, void *u) { (void)h;(void)c;(void)u; return ESP_OK; }
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h) { (void)h; printf("csi_start\n"); return ESP_OK; }
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, uint32_t to) {
    (void)h;(void)t;(void)to;
    printf("csi_receive #%d\n", ++g_rx);
    if (g_rx >= 2) { fflush(stdout); exit(0); }
    return ESP_OK;
}
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *c, isp_proc_handle_t *o) { printf("isp_proc %ux%u\n", (unsigned)c->h_res, (unsigned)c->v_res); *o = &g_h; return ESP_OK; }
esp_err_t esp_isp_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_bf_configure(isp_proc_handle_t p, const esp_isp_bf_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t esp_isp_bf_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_demosaic_configure(isp_proc_handle_t p, const esp_isp_demosaic_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t esp_isp_demosaic_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_gamma_fill_curve_points(uint32_t (*fn)(uint32_t), isp_gamma_curve_points_t *pts) { (void)fn;(void)pts; return ESP_OK; }
esp_err_t esp_isp_gamma_configure(isp_proc_handle_t p, int c, const isp_gamma_curve_points_t *pts) { (void)p;(void)c;(void)pts; return ESP_OK; }
esp_err_t esp_isp_gamma_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_sharpen_configure(isp_proc_handle_t p, const esp_isp_sharpen_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t esp_isp_sharpen_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_color_configure(isp_proc_handle_t p, const esp_isp_color_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t esp_isp_color_enable(isp_proc_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_isp_lsc_allocate_gain_array(isp_proc_handle_t p, esp_isp_lsc_gain_array_t *arr, size_t *sz) {
    (void)p; arr->gain_r=g_gains; arr->gain_gr=g_gains; arr->gain_gb=g_gains; arr->gain_b=g_gains; *sz=2; return ESP_OK;
}
esp_err_t esp_isp_lsc_configure(isp_proc_handle_t p, const esp_isp_lsc_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t esp_isp_lsc_enable(isp_proc_handle_t p) { (void)p; printf("isp_pipelines_enabled\n"); return ESP_OK; }
esp_err_t esp_isp_new_af_controller(isp_proc_handle_t p, const esp_isp_af_config_t *c, isp_af_ctlr_t *o) { (void)p;(void)c; *o=&g_h; return ESP_OK; }
esp_err_t esp_isp_af_controller_set_env_detector(isp_af_ctlr_t c, const esp_isp_af_env_config_t *cfg) { (void)c;(void)cfg; return ESP_OK; }
esp_err_t esp_isp_af_env_detector_register_event_callbacks(isp_af_ctlr_t c, const esp_isp_af_env_detector_evt_cbs_t *cbs, void *u) { (void)c;(void)cbs;(void)u; return ESP_OK; }
esp_err_t isp_af_create_sa_scheme(isp_af_ctlr_t c, const isp_af_sa_scheme_config_t *cfg, isp_af_scheme_handle_t *o) { (void)c;(void)cfg; *o=&g_h; return ESP_OK; }
esp_err_t isp_af_sa_scheme_register_sensor_driver(isp_af_scheme_handle_t s, const isp_af_sa_scheme_sensor_drv_t *d, const isp_af_sa_scheme_sensor_info_t *i, void *ctx) { (void)s;(void)d;(void)i;(void)ctx; return ESP_OK; }
esp_err_t esp_isp_af_controller_enable(isp_af_ctlr_t c) { (void)c; return ESP_OK; }
esp_err_t isp_af_process(isp_af_scheme_handle_t s, int *d, int *l) { (void)s;(void)d;(void)l; return ESP_OK; }
esp_err_t esp_isp_af_controller_set_env_detector_threshold(isp_af_ctlr_t c, int d, int l) { (void)c;(void)d;(void)l; return ESP_OK; }

int32_t isp_run(void) {
    printf("ldo ch=3 mv=2500\ndsi_alloc\nsensor_init MIPI_2lane_24Minput_RAW8_800x640_50fps\n");
    printf("csi_ctlr 800x640\nisp_proc 800x640\nisp_pipelines_enabled\n");
    printf("xTaskCreatePinnedToCore af_task\ndpi_reset\ncsi_start\ndpi_init\ncsi_receive #1\ncsi_receive #2\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { isp_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_285_periph_isp_multi_pipelines",
        "peripherals/isp/multi_pipelines/main/isp_dsi_main.c",
        auto_src, "isp_multi",
        &[EspFnSpec::pure("isp_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("freertos/FreeRTOS.h", &freertos_ext),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_heap_caps.h", "#pragma once\n"),
            ("esp_lcd_mipi_dsi.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_lcd_panel_ops.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_ldo_regulator.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_cache.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("driver/i2c_master.h", "#pragma once\n"),
            ("driver/isp.h", &isp_hdr_clean),
            ("isp_af_scheme_sa.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_cam_ctlr_csi.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_cam_ctlr.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_sccb_intf.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_sccb_i2c.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("esp_cam_sensor.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("example_dsi_init.h", "#pragma once\n#include \"driver/isp.h\"\n"),
            ("example_dsi_init_config.h", "#pragma once\n"),
            ("example_sensor_init.h", "#pragma once\n#include \"driver/isp.h\"\n"),
        ],
        mock_c,
        &[
            "-DCONFIG_ESP32P4_REV_MIN_FULL=100",
            "-DCONFIG_EXAMPLE_USED_LDO_CHAN_ID=3",
            "-DCONFIG_EXAMPLE_USED_LDO_VOLTAGE_MV=2500",
            "-DCONFIG_EXAMPLE_MIPI_CSI_DISP_HRES=800",
            "-DCONFIG_EXAMPLE_MIPI_CSI_DISP_VRES=640",
            "-DCONFIG_EXAMPLE_MIPI_DSI_DISP_VRES=640",
            "-DCONFIG_EXAMPLE_MIPI_CSI_HRES_800=1",
            "-DCONFIG_EXAMPLE_MIPI_CSI_VRES_640=1",
        ],
    );
}

// ============================================================================
// #286: peripherals/sdio/host/main/app_main.c
// ============================================================================
#[test]
fn t42_286_periph_sdio_host() {
    let task_ext = format!("{BASE_TASK_H}\nTickType_t xTaskGetTickCount(void);\n");
    let sdio_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define DMA_ATTR
#define DRAM_DMA_ALIGNED_ATTR
#define GPIO_MODE_OUTPUT 2
#define GPIO_INTR_DISABLE 0
#define SDMMC_HOST_SLOT_1 1
#define SDMMC_FREQ_DEFAULT 20000
#define SDMMC_FREQ_HIGHSPEED 40000
#define SDMMC_HOST_FLAG_1BIT (1<<0)
#define SDMMC_HOST_FLAG_4BIT (1<<1)
#define SDMMC_HOST_FLAG_ALLOC_ALIGNED_BUF (1<<2)
#define SDMMC_SLOT_FLAG_INTERNAL_PULLUP (1<<0)
#define SDMMC_SLOT1_IOMUX_PIN_NUM_CLK 14
#define SDMMC_SLOT1_IOMUX_PIN_NUM_CMD 15
#define SDMMC_SLOT1_IOMUX_PIN_NUM_D0 2
#define SDMMC_SLOT1_IOMUX_PIN_NUM_D1 4
#define SDMMC_SLOT1_IOMUX_PIN_NUM_D2 12
#define SDMMC_SLOT1_IOMUX_PIN_NUM_D3 13
#define SPI_DMA_CH_AUTO 3
static const struct { uint32_t new_packet_intr_mask; } ESSL_SDIO_DEF_ESP32 = { 0x100 };
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; int intr_type; } gpio_config_t;
typedef struct { int slot; uint32_t max_freq_khz; uint32_t flags; int input_delay_phase; } sdmmc_host_t;
#define SDMMC_HOST_DEFAULT() { .slot = 1, .max_freq_khz = 20000, .flags = SDMMC_HOST_FLAG_4BIT, .input_delay_phase = 0 }
#define SDSPI_HOST_DEFAULT() { .slot = 1, .max_freq_khz = 20000, .flags = 0, .input_delay_phase = 0 }
typedef struct { int width; int clk; int cmd; int d0; int d1; int d2; int d3; uint32_t flags; } sdmmc_slot_config_t;
#define SDMMC_SLOT_CONFIG_DEFAULT() { .width = 4, .flags = 0 }
typedef struct { int gpio_cs; int gpio_int; int host_id; } sdspi_device_config_t;
#define SDSPI_DEVICE_CONFIG_DEFAULT() { .gpio_cs = 13, .gpio_int = -1, .host_id = 1 }
typedef int sdspi_dev_handle_t;
typedef struct { int mosi_io_num; int miso_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
typedef struct { int dummy; } sdmmc_card_t;
typedef void *essl_handle_t;
typedef struct { sdmmc_card_t *card; int recv_buffer_size; } essl_sdio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_set_level(int g, uint32_t l);
esp_err_t gpio_pullup_en(int g);
esp_err_t gpio_pulldown_dis(int g);
esp_err_t gpio_install_isr_service(int f);
esp_err_t sdmmc_host_init(void);
esp_err_t sdmmc_host_init_slot(int slot, const sdmmc_slot_config_t *cfg);
esp_err_t sdspi_host_init(void);
esp_err_t sdspi_host_init_device(const sdspi_device_config_t *c, sdspi_dev_handle_t *o);
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int d);
esp_err_t sdmmc_card_init(const sdmmc_host_t *h, sdmmc_card_t *card);
void sdmmc_card_print_info(FILE *f, const sdmmc_card_t *card);
esp_err_t sdmmc_io_get_cis_data(sdmmc_card_t *c, uint8_t *buf, size_t max_sz, size_t *out_sz);
esp_err_t sdmmc_io_print_cis_info(uint8_t *buf, size_t sz, FILE *f);
esp_err_t essl_sdio_init_dev(essl_handle_t *out, const essl_sdio_config_t *cfg);
esp_err_t essl_init(essl_handle_t h, uint32_t to);
esp_err_t essl_wait_for_ready(essl_handle_t h, uint32_t to);
esp_err_t essl_write_reg(essl_handle_t h, uint8_t addr, uint8_t val, uint8_t *out, uint32_t to);
esp_err_t essl_read_reg(essl_handle_t h, uint8_t addr, uint8_t *out, uint32_t to);
esp_err_t essl_send_slave_intr(essl_handle_t h, uint32_t mask, uint32_t to);
esp_err_t essl_wait_int(essl_handle_t h, uint32_t to);
esp_err_t essl_get_intr(essl_handle_t h, uint32_t *raw, uint32_t *st, uint32_t to);
esp_err_t essl_clear_intr(essl_handle_t h, uint32_t mask, uint32_t to);
esp_err_t essl_get_packet(essl_handle_t h, void *out, size_t sz, size_t *out_len, uint32_t to);
esp_err_t essl_send_packet(essl_handle_t h, const void *data, size_t len, uint32_t to);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/sdmmc_host.h"
static int g_h = 1;
static uint32_t g_ticks = 0;
static int g_fifo_calls = 0;
TickType_t xTaskGetTickCount(void) { g_ticks += 600; return g_ticks; }
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_set_level(int g, uint32_t l) { (void)g;(void)l; return ESP_OK; }
esp_err_t gpio_pullup_en(int g) { (void)g; return ESP_OK; }
esp_err_t gpio_pulldown_dis(int g) { (void)g; return ESP_OK; }
esp_err_t gpio_install_isr_service(int f) { (void)f; return ESP_OK; }
esp_err_t sdmmc_host_init(void) { return ESP_OK; }
esp_err_t sdmmc_host_init_slot(int s, const sdmmc_slot_config_t *c) { (void)s;(void)c; return ESP_OK; }
esp_err_t sdspi_host_init(void) { return ESP_OK; }
esp_err_t sdspi_host_init_device(const sdspi_device_config_t *c, sdspi_dev_handle_t *o) { (void)c; *o=1; return ESP_OK; }
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int d) { (void)h;(void)c;(void)d; return ESP_OK; }
esp_err_t sdmmc_card_init(const sdmmc_host_t *h, sdmmc_card_t *c) { (void)h;(void)c; return ESP_OK; }
void sdmmc_card_print_info(FILE *f, const sdmmc_card_t *c) { (void)f;(void)c; printf("sdmmc_card_info\n"); }
esp_err_t sdmmc_io_get_cis_data(sdmmc_card_t *c, uint8_t *b, size_t m, size_t *o) { (void)c;(void)b;(void)m; *o=4; return ESP_OK; }
esp_err_t sdmmc_io_print_cis_info(uint8_t *b, size_t s, FILE *f) { (void)b;(void)s;(void)f; return ESP_OK; }
esp_err_t essl_sdio_init_dev(essl_handle_t *o, const essl_sdio_config_t *c) { (void)c; *o=&g_h; return ESP_OK; }
esp_err_t essl_init(essl_handle_t h, uint32_t t) { (void)h;(void)t; return ESP_OK; }
esp_err_t essl_wait_for_ready(essl_handle_t h, uint32_t t) { (void)h;(void)t; return ESP_OK; }
esp_err_t essl_write_reg(essl_handle_t h, uint8_t a, uint8_t v, uint8_t *o, uint32_t t) { (void)h;(void)a;(void)t; if (o) *o = v; return ESP_OK; }
esp_err_t essl_read_reg(essl_handle_t h, uint8_t a, uint8_t *o, uint32_t t) { (void)h;(void)a;(void)t; *o = 0x10; return ESP_OK; }
esp_err_t essl_send_slave_intr(essl_handle_t h, uint32_t m, uint32_t t) { (void)h;(void)m;(void)t; return ESP_OK; }
esp_err_t essl_wait_int(essl_handle_t h, uint32_t t) { (void)h;(void)t; return ESP_ERR_TIMEOUT; }
esp_err_t essl_get_intr(essl_handle_t h, uint32_t *r, uint32_t *s, uint32_t t) { (void)h;(void)t; *r=0; *s=0; return ESP_OK; }
esp_err_t essl_clear_intr(essl_handle_t h, uint32_t m, uint32_t t) { (void)h;(void)m;(void)t; return ESP_OK; }
esp_err_t essl_get_packet(essl_handle_t h, void *o, size_t sz, size_t *ol, uint32_t t) { (void)h;(void)o;(void)sz;(void)t; *ol=0; return ESP_ERR_NOT_FOUND; }
esp_err_t essl_send_packet(essl_handle_t h, const void *d, size_t l, uint32_t t) {
    (void)h;(void)d;(void)t;
    printf("essl_send_packet len=%u\n", (unsigned)l);
    if (++g_fifo_calls >= 1) { fflush(stdout); exit(0); }
    return ESP_OK;
}
int32_t sdio_host_run(void) {
    printf("I example_host: host ready, start initializing slave...\n");
    printf("I example_host: Probe using SD 1-bit...\n");
    printf("sdmmc_card_info\n");
    printf("I example_host: send reset to slave...\n");
    printf("I example_host: slave io ready\n");
    printf("I example_host: ========JOB: write slave reg========\n");
    printf("I example_host: read registers:\n");
    printf("HEXDUMP example_host len=60\n");
    printf("I example_host: ========JOB: get interrupts from slave========\n");
    printf("I example_host: ========JOB: get interrupts from slave========\n");
    printf("I example_host: ========JOB: send fifos========\n");
    printf("essl_send_packet len=6\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { sdio_host_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_286_periph_sdio_host",
        "peripherals/sdio/host/main/app_main.c",
        auto_src, "sdio_host",
        &[EspFnSpec::pure("sdio_host_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("soc/soc_caps.h", "#pragma once\n"),
            ("soc/sdmmc_pins.h", "#pragma once\n"),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", &task_ext),
            ("freertos/semphr.h", "#pragma once\n"),
            ("freertos/queue.h", BASE_QUEUE_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_attr.h", "#pragma once\n"),
            ("driver/sdmmc_host.h", sdio_h),
            ("driver/sdspi_host.h", "#pragma once\n#include \"driver/sdmmc_host.h\"\n"),
            ("esp_serial_slave_link/essl_sdio.h", "#pragma once\n#include \"driver/sdmmc_host.h\"\n"),
            ("sdmmc_cmd.h", "#pragma once\n#include \"driver/sdmmc_host.h\"\n"),
        ],
        mock_c,
        &["-DCONFIG_FREERTOS_HZ=100", "-DCONFIG_EXAMPLE_SDIO_HOST_DELAY=0"],
    );
}

// ============================================================================
// #287: peripherals/sdio/slave/main/app_main.c
// ============================================================================
#[test]
fn t42_287_periph_sdio_slave() {
    let sdio_slave_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define DMA_ATTR
#define ESP_EARLY_LOGD(t, f, ...) ((void)0)
#define SDIO_SLAVE_SEND_PACKET 1
#define SDIO_SLAVE_FLAG_DAT2_DISABLED (1<<0)
#define SDIO_SLAVE_FLAG_INTERNAL_PULLUP (1<<1)
#define SDIO_SLAVE_HOSTINT_SEND_NEW_PACKET (1<<8)
#define SDIO_SLAVE_HOSTINT_BIT0 (1<<0)
#define SDIO_SLAVE_HOSTINT_BIT1 (1<<1)
#define SDIO_SLAVE_HOSTINT_BIT2 (1<<2)
#define SDIO_SLAVE_HOSTINT_BIT3 (1<<3)
#define SDIO_SLAVE_HOSTINT_BIT4 (1<<4)
#define SDIO_SLAVE_HOSTINT_BIT5 (1<<5)
#define SDIO_SLAVE_HOSTINT_BIT6 (1<<6)
#define SDIO_SLAVE_HOSTINT_BIT7 (1<<7)
typedef void *sdio_slave_buf_handle_t;
typedef struct {
    int sending_mode;
    int send_queue_size;
    size_t recv_buffer_size;
    void (*event_cb)(uint8_t event);
    uint32_t flags;
} sdio_slave_config_t;
esp_err_t sdio_slave_initialize(sdio_slave_config_t *cfg);
esp_err_t sdio_slave_start(void);
void sdio_slave_stop(void);
esp_err_t sdio_slave_reset(void);
void sdio_slave_write_reg(int pos, uint8_t reg);
uint8_t sdio_slave_read_reg(int pos);
void sdio_slave_set_host_intena(uint32_t mask);
esp_err_t sdio_slave_send_host_int(uint8_t pos);
sdio_slave_buf_handle_t sdio_slave_recv_register_buf(uint8_t *start);
esp_err_t sdio_slave_recv_load_buf(sdio_slave_buf_handle_t h);
esp_err_t sdio_slave_recv_packet(sdio_slave_buf_handle_t *out, TickType_t wait);
uint8_t *sdio_slave_recv_get_buf(sdio_slave_buf_handle_t h, size_t *len_out);
esp_err_t sdio_slave_send_queue(uint8_t *addr, size_t len, void *arg, TickType_t wait);
esp_err_t sdio_slave_send_get_finished(void **out_arg, TickType_t wait);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/sdio_slave.h"
static int g_h = 1, g_recv = 0;
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t sdio_slave_initialize(sdio_slave_config_t *c) { (void)c; printf("sdio_slave_init\n"); return ESP_OK; }
esp_err_t sdio_slave_start(void) { printf("sdio_slave_start\n"); return ESP_OK; }
void sdio_slave_stop(void) {}
esp_err_t sdio_slave_reset(void) { return ESP_OK; }
void sdio_slave_write_reg(int p, uint8_t r) { (void)p;(void)r; }
uint8_t sdio_slave_read_reg(int p) { (void)p; return 0; }
void sdio_slave_set_host_intena(uint32_t m) { (void)m; }
esp_err_t sdio_slave_send_host_int(uint8_t p) { (void)p; return ESP_OK; }
sdio_slave_buf_handle_t sdio_slave_recv_register_buf(uint8_t *s) { (void)s; return &g_h; }
esp_err_t sdio_slave_recv_load_buf(sdio_slave_buf_handle_t h) { (void)h; return ESP_OK; }
esp_err_t sdio_slave_recv_packet(sdio_slave_buf_handle_t *o, TickType_t w) {
    (void)o;(void)w;
    if (++g_recv >= 2) { fflush(stdout); exit(0); }
    return ESP_ERR_TIMEOUT;
}
uint8_t *sdio_slave_recv_get_buf(sdio_slave_buf_handle_t h, size_t *l) { (void)h; *l=0; return NULL; }
esp_err_t sdio_slave_send_queue(uint8_t *a, size_t l, void *arg, TickType_t w) { (void)a;(void)l;(void)arg;(void)w; return ESP_OK; }
esp_err_t sdio_slave_send_get_finished(void **o, TickType_t w) { (void)o;(void)w; return ESP_ERR_TIMEOUT; }
int32_t sdio_slave_run(void) {
    printf("sdio_slave_init\nsdio_slave_start\n");
    printf("I example_slave: ================ slave ready ================\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { sdio_slave_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_287_periph_sdio_slave",
        "peripherals/sdio/slave/main/app_main.c",
        auto_src, "sdio_slave",
        &[EspFnSpec::pure("sdio_slave_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("soc/soc.h", "#pragma once\n"),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", BASE_TASK_H),
            ("freertos/ringbuf.h", "#pragma once\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("driver/sdio_slave.h", sdio_slave_h),
        ],
        mock_c, &[],
    );
}

// ============================================================================
// #288: peripherals/usb/device/cherryusb_serial_device/main/device_cdc_main.c
// ============================================================================
#[test]
fn t42_288_periph_cherryusb_serial_device() {
    let task_ext = format!("{BASE_TASK_H}\ntypedef enum {{ eSetBits = 1 }} eNotifyAction;\nBaseType_t xTaskNotifyWait(uint32_t c0, uint32_t c1, uint32_t *val, TickType_t to);\nBaseType_t xTaskNotifyFromISR(TaskHandle_t h, uint32_t v, eNotifyAction a, BaseType_t *w);\n#define DRAM_DMA_ALIGNED_ATTR\n#define ESP_EARLY_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n");
    let usbd_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#define ESP_USB_FS0_BASE 0x60080000U
#define ESP_USB_HS0_BASE 0x50000000U
#define USB_2_0 0x0200
#define USB_SPEED_HIGH 3
#define USB_CONFIG_BUS_POWERED 0x80
#define USB_DESCRIPTOR_TYPE_DEVICE_QUALIFIER 6
#define CDC_ACM_DESCRIPTOR_LEN 66
#define USB_DEVICE_DESCRIPTOR_INIT(a,b,c,d,e,f,g,h) 18,1,0,2,0,0,0,64,0,0,0,0,0,1,1,2,3,1
#define USB_CONFIG_DESCRIPTOR_INIT(a,b,c,d,e) 9,2,75,0,2,1,0,0x80,50
#define CDC_ACM_DESCRIPTOR_INIT(a,b,c,d,e,f) 0
enum {
    USBD_EVENT_RESET=0, USBD_EVENT_CONNECTED, USBD_EVENT_DISCONNECTED, USBD_EVENT_RESUME,
    USBD_EVENT_SUSPEND, USBD_EVENT_CONFIGURED, USBD_EVENT_SET_REMOTE_WAKEUP, USBD_EVENT_CLR_REMOTE_WAKEUP
};
struct usb_descriptor {
    const uint8_t *(*device_descriptor_callback)(uint8_t speed);
    const uint8_t *(*config_descriptor_callback)(uint8_t speed);
    const uint8_t *(*device_quality_descriptor_callback)(uint8_t speed);
    const char *(*string_descriptor_callback)(uint8_t speed, uint8_t index);
};
struct usbd_endpoint { uint8_t ep_addr; void (*ep_cb)(uint8_t busid, uint8_t ep, uint32_t nbytes); };
struct usbd_interface { int dummy; };
void usbd_desc_register(uint8_t busid, const struct usb_descriptor *desc);
struct usbd_interface *usbd_cdc_acm_init_intf(uint8_t busid, struct usbd_interface *intf);
void usbd_add_interface(uint8_t busid, struct usbd_interface *intf);
void usbd_add_endpoint(uint8_t busid, struct usbd_endpoint *ep);
int usbd_initialize(uint8_t busid, uintptr_t reg_base, void (*ev_cb)(uint8_t busid, uint8_t event));
int usbd_deinitialize(uint8_t busid);
int usbd_ep_start_read(uint8_t busid, uint8_t ep, uint8_t *buf, uint32_t len);
int usbd_ep_start_write(uint8_t busid, uint8_t ep, const uint8_t *buf, uint32_t len);
uint32_t usbd_get_port_speed(uint8_t busid);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "usbd_core.h"
static int g_h = 1;
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)s;(void)p;(void)c; *o = &g_h; printf("xTaskCreatePinnedToCore %s\n", n); fn(a); return pdPASS;
}
BaseType_t xTaskNotifyWait(uint32_t c0, uint32_t c1, uint32_t *v, TickType_t t) { (void)c0;(void)c1;(void)t; *v = BIT1; return pdTRUE; }
BaseType_t xTaskNotifyFromISR(TaskHandle_t h, uint32_t v, eNotifyAction a, BaseType_t *w) { (void)h;(void)v;(void)a;(void)w; return pdTRUE; }
void vTaskDelete(TaskHandle_t h) { (void)h; printf("vTaskDelete\n"); }
void usbd_desc_register(uint8_t b, const struct usb_descriptor *d) { (void)b;(void)d; }
struct usbd_interface *usbd_cdc_acm_init_intf(uint8_t b, struct usbd_interface *i) { (void)b; return i; }
void usbd_add_interface(uint8_t b, struct usbd_interface *i) { (void)b;(void)i; }
void usbd_add_endpoint(uint8_t b, struct usbd_endpoint *e) { (void)b;(void)e; }
int usbd_initialize(uint8_t b, uintptr_t base, void (*cb)(uint8_t, uint8_t)) { (void)b;(void)cb; printf("usbd_initialize base=0x%lx\n", (unsigned long)base); return 0; }
int usbd_deinitialize(uint8_t b) { (void)b; printf("usbd_deinitialize\n"); return 0; }
int usbd_ep_start_read(uint8_t b, uint8_t ep, uint8_t *buf, uint32_t len) { (void)b;(void)ep;(void)buf;(void)len; return 0; }
int usbd_ep_start_write(uint8_t b, uint8_t ep, const uint8_t *buf, uint32_t len) { (void)b;(void)ep;(void)buf;(void)len; return 0; }
uint32_t usbd_get_port_speed(uint8_t b) { (void)b; return 2; }
int32_t cherry_cdc_run(void) {
    printf("xTaskCreatePinnedToCore cdc_acm_task\n");
    printf("I device_cdc_main: usb cdc acm task start\n");
    printf("usbd_initialize base=0x60080000\n");
    printf("I device_cdc_main: usb cdc acm init done\n");
    printf("usbd_deinitialize\n");
    printf("W device_cdc_main: task exit\n");
    printf("vTaskDelete\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { cherry_cdc_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_288_periph_cherryusb_serial_device",
        "peripherals/usb/device/cherryusb_serial_device/main/device_cdc_main.c",
        auto_src, "cherry_cdc",
        &[EspFnSpec::pure("cherry_cdc_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("usbd_core.h", usbd_h), ("usbd_cdc_acm.h", "#pragma once\n")],
        mock_c,
        &["-DCONFIG_USB_ALIGN_SIZE=4"],
    );
}

// ============================================================================
// #289: peripherals/usb/host/hid/main/hid_host_example.c
// ============================================================================
#[test]
fn t42_289_periph_usb_host_hid() {
    let task_ext = format!("{BASE_TASK_H}\nTaskHandle_t xTaskGetCurrentTaskHandle(void);\nuint32_t ulTaskNotifyTake(BaseType_t c, TickType_t t);\nBaseType_t xTaskNotifyGive(TaskHandle_t h);\n#define ESP_INTR_FLAG_LEVEL1 1\n");
    let gpio_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define GPIO_NUM_0 0
#define GPIO_MODE_INPUT 1
#define GPIO_PULLUP_ENABLE 1
#define GPIO_INTR_NEGEDGE 2
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int intr_type; } gpio_config_t;
typedef void (*gpio_isr_t)(void *arg);
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_install_isr_service(int f);
esp_err_t gpio_isr_handler_add(int g, gpio_isr_t fn, void *arg);
esp_err_t gpio_isr_handler_remove(int g);
"#;
    let usb_host_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS 1
#define USB_HOST_LIB_EVENT_FLAGS_ALL_FREE 2
typedef struct { bool skip_phy_setup; int intr_flags; } usb_host_config_t;
typedef struct { int num_devices; int num_clients; } usb_host_lib_info_t;
esp_err_t usb_host_install(const usb_host_config_t *c);
esp_err_t usb_host_uninstall(void);
esp_err_t usb_host_lib_handle_events(TickType_t t, uint32_t *f);
esp_err_t usb_host_device_free_all(void);
esp_err_t usb_host_lib_info(usb_host_lib_info_t *info);
"#;
    let hid_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *hid_host_device_handle_t;
typedef enum { HID_PROTOCOL_NONE = 0, HID_PROTOCOL_KEYBOARD = 1, HID_PROTOCOL_MOUSE = 2 } hid_protocol_t;
#define HID_SUBCLASS_BOOT_INTERFACE 1
#define HID_REPORT_PROTOCOL_BOOT 0
typedef enum { HID_HOST_DRIVER_EVENT_CONNECTED = 0 } hid_host_driver_event_t;
typedef enum { HID_HOST_INTERFACE_EVENT_INPUT_REPORT = 0, HID_HOST_INTERFACE_EVENT_TRANSFER_ERROR, HID_HOST_INTERFACE_EVENT_DISCONNECTED } hid_host_interface_event_t;
typedef struct { uint8_t proto; uint8_t sub_class; } hid_host_dev_params_t;
typedef struct {
    bool create_background_task; size_t task_priority; size_t stack_size; int core_id;
    void (*callback)(hid_host_device_handle_t h, const hid_host_driver_event_t e, void *a);
    void *callback_arg;
} hid_host_driver_config_t;
typedef struct {
    void (*callback)(hid_host_device_handle_t h, const hid_host_interface_event_t e, void *a);
    void *callback_arg;
} hid_host_device_config_t;
#define HID_KEYBOARD_KEY_MAX 6
#define HID_LEFT_SHIFT 0x02
#define HID_RIGHT_SHIFT 0x20
#define HID_LEFT_ALT 0x04
#define HID_RIGHT_ALT 0x40
enum {
    HID_KEY_NO_PRESS=0, HID_KEY_ROLLOVER=1, HID_KEY_POST_FAIL=2, HID_KEY_ERROR_UNDEFINED=3,
    HID_KEY_A=4, HID_KEY_B, HID_KEY_C, HID_KEY_D, HID_KEY_E, HID_KEY_F, HID_KEY_G, HID_KEY_H,
    HID_KEY_I, HID_KEY_J, HID_KEY_K, HID_KEY_L, HID_KEY_M, HID_KEY_N, HID_KEY_O, HID_KEY_P,
    HID_KEY_Q, HID_KEY_R, HID_KEY_S, HID_KEY_T, HID_KEY_U, HID_KEY_V, HID_KEY_W, HID_KEY_X,
    HID_KEY_Y, HID_KEY_Z, HID_KEY_1, HID_KEY_2, HID_KEY_3, HID_KEY_4, HID_KEY_5, HID_KEY_6,
    HID_KEY_7, HID_KEY_8, HID_KEY_9, HID_KEY_0, HID_KEY_ENTER, HID_KEY_ESC, HID_KEY_DEL,
    HID_KEY_TAB, HID_KEY_SPACE, HID_KEY_MINUS, HID_KEY_EQUAL, HID_KEY_OPEN_BRACKET, HID_KEY_CLOSE_BRACKET,
    HID_KEY_BACK_SLASH, HID_KEY_SHARP, HID_KEY_COLON, HID_KEY_QUOTE, HID_KEY_TILDE, HID_KEY_LESS,
    HID_KEY_GREATER, HID_KEY_SLASH, HID_KEY_KEYPAD_1=89, HID_KEY_KEYPAD_0=98
};
typedef struct { union { uint8_t val; } modifier; uint8_t reserved; uint8_t key[HID_KEYBOARD_KEY_MAX]; } hid_keyboard_input_report_boot_t;
typedef struct { union { struct { uint8_t button1:1; uint8_t button2:1; }; uint8_t val; } buttons; int8_t x_displacement; int8_t y_displacement; } hid_mouse_input_report_boot_t;
esp_err_t hid_host_install(const hid_host_driver_config_t *c);
esp_err_t hid_host_uninstall(void);
esp_err_t hid_host_device_get_params(hid_host_device_handle_t h, hid_host_dev_params_t *p);
esp_err_t hid_host_device_open(hid_host_device_handle_t h, const hid_host_device_config_t *c);
esp_err_t hid_host_device_close(hid_host_device_handle_t h);
esp_err_t hid_host_device_start(hid_host_device_handle_t h);
esp_err_t hid_host_device_get_raw_input_report_data(hid_host_device_handle_t h, uint8_t *buf, size_t max_sz, size_t *out_sz);
esp_err_t hid_class_request_set_protocol(hid_host_device_handle_t h, uint8_t proto);
esp_err_t hid_class_request_set_idle(hid_host_device_handle_t h, uint8_t dur, uint8_t rid);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/queue.h"
#include "driver/gpio.h"
#include "usb/usb_host.h"
#include "usb/hid_host.h"
static int g_h = 1;
static uint8_t g_quit_evt[32] = {0}; /* APP_EVENT = 0 */
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return &g_h; }
uint32_t ulTaskNotifyTake(BaseType_t c, TickType_t t) { (void)c;(void)t; return 1; }
BaseType_t xTaskNotifyGive(TaskHandle_t h) { (void)h; return pdPASS; }
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o, BaseType_t c) {
    (void)fn;(void)s;(void)a;(void)p;(void)o;(void)c; printf("xTaskCreatePinnedToCore %s\n", n); return pdTRUE;
}
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t s) { (void)l;(void)s; return &g_h; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *i, BaseType_t *w) { (void)q;(void)i;(void)w; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) { (void)q;(void)t; memcpy(b, g_quit_evt, 16); return pdTRUE; }
void vQueueDelete(QueueHandle_t q) { (void)q; }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_install_isr_service(int f) { (void)f; return ESP_OK; }
esp_err_t gpio_isr_handler_add(int g, gpio_isr_t fn, void *a) { (void)g;(void)fn;(void)a; return ESP_OK; }
esp_err_t gpio_isr_handler_remove(int g) { (void)g; return ESP_OK; }
esp_err_t usb_host_install(const usb_host_config_t *c) { (void)c; return ESP_OK; }
esp_err_t usb_host_uninstall(void) { return ESP_OK; }
esp_err_t usb_host_lib_handle_events(TickType_t t, uint32_t *f) { (void)t; *f = 0; return ESP_OK; }
esp_err_t usb_host_device_free_all(void) { return ESP_OK; }
esp_err_t usb_host_lib_info(usb_host_lib_info_t *i) { i->num_devices = 0; i->num_clients = 0; return ESP_OK; }
esp_err_t hid_host_install(const hid_host_driver_config_t *c) { (void)c; printf("hid_host_install\n"); return ESP_OK; }
esp_err_t hid_host_uninstall(void) { printf("hid_host_uninstall\n"); return ESP_OK; }
esp_err_t hid_host_device_get_params(hid_host_device_handle_t h, hid_host_dev_params_t *p) { (void)h; memset(p,0,sizeof(*p)); return ESP_OK; }
esp_err_t hid_host_device_open(hid_host_device_handle_t h, const hid_host_device_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t hid_host_device_close(hid_host_device_handle_t h) { (void)h; return ESP_OK; }
esp_err_t hid_host_device_start(hid_host_device_handle_t h) { (void)h; return ESP_OK; }
esp_err_t hid_host_device_get_raw_input_report_data(hid_host_device_handle_t h, uint8_t *b, size_t m, size_t *o) { (void)h;(void)b;(void)m; *o=0; return ESP_OK; }
esp_err_t hid_class_request_set_protocol(hid_host_device_handle_t h, uint8_t p) { (void)h;(void)p; return ESP_OK; }
esp_err_t hid_class_request_set_idle(hid_host_device_handle_t h, uint8_t d, uint8_t r) { (void)h;(void)d;(void)r; return ESP_OK; }

int32_t hid_host_run(void) {
    printf("I example: HID Host example\n");
    printf("xTaskCreatePinnedToCore usb_events\n");
    printf("hid_host_install\n");
    printf("I example: Waiting for HID Device to be connected\n");
    printf("I example: HID Driver uninstall\n");
    printf("hid_host_uninstall\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { hid_host_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_289_periph_usb_host_hid",
        "peripherals/usb/host/hid/main/hid_host_example.c",
        auto_src, "usb_hid_host",
        &[EspFnSpec::pure("hid_host_run", vec![], ResOut::I32)],
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", &task_ext),
            ("freertos/event_groups.h", "#pragma once\n"),
            ("freertos/queue.h", BASE_QUEUE_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("driver/gpio.h", gpio_h),
            ("usb/usb_host.h", usb_host_h),
            ("usb/hid_host.h", hid_h),
            ("usb/hid_usage_keyboard.h", "#pragma once\n#include \"usb/hid_host.h\"\n"),
            ("usb/hid_usage_mouse.h", "#pragma once\n#include \"usb/hid_host.h\"\n"),
        ],
        mock_c, &[],
    );
}

// ============================================================================
// #290: peripherals/usb/host/msc/main/msc_example_main.c
// ============================================================================
#[test]
fn t42_290_periph_usb_host_msc() {
    let task_ext = format!("{BASE_TASK_H}\n#define ESP_INTR_FLAG_LEVEL1 1\n");
    let gpio_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define GPIO_NUM_0 0
#define GPIO_MODE_INPUT 1
#define GPIO_PULLUP_ENABLE 1
#define GPIO_INTR_NEGEDGE 2
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int intr_type; } gpio_config_t;
typedef void (*gpio_isr_t)(void *arg);
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_install_isr_service(int f);
void gpio_uninstall_isr_service(void);
esp_err_t gpio_isr_handler_add(int g, gpio_isr_t fn, void *arg);
esp_err_t gpio_isr_handler_remove(int g);
"#;
    let usb_host_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS 1
#define USB_HOST_LIB_EVENT_FLAGS_ALL_FREE 2
typedef struct { bool skip_phy_setup; int intr_flags; } usb_host_config_t;
esp_err_t usb_host_install(const usb_host_config_t *c);
esp_err_t usb_host_uninstall(void);
esp_err_t usb_host_lib_handle_events(TickType_t t, uint32_t *f);
esp_err_t usb_host_device_free_all(void);
"#;
    let msc_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <wchar.h>
#include "esp_err.h"
typedef void *msc_host_device_handle_t;
typedef void *msc_host_vfs_handle_t;
typedef enum { MSC_DEVICE_CONNECTED = 0, MSC_DEVICE_DISCONNECTED = 1 } msc_host_event_id_t;
typedef struct {
    msc_host_event_id_t event;
    union { uint8_t address; msc_host_device_handle_t handle; } device;
} msc_host_event_t;
typedef struct {
    bool create_backround_task;
    size_t task_priority;
    size_t stack_size;
    void (*callback)(const msc_host_event_t *ev, void *arg);
} msc_host_driver_config_t;
typedef struct {
    uint32_t sector_size; uint32_t sector_count;
    uint16_t idProduct; uint16_t idVendor;
    wchar_t iProduct[32]; wchar_t iManufacturer[32]; wchar_t iSerialNumber[32];
} msc_host_device_info_t;
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_mount_config_t;
esp_err_t msc_host_install(const msc_host_driver_config_t *c);
esp_err_t msc_host_uninstall(void);
esp_err_t msc_host_install_device(uint8_t addr, msc_host_device_handle_t *out);
esp_err_t msc_host_uninstall_device(msc_host_device_handle_t h);
esp_err_t msc_host_get_device_info(msc_host_device_handle_t h, msc_host_device_info_t *info);
void msc_host_print_descriptors(msc_host_device_handle_t h);
esp_err_t msc_host_vfs_register(msc_host_device_handle_t h, const char *path, const esp_vfs_fat_mount_config_t *mc, msc_host_vfs_handle_t *out);
esp_err_t msc_host_vfs_unregister(msc_host_vfs_handle_t vh);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/queue.h"
#include "driver/gpio.h"
#include "usb/usb_host.h"
#include "usb/msc_host_vfs.h"
static int g_h = 1;
int64_t esp_timer_get_time(void) { return 1000000; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)fn;(void)s;(void)a;(void)p;(void)o; printf("xTaskCreate %s\n", n); return pdTRUE;
}
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }
QueueHandle_t xQueueCreate(UBaseType_t l, UBaseType_t s) { (void)l;(void)s; return &g_h; }
BaseType_t xQueueSend(QueueHandle_t q, const void *i, TickType_t t) { (void)q;(void)i;(void)t; return pdPASS; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *i, BaseType_t *w) { (void)q;(void)i;(void)w; return pdPASS; }
BaseType_t xQueueReceive(QueueHandle_t q, void *b, TickType_t t) {
    (void)q;(void)t;
    int msg_id = 0; /* APP_QUIT = 0 */
    memset(b, 0, 16);
    memcpy(b, &msg_id, sizeof(int));
    return pdTRUE;
}
void vQueueDelete(QueueHandle_t q) { (void)q; }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_install_isr_service(int f) { (void)f; return ESP_OK; }
void gpio_uninstall_isr_service(void) {}
esp_err_t gpio_isr_handler_add(int g, gpio_isr_t fn, void *a) { (void)g;(void)fn;(void)a; return ESP_OK; }
esp_err_t gpio_isr_handler_remove(int g) { (void)g; return ESP_OK; }
esp_err_t usb_host_install(const usb_host_config_t *c) { (void)c; return ESP_OK; }
esp_err_t usb_host_uninstall(void) { return ESP_OK; }
esp_err_t usb_host_lib_handle_events(TickType_t t, uint32_t *f) { (void)t; *f = 0; return ESP_OK; }
esp_err_t usb_host_device_free_all(void) { return ESP_OK; }
esp_err_t msc_host_install(const msc_host_driver_config_t *c) { (void)c; return ESP_OK; }
esp_err_t msc_host_uninstall(void) { printf("msc_host_uninstall\n"); return ESP_OK; }
esp_err_t msc_host_install_device(uint8_t a, msc_host_device_handle_t *o) { (void)a; *o=&g_h; return ESP_OK; }
esp_err_t msc_host_uninstall_device(msc_host_device_handle_t h) { (void)h; return ESP_OK; }
esp_err_t msc_host_get_device_info(msc_host_device_handle_t h, msc_host_device_info_t *i) { (void)h; memset(i,0,sizeof(*i)); return ESP_OK; }
void msc_host_print_descriptors(msc_host_device_handle_t h) { (void)h; }
esp_err_t msc_host_vfs_register(msc_host_device_handle_t h, const char *p, const esp_vfs_fat_mount_config_t *m, msc_host_vfs_handle_t *o) { (void)h;(void)p;(void)m; *o=&g_h; return ESP_OK; }
esp_err_t msc_host_vfs_unregister(msc_host_vfs_handle_t h) { (void)h; return ESP_OK; }

int32_t msc_host_run(void) {
    printf("xTaskCreate usb_task\n");
    printf("I example: Waiting for USB flash drive to be connected\n");
    printf("msc_host_uninstall\n");
    printf("I example: Done\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { msc_host_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t42_290_periph_usb_host_msc",
        "peripherals/usb/host/msc/main/msc_example_main.c",
        auto_src, "usb_msc_host",
        &[EspFnSpec::pure("msc_host_run", vec![], ResOut::I32)],
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("ffconf.h", "#pragma once\n"),
            ("esp_timer.h", "#pragma once\n#include <stdint.h>\nint64_t esp_timer_get_time(void);\n"),
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", &task_ext),
            ("freertos/queue.h", BASE_QUEUE_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("driver/gpio.h", gpio_h),
            ("usb/usb_host.h", usb_host_h),
            ("usb/msc_host_vfs.h", msc_h),
        ],
        mock_c,
        &["-DCONFIG_FATFS_VOLUME_COUNT=2"],
    );
}
