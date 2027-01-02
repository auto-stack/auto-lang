# PLAN-1606: Official ESP-IDF v5.5.2 Examples Wave 33 (Tier 36, Examples #232–#245 — `build_system` & `storage` to 100%)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1606-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1606/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1606`

## Goal

Expand 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 coverage from **232** to **246** verified official examples (**+14**), closing out BOTH `build_system` (6/6) and `storage` (8/8) to **100% C completion** (bringing total 100%-complete C categories to **13 / 18**), with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example.

## Wave 33 Roster (Tier 36 — Examples #232–#245)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 232 | `t36_232` | `build_system` | `build_system/cmake/import_prebuilt/prebuilt/main/main.c` | Prebuilt Library Hello World |
| 233 | `t36_233` | `build_system` | `build_system/cmake/component_manager/main/component_manager.c` | IDF Component Manager Demo (`cmp_hello`) |
| 234 | `t36_234` | `build_system` | `build_system/cmake/plugins/main/plugins_example_main.c` | CMake Plugins Registry (`list` + `greet`) |
| 235 | `t36_235` | `build_system` | `build_system/cmake/import_prebuilt/main/main.c` | Prebuilt Static Library Call (`prebuilt_func`) |
| 236 | `t36_236` | `build_system` | `build_system/wrappers/main/app_wrapper.c` | Linker `--wrap=esp_restart` Interposition |
| 237 | `t36_237` | `build_system` | `build_system/cmake/multi_config/main/multi_config_example_main.c` | Multi-Config Product Dispatch (`func()`) |
| 238 | `t36_238` | `storage` | `storage/nvs/nvs_bootloader/main/bootloader_hooks_example_main.c` | NVS Bootloader App Entry |
| 239 | `t36_239` | `storage` | `storage/parttool/main/parttool_main.c` | Partition Tool Entry |
| 240 | `t36_240` | `storage` | `storage/custom_flash_driver/main/main.c` | Custom SPI Flash Chip Driver Override |
| 241 | `t36_241` | `storage` | `storage/partition_api/partition_mmap/main/main.c` | Flash Partition Memory-Mapped Read (fixed VA) |
| 242 | `t36_242` | `storage` | `storage/spiffsgen/main/spiffsgen_example_main.c` | SPIFFS Image Mount, Info & File Access |
| 243 | `t36_243` | `storage` | `storage/nvs/nvs_rw_blob/main/nvs_blob_example_main.c` | NVS Struct & Dynamic Array Blob R/W |
| 244 | `t36_244` | `storage` | `storage/nvs/nvs_console/main/nvs_console_main.c` | NVS Interactive Console + FATFS History |
| 245 | `t36_245` | `storage` | `storage/perf_benchmark/main/perf_benchmark_example_main.c` | Storage Perf Benchmark (SPI Flash + SD Card 7-Mode Suite) |
