# PLAN-1613: Official ESP-IDF v5.5.2 Examples Wave 40 (Tier 43 — 300-Example Milestone: System Part 1, 19 Examples)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Smash past the **300-example milestone** by expanding 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **291** to **310** (**+19**), leaving only **15** `system` examples to close `system` to 100% in Wave 41.

## Scope (19 Official ESP-IDF v5.5.2 System Examples)
1. `t43_291`: `system/startup_time/main/hello_world_main.c`
2. `t43_292`: `system/ota/otatool/main/otatool_main.c`
3. `t43_293`: `system/unit_test/main/example_unit_test_main.c`
4. `t43_294`: `system/unit_test/test/main/example_unit_test_test.c`
5. `t43_295`: `system/ipc/ipc_isr/riscv/main/main.c`
6. `t43_296`: `system/ipc/ipc_isr/xtensa/main/main.c`
7. `t43_297`: `system/app_trace_basic/main/app_trace_basic_example_main.c`
8. `t43_298`: `system/gdbstub/main/gdbstub_main.c`
9. `t43_299`: `system/gcov/main/gcov_example_main.c`
10. `t43_300`: `system/ulp/lp_core/debugging/main/lp_debug_main.c` (**300-Example Milestone!**)
11. `t43_301`: `system/ulp/lp_core/lp_timer_interrupt/main/lp_interrupts_main.c`
12. `t43_302`: `system/ulp/lp_core/interrupt/main/lp_interrupts_main.c`
13. `t43_303`: `system/ulp/lp_core/build_system/main/lp_core_build_system_example_main.c`
14. `t43_304`: `system/ulp/lp_core/lp_uart/lp_uart_char_seq_wakeup/main/lp_uart_main.c`
15. `t43_305`: `system/ulp/lp_core/lp_uart/lp_uart_print/main/lp_uart_main.c`
16. `t43_306`: `system/ulp/lp_core/gpio/main/lp_core_gpio_example_main.c`
17. `t43_307`: `system/ulp/lp_core/gpio_wakeup/main/lp_core_gpio_wake_up_example_main.c`
18. `t43_308`: `system/ulp/ulp_riscv/uart_print/main/ulp_riscv_example_main.c`
19. `t43_309`: `system/ulp/ulp_riscv/gpio_interrupt/main/ulp_riscv_gpio_intr_example_main.c`

## Acceptance Contract
- All 19 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
