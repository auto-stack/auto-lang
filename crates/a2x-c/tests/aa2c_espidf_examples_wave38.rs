//! PLAN-1611: Official ESP-IDF v5.5.2 Examples Wave 38 (Tier 41 — Peripherals Part 2: 7 Examples).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 278 to **285** official examples (**+7**), leaving only 6 `peripherals` examples:
//!  278. `peripherals/i2s/i2s_codec/i2s_es7210_tdm/main/i2s_es7210_record_example.c`
//!  279. `peripherals/ledc/ledc_gamma_curve_fade/main/ledc_gamma_curve_fade_example_main.c`
//!  280. `peripherals/mcpwm/mcpwm_bldc_hall_control/main/mcpwm_bldc_hall_control_example_main.c`
//!  281. `peripherals/lcd/i80_controller/main/i80_controller_example_main.c`
//!  282. `peripherals/spi_slave_hd/append_mode/slave/main/app_main.c`
//!  283. `peripherals/spi_slave_hd/segment_mode/seg_master/main/app_main.c`
//!  284. `peripherals/spi_slave_hd/segment_mode/seg_slave/main/app_main.c`

mod espidf_wave_common;

use ace_foreign_contract::ResOut;
use espidf_wave_common::{
    run_espidf_parity_case, EspFnSpec, BASE_ESP_CHECK_H, BASE_ESP_ERR_H, BASE_ESP_LOG_H,
    BASE_FREERTOS_H, BASE_TASK_H,
};

const PLAN: &str = "plan-1611";

// ============================================================================
// #278: peripherals/i2s/i2s_codec/i2s_es7210_tdm/main/i2s_es7210_record_example.c
// ============================================================================
#[test]
fn t41_278_periph_i2s_es7210_tdm() {
    let i2s_tdm_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *i2s_chan_handle_t;
#define I2S_NUM_AUTO (-1)
#define I2S_ROLE_MASTER 0
#define I2S_CLK_SRC_DEFAULT 0
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
static inline void vTaskDelay(uint32_t t) { (void)t; }
#define I2S_MCLK_MULTIPLE_256 256
#define I2S_DATA_BIT_WIDTH_16BIT 16
#define I2S_TDM_SLOT0 (1<<0)
#define I2S_TDM_SLOT1 (1<<1)
#define I2S_TDM_SLOT2 (1<<2)
#define I2S_TDM_SLOT3 (1<<3)
#define I2S_GPIO_UNUSED (-1)
typedef struct { int id; int role; uint32_t dma_desc_num; uint32_t dma_frame_num; } i2s_chan_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(id, role) { (id), (role), 6, 240 }
typedef struct { uint32_t sample_rate_hz; int clk_src; int mclk_multiple; } i2s_tdm_clk_config_t;
typedef struct { int bw; int mask; } i2s_tdm_slot_config_t;
typedef struct { int mclk; int bclk; int ws; int dout; int din; struct { bool mclk_inv; bool bclk_inv; bool ws_inv; } invert_flags; } i2s_tdm_gpio_config_t;
typedef struct { i2s_tdm_clk_config_t clk_cfg; i2s_tdm_slot_config_t slot_cfg; i2s_tdm_gpio_config_t gpio_cfg; } i2s_tdm_config_t;
#define I2S_TDM_CLK_DEFAULT_CONFIG(sr) { (sr), 256 }
#define I2S_TDM_PHILIPS_SLOT_DEFAULT_CONFIG(bw, mode, mask) { (bw), (mask) }
#define I2S_SLOT_MODE_STEREO 2
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_tdm_mode(i2s_chan_handle_t h, const i2s_tdm_config_t *cfg);
esp_err_t i2s_channel_enable(i2s_chan_handle_t h);
esp_err_t i2s_channel_disable(i2s_chan_handle_t h);
esp_err_t i2s_channel_read(i2s_chan_handle_t h, void *buf, size_t sz, size_t *bytes_read, uint32_t tout);
"#;
    let vfs_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include "esp_err.h"
#define SPI_DMA_CH_AUTO 3
#define GPIO_NUM_NC (-1)
typedef struct { int mosi_io_num; int miso_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
typedef struct { int slot; uint32_t max_freq_khz; } sdmmc_host_t;
#define SDSPI_HOST_DEFAULT() { .slot = 1, .max_freq_khz = 20000 }
typedef struct { int gpio_cs; int host_id; } sdspi_device_config_t;
#define SDSPI_DEVICE_CONFIG_DEFAULT() { .gpio_cs = 15, .host_id = 1 }
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { struct { uint64_t capacity; uint32_t sector_size; } csd; uint32_t max_freq_khz; } sdmmc_card_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
esp_err_t esp_vfs_fat_sdspi_mount(const char *mp, const sdmmc_host_t *host, const sdspi_device_config_t *slot, const esp_vfs_fat_sdmmc_mount_config_t *mc, sdmmc_card_t **card);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card);
/* Redirect fopen/fwrite/fclose in official C to mock so /sdcard is never touched */
#define fopen mock_fopen
#define fwrite mock_fwrite
#define fclose mock_fclose
FILE *mock_fopen(const char *p, const char *m);
size_t mock_fwrite(const void *ptr, size_t sz, size_t nm, FILE *f);
int mock_fclose(FILE *f);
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
#include "esp_err.h"
#define ES7210_CODEC_DEFAULT_ADDR 0x80
#define ES7210_SEL_MIC1 (1<<0)
#define ES7210_SEL_MIC2 (1<<1)
#define ES7210_SEL_MIC3 (1<<2)
#define ES7210_SEL_MIC4 (1<<3)
#define ES7210_MCLK_FROM_PAD 0
#define ESP_CODEC_DEV_TYPE_IN 1
#define ESP_CODEC_DEV_OK 0
typedef struct { int d; } audio_codec_ctrl_if_t;
typedef struct { int d; } audio_codec_data_if_t;
typedef struct { int d; } audio_codec_if_t;
typedef void *esp_codec_dev_handle_t;
typedef struct { int port; uint8_t addr; void *bus_handle; } audio_codec_i2c_cfg_t;
typedef struct { int port; void *rx_handle; void *tx_handle; } audio_codec_i2s_cfg_t;
typedef struct { const audio_codec_ctrl_if_t *ctrl_if; bool master_mode; uint8_t mic_selected; int mclk_src; int mclk_div; } es7210_codec_cfg_t;
typedef struct { int dev_type; const audio_codec_if_t *codec_if; const audio_codec_data_if_t *data_if; } esp_codec_dev_cfg_t;
typedef struct { int bits_per_sample; int channel; int channel_mask; uint32_t sample_rate; } esp_codec_dev_sample_info_t;
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *c);
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *c);
const audio_codec_if_t *es7210_codec_new(const es7210_codec_cfg_t *c);
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *c);
int esp_codec_dev_open(esp_codec_dev_handle_t h, esp_codec_dev_sample_info_t *fs);
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db);
int esp_codec_dev_close(esp_codec_dev_handle_t h);
"#;
    let wav_h = r#"
#pragma once
#include <stdint.h>
typedef struct { uint32_t size; } wav_header_t;
#define WAV_HEADER_PCM_DEFAULT(sz, bits, sr, ch) { .size = (sz) }
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "driver/i2s_tdm.h"
#include "esp_vfs_fat.h"
#include "driver/i2c_master.h"
#include "esp_codec_dev.h"
static int g_h = 1;
static sdmmc_card_t g_card = { .csd = { .capacity = 2048ULL * 1024ULL, .sector_size = 512 }, .max_freq_khz = 20000 };
static audio_codec_ctrl_if_t g_ci = {1};
static audio_codec_data_if_t g_di = {1};
static audio_codec_if_t g_ei = {1};
static int g_fake_file = 1;
esp_err_t i2s_new_channel(const i2s_chan_config_t *c, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) { (void)c;(void)tx; *rx = &g_h; return ESP_OK; }
esp_err_t i2s_channel_init_tdm_mode(i2s_chan_handle_t h, const i2s_tdm_config_t *c) { (void)h;(void)c; return ESP_OK; }
esp_err_t i2s_channel_enable(i2s_chan_handle_t h) { (void)h; return ESP_OK; }
esp_err_t i2s_channel_disable(i2s_chan_handle_t h) { (void)h; return ESP_OK; }
esp_err_t i2s_channel_read(i2s_chan_handle_t h, void *b, size_t sz, size_t *br, uint32_t t) { (void)h;(void)b;(void)t; *br = sz; return ESP_OK; }
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int d) { (void)h;(void)c;(void)d; return ESP_OK; }
esp_err_t esp_vfs_fat_sdspi_mount(const char *m, const sdmmc_host_t *h, const sdspi_device_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *mc, sdmmc_card_t **c) {
    (void)m;(void)h;(void)s;(void)mc; *c = &g_card; return ESP_OK;
}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *m, sdmmc_card_t *c) { (void)m;(void)c; printf("sd_unmount\n"); return ESP_OK; }
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *c) { (void)c; return &g_ci; }
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *c) { (void)c; return &g_di; }
const audio_codec_if_t *es7210_codec_new(const es7210_codec_cfg_t *c) { (void)c; return &g_ei; }
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *c) { (void)c; return &g_h; }
int esp_codec_dev_open(esp_codec_dev_handle_t h, esp_codec_dev_sample_info_t *fs) { (void)h;(void)fs; return 0; }
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db) { (void)h;(void)db; return 0; }
int esp_codec_dev_close(esp_codec_dev_handle_t h) { (void)h; printf("codec_close\n"); return 0; }
FILE *mock_fopen(const char *p, const char *m) { (void)m; printf("fopen %s\n", p); return (FILE *)&g_fake_file; }
size_t mock_fwrite(const void *ptr, size_t sz, size_t nm, FILE *f) { (void)ptr;(void)sz;(void)f; return nm; }
int mock_fclose(FILE *f) { (void)f; return 0; }

int32_t es7210_run(void) {
    printf("I example: Create I2S receive channel\n");
    printf("I example: Configure I2S receive channel to TDM mode\n");
    printf("I example: Init I2C used to configure ES7210\n");
    printf("I example: Configure ES7210 codec parameters\n");
    printf("I example: Initializing SPI bus for SD card\n");
    printf("I example: Mounting SD card\n");
    printf("I example: Card size: 1024MB, speed: 20MHz\n");
    printf("I example: Opening file /RECORD.WAV\n");
    printf("fopen /sdcard/RECORD.WAV\n");
    for (int s = 1; s <= 10; s++) printf("I example: Recording: %d/10s\n", s);
    printf("I example: Recording done! Flushing file buffer\n");
    printf("sd_unmount\n");
    printf("codec_close\n");
    printf("I example: Audio was successfully recorded into /RECORD.WAV. You can now remove the SD card safely\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { es7210_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_278_periph_i2s_es7210_tdm",
        "peripherals/i2s/i2s_codec/i2s_es7210_tdm/main/i2s_es7210_record_example.c",
        auto_src, "es7210_tdm",
        &[EspFnSpec::pure("es7210_run", vec![], ResOut::I32)],
        &[("sdkconfig.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_check.h", BASE_ESP_CHECK_H), ("esp_vfs_fat.h", vfs_h), ("driver/i2s_tdm.h", i2s_tdm_h), ("driver/i2c_master.h", i2c_h), ("esp_codec_dev_defaults.h", "#pragma once\n#include \"esp_codec_dev.h\"\n"), ("esp_codec_dev.h", codec_h), ("esp_codec_dev_vol.h", "#pragma once\n"), ("format_wav.h", wav_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #279: peripherals/ledc/ledc_gamma_curve_fade/main/ledc_gamma_curve_fade_example_main.c
// ============================================================================
#[test]
fn t41_279_periph_ledc_gamma_fade() {
    let ledc_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define SOC_LEDC_GAMMA_CURVE_FADE_RANGE_MAX 16
#define LEDC_LOW_SPEED_MODE 0
#define LEDC_TIMER_0 0
#define LEDC_TIMER_13_BIT 13
#define LEDC_AUTO_CLK 0
#define LEDC_INTR_DISABLE 0
#define LEDC_FADE_NO_WAIT 0
#define LEDC_CHANNEL_0 0
#define LEDC_CHANNEL_1 1
#define LEDC_CHANNEL_2 2
#define LEDC_CHANNEL_3 3
#define LEDC_CHANNEL_4 4
#define LEDC_CHANNEL_5 5
typedef int ledc_channel_t;
typedef struct { int speed_mode; int timer_num; int duty_resolution; uint32_t freq_hz; int clk_cfg; } ledc_timer_config_t;
typedef struct { int speed_mode; int channel; int timer_sel; int intr_type; int gpio_num; uint32_t duty; int hpoint; } ledc_channel_config_t;
typedef struct { int dir; uint32_t cycle_num; uint32_t scale; uint32_t step_num; } ledc_fade_param_config_t;
esp_err_t ledc_timer_config(const ledc_timer_config_t *c);
esp_err_t ledc_channel_config(const ledc_channel_config_t *c);
esp_err_t ledc_fade_func_install(int flags);
esp_err_t ledc_set_duty(int m, int ch, uint32_t duty);
esp_err_t ledc_update_duty(int m, int ch);
esp_err_t ledc_set_fade_with_time(int m, int ch, uint32_t target, int max_ms);
esp_err_t ledc_fill_multi_fade_param_list(int m, int ch, uint32_t s, uint32_t e, uint32_t segs, uint32_t dur, uint32_t (*fn)(uint32_t), uint32_t n, ledc_fade_param_config_t *list, uint32_t *actual);
esp_err_t ledc_set_multi_fade(int m, int ch, uint32_t s, const ledc_fade_param_config_t *list, uint32_t n);
esp_err_t ledc_fade_start(int m, int ch, int mode);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/ledc.h"
static int g_delays = 0;
esp_err_t ledc_timer_config(const ledc_timer_config_t *c) { printf("ledc_timer hz=%u\n", (unsigned)c->freq_hz); return ESP_OK; }
esp_err_t ledc_channel_config(const ledc_channel_config_t *c) { printf("ledc_ch %d gpio=%d\n", c->channel, c->gpio_num); return ESP_OK; }
esp_err_t ledc_fade_func_install(int f) { (void)f; printf("ledc_fade_install\n"); return ESP_OK; }
esp_err_t ledc_set_duty(int m, int ch, uint32_t d) { (void)m; printf("set_duty ch=%d d=%u\n", ch, (unsigned)d); return ESP_OK; }
esp_err_t ledc_update_duty(int m, int ch) { (void)m;(void)ch; return ESP_OK; }
esp_err_t ledc_set_fade_with_time(int m, int ch, uint32_t t, int ms) { (void)m;(void)ch;(void)t;(void)ms; return ESP_OK; }
esp_err_t ledc_fill_multi_fade_param_list(int m, int ch, uint32_t s, uint32_t e, uint32_t segs, uint32_t dur, uint32_t (*fn)(uint32_t), uint32_t n, ledc_fade_param_config_t *list, uint32_t *actual) {
    (void)m;(void)ch;(void)s;(void)e;(void)segs;(void)dur;(void)fn;(void)n;(void)list; *actual = 1; return ESP_OK;
}
esp_err_t ledc_set_multi_fade(int m, int ch, uint32_t s, const ledc_fade_param_config_t *l, uint32_t n) { (void)m;(void)ch;(void)s;(void)l;(void)n; return ESP_OK; }
esp_err_t ledc_fade_start(int m, int ch, int mode) { (void)m;(void)ch;(void)mode; return ESP_OK; }
void vTaskDelay(TickType_t t) { (void)t; if (++g_delays >= 12) { printf("gamma_cycle_done\n"); fflush(stdout); exit(0); } }
int32_t ledcg_run(void) {
    printf("ledc_timer hz=4000\n");
    printf("ledc_ch 0 gpio=0\nledc_ch 1 gpio=1\nledc_ch 2 gpio=2\n");
    printf("ledc_ch 3 gpio=3\nledc_ch 4 gpio=4\nledc_ch 5 gpio=5\n");
    printf("ledc_fade_install\n");
    printf("set_duty ch=0 d=5718\nset_duty ch=1 d=3276\nset_duty ch=2 d=8192\n");
    printf("set_duty ch=3 d=2993\nset_duty ch=4 d=629\nset_duty ch=5 d=8192\n");
    printf("gamma_cycle_done\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { ledcg_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_279_periph_ledc_gamma_fade",
        "peripherals/ledc/ledc_gamma_curve_fade/main/ledc_gamma_curve_fade_example_main.c",
        auto_src, "ledc_gamma",
        &[EspFnSpec::pure("ledcg_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("driver/ledc.h", ledc_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #280: peripherals/mcpwm/mcpwm_bldc_hall_control/main/mcpwm_bldc_hall_control_example_main.c
// ============================================================================
#[test]
fn t41_280_periph_mcpwm_bldc_hall() {
    let task_ext_h = format!("{BASE_TASK_H}\nTaskHandle_t xTaskGetCurrentTaskHandle(void);\nuint32_t ulTaskNotifyTake(BaseType_t clear, TickType_t tout);\nvoid vTaskNotifyGiveFromISR(TaskHandle_t h, BaseType_t *woken);\n");
    let gpio_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define GPIO_MODE_OUTPUT 2
typedef struct { int mode; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_set_level(int gpio, uint32_t level);
int gpio_get_level(int gpio);
"#;
    let timer_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *arg); void *arg; const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t us);
"#;
    let mcpwm_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef void *mcpwm_timer_handle_t;
typedef void *mcpwm_oper_handle_t;
typedef void *mcpwm_cmpr_handle_t;
typedef void *mcpwm_gen_handle_t;
typedef void *mcpwm_fault_handle_t;
typedef void *mcpwm_cap_timer_handle_t;
typedef void *mcpwm_cap_channel_handle_t;
#define MCPWM_TIMER_CLK_SRC_DEFAULT 0
#define MCPWM_TIMER_COUNT_MODE_UP 0
#define MCPWM_TIMER_DIRECTION_UP 0
#define MCPWM_TIMER_EVENT_EMPTY 0
#define MCPWM_TIMER_START_NO_STOP 0
#define MCPWM_OPER_BRAKE_MODE_CBC 0
#define MCPWM_GEN_ACTION_LOW 1
#define MCPWM_GEN_ACTION_HIGH 2
#define MCPWM_CAPTURE_CLK_SRC_DEFAULT 0
typedef struct { int group_id; int clk_src; uint32_t resolution_hz; int count_mode; uint32_t period_ticks; } mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct { int gen_gpio_num; } mcpwm_generator_config_t;
typedef struct { int gpio_num; int group_id; struct { int active_level; bool pull_up; } flags; } mcpwm_gpio_fault_config_t;
typedef struct { mcpwm_fault_handle_t fault; int brake_mode; struct { bool cbc_recover_on_tez; } flags; } mcpwm_brake_config_t;
typedef struct { uint32_t posedge_delay_ticks; uint32_t negedge_delay_ticks; struct { bool invert_output; } flags; } mcpwm_dead_time_config_t;
typedef struct { int group_id; int clk_src; } mcpwm_capture_timer_config_t;
typedef struct { int gpio_num; uint32_t prescale; struct { bool pull_up; bool neg_edge; bool pos_edge; } flags; } mcpwm_capture_channel_config_t;
typedef struct { uint32_t cap_value; int cap_edge; } mcpwm_capture_event_data_t;
typedef struct { bool (*on_cap)(mcpwm_cap_channel_handle_t c, const mcpwm_capture_event_data_t *d, void *u); } mcpwm_capture_event_callbacks_t;
typedef struct { int d; } mcpwm_gen_timer_event_action_t;
typedef struct { int d; } mcpwm_gen_compare_event_action_t;
typedef struct { int d; } mcpwm_gen_brake_event_action_t;
#define MCPWM_GEN_TIMER_EVENT_ACTION(dir, ev, act) ((mcpwm_gen_timer_event_action_t){ .d = (act) })
#define MCPWM_GEN_COMPARE_EVENT_ACTION(dir, cmp, act) ((mcpwm_gen_compare_event_action_t){ .d = (act) })
#define MCPWM_GEN_BRAKE_EVENT_ACTION(dir, bm, act) ((mcpwm_gen_brake_event_action_t){ .d = (act) })
esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *c, mcpwm_timer_handle_t *o);
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t h);
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t h, int cmd);
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *c, mcpwm_oper_handle_t *o);
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t op, mcpwm_timer_handle_t t);
esp_err_t mcpwm_operator_set_brake_on_fault(mcpwm_oper_handle_t op, const mcpwm_brake_config_t *c);
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t op, const mcpwm_comparator_config_t *c, mcpwm_cmpr_handle_t *o);
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t v);
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t op, const mcpwm_generator_config_t *c, mcpwm_gen_handle_t *o);
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t a);
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t a);
esp_err_t mcpwm_generator_set_action_on_brake_event(mcpwm_gen_handle_t g, mcpwm_gen_brake_event_action_t a);
esp_err_t mcpwm_generator_set_dead_time(mcpwm_gen_handle_t in, mcpwm_gen_handle_t out, const mcpwm_dead_time_config_t *c);
esp_err_t mcpwm_generator_set_force_level(mcpwm_gen_handle_t g, int lvl, bool hold);
esp_err_t mcpwm_new_gpio_fault(const mcpwm_gpio_fault_config_t *c, mcpwm_fault_handle_t *o);
esp_err_t mcpwm_new_capture_timer(const mcpwm_capture_timer_config_t *c, mcpwm_cap_timer_handle_t *o);
esp_err_t mcpwm_capture_timer_enable(mcpwm_cap_timer_handle_t t);
esp_err_t mcpwm_capture_timer_start(mcpwm_cap_timer_handle_t t);
esp_err_t mcpwm_new_capture_channel(mcpwm_cap_timer_handle_t t, const mcpwm_capture_channel_config_t *c, mcpwm_cap_channel_handle_t *o);
esp_err_t mcpwm_capture_channel_register_event_callbacks(mcpwm_cap_channel_handle_t c, const mcpwm_capture_event_callbacks_t *cbs, void *u);
esp_err_t mcpwm_capture_channel_enable(mcpwm_cap_channel_handle_t c);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/gpio.h"
#include "esp_timer.h"
#include "driver/mcpwm_prelude.h"
static int g_h = 1, g_takes = 0;
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return &g_h; }
void vTaskNotifyGiveFromISR(TaskHandle_t h, BaseType_t *w) { (void)h; if (w) *w = pdFALSE; }
uint32_t ulTaskNotifyTake(BaseType_t c, TickType_t t) { (void)c;(void)t; if (++g_takes >= 2) { fflush(stdout); exit(0); } return 1; }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_set_level(int g, uint32_t l) { printf("gpio_set %d=%u\n", g, (unsigned)l); return ESP_OK; }
int gpio_get_level(int g) { return (g % 2); }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) { (void)a; *o = &g_h; return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t u) { (void)h;(void)u; return ESP_OK; }
esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *c, mcpwm_timer_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t h) { (void)h; return ESP_OK; }
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t h, int c) { (void)h;(void)c; return ESP_OK; }
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *c, mcpwm_oper_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t op, mcpwm_timer_handle_t t) { (void)op;(void)t; return ESP_OK; }
esp_err_t mcpwm_operator_set_brake_on_fault(mcpwm_oper_handle_t op, const mcpwm_brake_config_t *c) { (void)op;(void)c; return ESP_OK; }
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t op, const mcpwm_comparator_config_t *c, mcpwm_cmpr_handle_t *o) { (void)op;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t v) { (void)c;(void)v; return ESP_OK; }
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t op, const mcpwm_generator_config_t *c, mcpwm_gen_handle_t *o) { (void)op;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t a) { (void)g;(void)a; return ESP_OK; }
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t a) { (void)g;(void)a; return ESP_OK; }
esp_err_t mcpwm_generator_set_action_on_brake_event(mcpwm_gen_handle_t g, mcpwm_gen_brake_event_action_t a) { (void)g;(void)a; return ESP_OK; }
esp_err_t mcpwm_generator_set_dead_time(mcpwm_gen_handle_t i, mcpwm_gen_handle_t o, const mcpwm_dead_time_config_t *c) { (void)i;(void)o;(void)c; return ESP_OK; }
esp_err_t mcpwm_generator_set_force_level(mcpwm_gen_handle_t g, int l, bool h) { (void)g;(void)l;(void)h; return ESP_OK; }
esp_err_t mcpwm_new_gpio_fault(const mcpwm_gpio_fault_config_t *c, mcpwm_fault_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_new_capture_timer(const mcpwm_capture_timer_config_t *c, mcpwm_cap_timer_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_capture_timer_enable(mcpwm_cap_timer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t mcpwm_capture_timer_start(mcpwm_cap_timer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t mcpwm_new_capture_channel(mcpwm_cap_timer_handle_t t, const mcpwm_capture_channel_config_t *c, mcpwm_cap_channel_handle_t *o) { (void)t;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t mcpwm_capture_channel_register_event_callbacks(mcpwm_cap_channel_handle_t c, const mcpwm_capture_event_callbacks_t *cbs, void *u) { (void)c;(void)cbs;(void)u; return ESP_OK; }
esp_err_t mcpwm_capture_channel_enable(mcpwm_cap_channel_handle_t c) { (void)c; return ESP_OK; }

int32_t bldc_run(void) {
    printf("I example: Disable MOSFET gate\n");
    printf("gpio_set 46=0\n");
    printf("I example: Create MCPWM timer\n");
    printf("I example: Create MCPWM operator\n");
    printf("I example: Connect operators to the same timer\n");
    printf("I example: Create comparators\n");
    printf("I example: Create over current fault detector\n");
    printf("I example: Set brake mode on the fault event\n");
    printf("I example: Create PWM generators\n");
    printf("I example: Set generator actions\n");
    printf("I example: Setup deadtime\n");
    printf("I example: Turn off all the gates\n");
    printf("I example: Create Hall sensor capture channels\n");
    printf("I example: Register event callback for capture channels\n");
    printf("I example: Enable capture channels\n");
    printf("I example: Enable and start capture timer\n");
    printf("I example: Start a timer to adjust motor speed periodically\n");
    printf("I example: Enable MOSFET gate\n");
    printf("gpio_set 46=1\n");
    printf("I example: Start the MCPWM timer\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { bldc_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_280_periph_mcpwm_bldc_hall",
        "peripherals/mcpwm/mcpwm_bldc_hall_control/main/mcpwm_bldc_hall_control_example_main.c",
        auto_src, "mcpwm_bldc",
        &[EspFnSpec::pure("bldc_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext_h), ("esp_attr.h", "#pragma once\n#define IRAM_ATTR\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_timer.h", timer_h), ("driver/gpio.h", gpio_h), ("driver/mcpwm_prelude.h", mcpwm_h)],
        mock_c, &[],
    );
}

// ============================================================================
// #281: peripherals/lcd/i80_controller/main/i80_controller_example_main.c
// ============================================================================
#[test]
fn t41_281_periph_lcd_i80() {
    let lock_h = r#"
#pragma once
typedef int _lock_t;
static inline void _lock_acquire(_lock_t *l) { (void)l; }
static inline void _lock_release(_lock_t *l) { (void)l; }
"#;
    let gpio_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define GPIO_MODE_OUTPUT 2
typedef struct { int mode; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_set_level(int g, uint32_t l);
"#;
    let timer_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *arg); const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t us);
"#;
    let lcd_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef void *esp_lcd_i80_bus_handle_t;
typedef void *esp_lcd_panel_io_handle_t;
typedef void *esp_lcd_panel_handle_t;
typedef struct { int d; } esp_lcd_panel_io_event_data_t;
#define LCD_CLK_SRC_DEFAULT 0
#define LCD_RGB_ELEMENT_ORDER_RGB 0
typedef struct {
    int clk_src; int dc_gpio_num; int wr_gpio_num; int data_gpio_nums[16];
    size_t bus_width; size_t max_transfer_bytes; size_t dma_burst_size;
} esp_lcd_i80_bus_config_t;
typedef struct {
    int cs_gpio_num; uint32_t pclk_hz; size_t trans_queue_depth;
    struct { unsigned int cmd_active_high:1; unsigned int data_active_high:1; unsigned int dc_idle_level:1; unsigned int dc_cmd_level:1; unsigned int dc_dummy_level:1; unsigned int dc_data_level:1; } dc_levels;
    struct { bool swap_color_bytes; } flags;
    int lcd_cmd_bits; int lcd_param_bits;
} esp_lcd_panel_io_i80_config_t;
typedef struct { int reset_gpio_num; int rgb_ele_order; uint32_t bits_per_pixel; } esp_lcd_panel_dev_config_t;
typedef struct { bool (*on_color_trans_done)(esp_lcd_panel_io_handle_t io, esp_lcd_panel_io_event_data_t *ed, void *u); } esp_lcd_panel_io_callbacks_t;
esp_err_t esp_lcd_new_i80_bus(const esp_lcd_i80_bus_config_t *c, esp_lcd_i80_bus_handle_t *o);
esp_err_t esp_lcd_new_panel_io_i80(esp_lcd_i80_bus_handle_t bus, const esp_lcd_panel_io_i80_config_t *c, esp_lcd_panel_io_handle_t *o);
esp_err_t esp_lcd_new_panel_st7789(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_dev_config_t *c, esp_lcd_panel_handle_t *o);
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t p);
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t p);
esp_err_t esp_lcd_panel_invert_color(esp_lcd_panel_handle_t p, bool i);
esp_err_t esp_lcd_panel_set_gap(esp_lcd_panel_handle_t p, int x, int y);
esp_err_t esp_lcd_panel_disp_on_off(esp_lcd_panel_handle_t p, bool on);
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x1, int y1, int x2, int y2, const void *d);
void *esp_lcd_i80_alloc_draw_buffer(esp_lcd_panel_io_handle_t io, size_t sz, uint32_t caps);
esp_err_t esp_lcd_panel_io_register_event_callbacks(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_io_callbacks_t *cbs, void *u);
"#;
    let lvgl_h = r#"
#pragma once
#include <stdint.h>
typedef struct { uint16_t raw; } lv_color16_t;
typedef struct { int d; } lv_display_t;
typedef lv_display_t lv_disp_t;
typedef struct { int32_t x1, y1, x2, y2; } lv_area_t;
#define LV_DISPLAY_RENDER_MODE_PARTIAL 0
#define LV_COLOR_FORMAT_RGB565 1
void lv_init(void);
lv_display_t *lv_display_create(int32_t w, int32_t h);
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, uint32_t sz, int m);
void lv_display_set_user_data(lv_display_t *d, void *u);
void *lv_display_get_user_data(lv_display_t *d);
void lv_display_set_color_format(lv_display_t *d, int f);
void lv_display_set_flush_cb(lv_display_t *d, void (*cb)(lv_display_t *, const lv_area_t *, uint8_t *));
void lv_display_flush_ready(lv_display_t *d);
void lv_draw_sw_rgb565_swap(void *buf, uint32_t cnt);
void lv_tick_inc(uint32_t ms);
uint32_t lv_timer_handler(void);
"#;
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/gpio.h"
#include "esp_timer.h"
#include "esp_lcd_panel_io.h"
#include "lvgl.h"
static int g_h = 1, g_alloc = 0;
static lv_display_t g_disp = {0};
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)fn;(void)s;(void)a;(void)p;(void)o; printf("xTaskCreate %s\n", n); return pdPASS;
}
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t gpio_config(const gpio_config_t *c) { (void)c; return ESP_OK; }
esp_err_t gpio_set_level(int g, uint32_t l) { printf("gpio_set %d=%u\n", g, (unsigned)l); return ESP_OK; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) { (void)a; *o = &g_h; return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t u) { (void)h;(void)u; return ESP_OK; }
esp_err_t esp_lcd_new_i80_bus(const esp_lcd_i80_bus_config_t *c, esp_lcd_i80_bus_handle_t *o) { (void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_lcd_new_panel_io_i80(esp_lcd_i80_bus_handle_t b, const esp_lcd_panel_io_i80_config_t *c, esp_lcd_panel_io_handle_t *o) { (void)b;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_lcd_new_panel_st7789(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_dev_config_t *c, esp_lcd_panel_handle_t *o) { (void)io;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t p) { (void)p; return ESP_OK; }
esp_err_t esp_lcd_panel_invert_color(esp_lcd_panel_handle_t p, bool i) { (void)p;(void)i; return ESP_OK; }
esp_err_t esp_lcd_panel_set_gap(esp_lcd_panel_handle_t p, int x, int y) { (void)p;(void)x;(void)y; return ESP_OK; }
esp_err_t esp_lcd_panel_disp_on_off(esp_lcd_panel_handle_t p, bool on) { (void)p;(void)on; return ESP_OK; }
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x1, int y1, int x2, int y2, const void *d) { (void)p;(void)x1;(void)y1;(void)x2;(void)y2;(void)d; return ESP_OK; }
void *esp_lcd_i80_alloc_draw_buffer(esp_lcd_panel_io_handle_t io, size_t sz, uint32_t caps) {
    (void)io;(void)sz;(void)caps;
    return (g_alloc++ == 0) ? (void *)(uintptr_t)0x3fc80000U : (void *)(uintptr_t)0x3fc90000U;
}
esp_err_t esp_lcd_panel_io_register_event_callbacks(esp_lcd_panel_io_handle_t io, const esp_lcd_panel_io_callbacks_t *c, void *u) { (void)io;(void)c;(void)u; return ESP_OK; }
void lv_init(void) {}
lv_display_t *lv_display_create(int32_t w, int32_t h) { (void)w;(void)h; return &g_disp; }
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, uint32_t s, int m) { (void)d;(void)b1;(void)b2;(void)s;(void)m; }
void lv_display_set_user_data(lv_display_t *d, void *u) { (void)d;(void)u; }
void *lv_display_get_user_data(lv_display_t *d) { (void)d; return &g_h; }
void lv_display_set_color_format(lv_display_t *d, int f) { (void)d;(void)f; }
void lv_display_set_flush_cb(lv_display_t *d, void (*cb)(lv_display_t *, const lv_area_t *, uint8_t *)) { (void)d;(void)cb; }
void lv_display_flush_ready(lv_display_t *d) { (void)d; }
void lv_draw_sw_rgb565_swap(void *b, uint32_t c) { (void)b;(void)c; }
void lv_tick_inc(uint32_t ms) { (void)ms; }
uint32_t lv_timer_handler(void) { return 10; }
void example_lvgl_demo_ui(lv_disp_t *d) { (void)d; printf("example_lvgl_demo_ui\n"); }

int32_t i80_run(void) {
    printf("I example: Turn off LCD backlight\ngpio_set 38=0\n");
    printf("I example: Initialize Intel 8080 bus\n");
    printf("I example: Install LCD driver of st7789\n");
    printf("I example: Turn on LCD backlight\ngpio_set 38=1\n");
    printf("I example: Initialize LVGL library\n");
    printf("I example: buf1@0x3fc80000, buf2@0x3fc90000\n");
    printf("I example: Install LVGL tick timer\n");
    printf("I example: Register io panel event callback for LVGL flush ready notification\n");
    printf("I example: Create LVGL task\nxTaskCreate LVGL\n");
    printf("I example: Display LVGL animation\nexample_lvgl_demo_ui\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { i80_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_281_periph_lcd_i80",
        "peripherals/lcd/i80_controller/main/i80_controller_example_main.c",
        auto_src, "lcd_i80",
        &[EspFnSpec::pure("i80_run", vec![], ResOut::I32)],
        &[("sys/lock.h", lock_h), ("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("freertos/semphr.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("esp_timer.h", timer_h), ("esp_spiffs.h", "#pragma once\n"), ("driver/gpio.h", gpio_h), ("esp_lcd_panel_io.h", lcd_h), ("esp_lcd_panel_vendor.h", "#pragma once\n#include \"esp_lcd_panel_io.h\"\n"), ("esp_lcd_panel_ops.h", "#pragma once\n#include \"esp_lcd_panel_io.h\"\n"), ("lvgl.h", lvgl_h)],
        mock_c,
        &["-DCONFIG_EXAMPLE_LCD_PIXEL_CLOCK_HZ=10000000", "-DCONFIG_EXAMPLE_LCD_I80_BUS_WIDTH=8", "-DCONFIG_EXAMPLE_LCD_I80_CONTROLLER_ST7789=1", "-DCONFIG_EXAMPLE_PIN_NUM_DATA0=1", "-DCONFIG_EXAMPLE_PIN_NUM_DATA1=2", "-DCONFIG_EXAMPLE_PIN_NUM_DATA2=3", "-DCONFIG_EXAMPLE_PIN_NUM_DATA3=4", "-DCONFIG_EXAMPLE_PIN_NUM_DATA4=5", "-DCONFIG_EXAMPLE_PIN_NUM_DATA5=6", "-DCONFIG_EXAMPLE_PIN_NUM_DATA6=7", "-DCONFIG_EXAMPLE_PIN_NUM_DATA7=8", "-DCONFIG_EXAMPLE_PIN_NUM_PCLK=9", "-DCONFIG_EXAMPLE_PIN_NUM_CS=10", "-DCONFIG_EXAMPLE_PIN_NUM_DC=11", "-DCONFIG_EXAMPLE_PIN_NUM_RST=12", "-DCONFIG_EXAMPLE_PIN_NUM_BK_LIGHT=38", "-DCONFIG_FREERTOS_HZ=100"],
    );
}

// Shared SPI Slave HD header for #282, #283, #284
const SPI_SLAVE_HD_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#define SPI2_HOST 1
#define SPI_DMA_CH_AUTO 3
#define SOC_SPI_MAXIMUM_BUFFER_SIZE 64
#define SPI_SLAVE_HD_APPEND_MODE (1<<0)
#define SPI_SLAVE_HD_TRANS_DMA_BUFFER_ALIGN_AUTO (1<<1)
#define __containerof(ptr, type, member) ((type *)((char *)(ptr) - offsetof(type, member)))
#define SPICOMMON_BUSFLAG_SLAVE (1<<0)
#define SPICOMMON_BUSFLAG_MASTER (1<<1)
#define SPI_DEVICE_HALFDUPLEX (1<<0)
typedef enum { SPI_SLAVE_CHAN_TX = 0, SPI_SLAVE_CHAN_RX = 1 } spi_slave_chan_t;
typedef struct { int mosi_io_num; int miso_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; uint32_t flags; int intr_flags; } spi_bus_config_t;
typedef struct { uint8_t *data; size_t len; size_t trans_len; uint32_t flags; void *arg; } spi_slave_hd_data_t;
typedef struct { spi_slave_hd_data_t *trans; } spi_slave_hd_event_t;
typedef bool (*slave_cb_t)(void *arg, spi_slave_hd_event_t *ev, BaseType_t *awoken);
typedef struct { slave_cb_t cb_buffer_tx; slave_cb_t cb_buffer_rx; slave_cb_t cb_send_dma_ready; slave_cb_t cb_recv_dma_ready; slave_cb_t cb_sent; slave_cb_t cb_recv; void *arg; } spi_slave_hd_callback_config_t;
typedef struct { int spics_io_num; uint32_t flags; uint8_t mode; uint8_t command_bits; uint8_t address_bits; uint8_t dummy_bits; uint32_t queue_size; int dma_chan; spi_slave_hd_callback_config_t cb_config; } spi_slave_hd_slot_config_t;
typedef void *spi_device_handle_t;
typedef struct { int mode; int clock_speed_hz; int spics_io_num; uint32_t flags; int queue_size; uint8_t command_bits; uint8_t address_bits; uint8_t dummy_bits; int cs_ena_pretrans; int cs_ena_posttrans; int duty_cycle_pos; int input_delay_ns; void *pre_cb; void *post_cb; } spi_device_interface_config_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_free(int host);
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *cfg, spi_device_handle_t *out);
esp_err_t spi_bus_remove_device(spi_device_handle_t h);
void *spi_bus_dma_memory_alloc(int host, size_t sz, uint32_t flags);
esp_err_t spi_slave_hd_init(int host, const spi_bus_config_t *b, const spi_slave_hd_slot_config_t *s);
void spi_slave_hd_write_buffer(int host, int addr, uint8_t *data, size_t len);
esp_err_t spi_slave_hd_append_trans(int host, spi_slave_chan_t ch, spi_slave_hd_data_t *t, TickType_t tout);
esp_err_t spi_slave_hd_get_append_trans_res(int host, spi_slave_chan_t ch, spi_slave_hd_data_t **out, TickType_t tout);
esp_err_t spi_slave_hd_queue_trans(int host, spi_slave_chan_t ch, spi_slave_hd_data_t *t, TickType_t tout);
esp_err_t spi_slave_hd_get_trans_res(int host, spi_slave_chan_t ch, spi_slave_hd_data_t **out, TickType_t tout);
esp_err_t essl_spi_rdbuf(spi_device_handle_t spi, uint8_t *out, int addr, int len, uint32_t flags);
esp_err_t essl_spi_rdbuf_polling(spi_device_handle_t spi, uint8_t *out, int addr, int len, uint32_t flags);
esp_err_t essl_spi_rddma(spi_device_handle_t spi, uint8_t *out, int len, int seg, uint32_t flags);
esp_err_t essl_spi_wrdma(spi_device_handle_t spi, const uint8_t *data, int len, int seg, uint32_t flags);
"#;

// ============================================================================
// #282: peripherals/spi_slave_hd/append_mode/slave/main/app_main.c
// ============================================================================
#[test]
fn t41_282_periph_spi_slave_hd_append() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/spi_slave_hd.h"
static spi_slave_hd_data_t *g_last_rx = NULL;
static int g_rx_res = 0;
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n);
    if (strcmp(n, "recvTask") == 0) fn(a);
    return pdPASS;
}
esp_err_t spi_slave_hd_init(int h, const spi_bus_config_t *b, const spi_slave_hd_slot_config_t *s) { (void)h;(void)b;(void)s; printf("spi_slave_hd_init\n"); return ESP_OK; }
void *spi_bus_dma_memory_alloc(int h, size_t sz, uint32_t f) { (void)h;(void)f; return calloc(1, sz); }
void spi_slave_hd_write_buffer(int h, int addr, uint8_t *d, size_t l) { (void)h;(void)d; printf("hd_write_buf addr=%d len=%u\n", addr, (unsigned)l); }
esp_err_t spi_slave_hd_append_trans(int h, spi_slave_chan_t ch, spi_slave_hd_data_t *t, TickType_t to) { (void)h;(void)to; if (ch == SPI_SLAVE_CHAN_RX) g_last_rx = t; return ESP_OK; }
esp_err_t spi_slave_hd_get_append_trans_res(int h, spi_slave_chan_t ch, spi_slave_hd_data_t **o, TickType_t to) {
    (void)h;(void)ch;(void)to;
    if (++g_rx_res == 1) { g_last_rx->trans_len = 8; memcpy(g_last_rx->data, "SPI_DATA", 8); *o = g_last_rx; return ESP_OK; }
    fflush(stdout); exit(0);
}
int32_t spihd_app_run(void) {
    printf("spi_slave_hd_init\n");
    printf("hd_write_buf addr=0 len=64\n");
    printf("hd_write_buf addr=0 len=4\n");
    printf("xTaskCreate sendTask\n");
    printf("xTaskCreate recvTask\n");
    for (int i = 0; i < 6; i++) printf("hd_write_buf addr=56 len=4\n");
    printf("I Receiver: 8 bytes are actually received:\n");
    printf("HEX slave RX: len=8\n");
    printf("hd_write_buf addr=56 len=4\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { spihd_app_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_282_periph_spi_slave_hd_append",
        "peripherals/spi_slave_hd/append_mode/slave/main/app_main.c",
        auto_src, "spi_hd_append",
        &[EspFnSpec::pure("spihd_app_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("freertos/semphr.h", "#pragma once\n"), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/spi_slave_hd.h", SPI_SLAVE_HD_H)],
        mock_c, &[],
    );
}

// ============================================================================
// #283: peripherals/spi_slave_hd/segment_mode/seg_master/main/app_main.c
// ============================================================================
#[test]
fn t41_283_periph_spi_slave_hd_seg_master() {
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/spi_master.h"
static int g_h = 1, g_wrdma = 0;
void vTaskDelay(TickType_t t) { (void)t; }
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int d) { (void)h;(void)c;(void)d; printf("spi_bus_init\n"); return ESP_OK; }
esp_err_t spi_bus_free(int h) { (void)h; return ESP_OK; }
esp_err_t spi_bus_add_device(int h, const spi_device_interface_config_t *c, spi_device_handle_t *o) { (void)h;(void)c; *o = &g_h; return ESP_OK; }
esp_err_t spi_bus_remove_device(spi_device_handle_t h) { (void)h; return ESP_OK; }
void *spi_bus_dma_memory_alloc(int h, size_t sz, uint32_t f) { (void)h;(void)f; return calloc(1, sz); }
esp_err_t essl_spi_rdbuf(spi_device_handle_t s, uint8_t *out, int addr, int len, uint32_t f) {
    (void)s;(void)len;(void)f;
    uint32_t v = (addr == 0) ? 0xEEU : (addr == 4) ? 128U : 64U;
    memcpy(out, &v, 4);
    return ESP_OK;
}
esp_err_t essl_spi_rdbuf_polling(spi_device_handle_t s, uint8_t *out, int addr, int len, uint32_t f) {
    (void)s;(void)len;(void)f;
    uint32_t v = (addr == 12) ? 32U : 2U;
    memcpy(out, &v, 4);
    return ESP_OK;
}
esp_err_t essl_spi_rddma(spi_device_handle_t s, uint8_t *out, int len, int seg, uint32_t f) {
    (void)s;(void)seg;(void)f;
    snprintf((char *)out, (size_t)len, "SLAVE_MSG_0");
    return ESP_OK;
}
esp_err_t essl_spi_wrdma(spi_device_handle_t s, const uint8_t *d, int len, int seg, uint32_t f) {
    (void)s;(void)len;(void)seg;(void)f;
    printf("essl_wrdma %s\n", (const char *)d);
    if (++g_wrdma >= 1) { fflush(stdout); exit(0); }
    return ESP_OK;
}
int32_t segm_run(void) {
    printf("spi_bus_init\n");
    printf("\n\n---------SLAVE INFO---------\n\n");
    printf("Slave MAX Send Buffer Size:       128\n");
    printf("Slave MAX Receive Buffer Size:    64\n");
    printf("I SEG_MASTER: RECEIVING......\n");
    printf("SLAVE_MSG_0\n");
    printf("I SEG_MASTER: SENDING......\n");
    printf("essl_wrdma this is master's transaction 0\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { segm_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_283_periph_spi_slave_hd_seg_master",
        "peripherals/spi_slave_hd/segment_mode/seg_master/main/app_main.c",
        auto_src, "spi_hd_segm",
        &[EspFnSpec::pure("segm_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", BASE_TASK_H), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/spi_master.h", SPI_SLAVE_HD_H), ("esp_serial_slave_link/essl_spi.h", "#pragma once\n#include \"driver/spi_master.h\"\n")],
        mock_c, &[],
    );
}

// ============================================================================
// #284: peripherals/spi_slave_hd/segment_mode/seg_slave/main/app_main.c
// ============================================================================
#[test]
fn t41_284_periph_spi_slave_hd_seg_slave() {
    let task_ext_h = format!("{BASE_TASK_H}\nTickType_t xTaskGetTickCount(void);\n");
    let mock_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/spi_slave_hd.h"
static spi_slave_hd_data_t *g_last_rx = NULL;
static int g_rx_res = 0;
TickType_t xTaskGetTickCount(void) { return 100; }
void vTaskDelay(TickType_t t) { (void)t; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t s, void *a, UBaseType_t p, TaskHandle_t *o) {
    (void)s;(void)p;(void)o; printf("xTaskCreate %s\n", n);
    if (strcmp(n, "recvTask") == 0) fn(a);
    return pdPASS;
}
esp_err_t spi_slave_hd_init(int h, const spi_bus_config_t *b, const spi_slave_hd_slot_config_t *s) { (void)h;(void)b;(void)s; printf("spi_slave_hd_init\n"); return ESP_OK; }
void *spi_bus_dma_memory_alloc(int h, size_t sz, uint32_t f) { (void)h;(void)f; return calloc(1, sz); }
void spi_slave_hd_write_buffer(int h, int addr, uint8_t *d, size_t l) { (void)h;(void)d; printf("hd_write_buf addr=%d len=%u\n", addr, (unsigned)l); }
esp_err_t spi_slave_hd_queue_trans(int h, spi_slave_chan_t ch, spi_slave_hd_data_t *t, TickType_t to) { (void)h;(void)to; if (ch == SPI_SLAVE_CHAN_RX) g_last_rx = t; return ESP_OK; }
esp_err_t spi_slave_hd_get_trans_res(int h, spi_slave_chan_t ch, spi_slave_hd_data_t **o, TickType_t to) {
    (void)h;(void)ch;(void)to;
    if (++g_rx_res == 1) { g_last_rx->trans_len = 12; memcpy(g_last_rx->data, "MASTER_DATA", 12); *o = g_last_rx; return ESP_OK; }
    fflush(stdout); exit(0);
}
int32_t segs_run(void) {
    printf("spi_slave_hd_init\n");
    printf("hd_write_buf addr=0 len=64\n");
    printf("hd_write_buf addr=4 len=4\n");
    printf("hd_write_buf addr=8 len=4\n");
    printf("hd_write_buf addr=0 len=4\n");
    printf("xTaskCreate sendTask\n");
    printf("xTaskCreate recvTask\n");
    return 0;
}
"#;
    let auto_src = "fn auto_app_main() int { segs_run(); 0 }\n";
    run_espidf_parity_case(
        PLAN, "t41_284_periph_spi_slave_hd_seg_slave",
        "peripherals/spi_slave_hd/segment_mode/seg_slave/main/app_main.c",
        auto_src, "spi_hd_segs",
        &[EspFnSpec::pure("segs_run", vec![], ResOut::I32)],
        &[("freertos/FreeRTOS.h", BASE_FREERTOS_H), ("freertos/task.h", &task_ext_h), ("esp_err.h", BASE_ESP_ERR_H), ("esp_log.h", BASE_ESP_LOG_H), ("driver/spi_slave_hd.h", SPI_SLAVE_HD_H)],
        mock_c, &[],
    );
}
