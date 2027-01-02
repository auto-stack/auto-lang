# PLAN-1614: Official ESP-IDF v5.5.2 Examples Wave 41 (Tier 44 — System Finale: Final 15 Examples, Closes `system` to 100%)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **310** to **325** (**+15**), **closing the entire `system` category to 100% (65/65)** and bringing **18 / 19** C-bearing ESP-IDF v5.5.2 categories to **100%** (leaving only `bluetooth`).

## Scope (Final 15 Official ESP-IDF v5.5.2 System Examples)
1. `t44_310`: `system/freertos/basic_freertos_smp_usage/main/basic_freertos_smp_usage.c`
2. `t44_311`: `system/ulp/lp_core/lp_spi/main/lp_spi_main.c`
3. `t44_312`: `system/sysview_tracing_heap_log/main/sysview_heap_log.c`
4. `t44_313`: `system/heap_task_tracking/basic/main/heap_task_tracking_main.c`
5. `t44_314`: `system/ulp/ulp_fsm/ulp_adc/main/ulp_adc_example_main.c`
6. `t44_315`: `system/ulp/ulp_riscv/touch/main/ulp_riscv_touch_example_main.c`
7. `t44_316`: `system/ulp/ulp_fsm/ulp/main/ulp_example_main.c`
8. `t44_317`: `system/app_trace_to_plot/main/app_trace_to_plot.c`
9. `t44_318`: `system/sysview_tracing/main/sysview_tracing.c`
10. `t44_319`: `system/console/advanced/main/console_example_main.c`
11. `t44_320`: `system/heap_task_tracking/advanced/main/heap_task_tracking_advanced_main.c`
12. `t44_321`: `system/ulp/lp_core/lp_touch/main/lp_touch_main.c`
13. `t44_322`: `system/ota/partitions_ota/main/app_main.c`
14. `t44_323`: `system/ulp/ulp_riscv/i2c/main/ulp_riscv_rtc_i2c_example_main.c`
15. `t44_324`: `system/ota/advanced_https_ota/main/advanced_https_ota_example.c`

## Acceptance Contract
- All 15 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
