# M6 C1 · 四类冻结工作量同源成本对照与预算实测（PLAN-1493）

[PLAN-1493](../plans/1493-m6-aace-workload-cost-comparison.md) · [M6 服务清单 §5](m6-service-inventory.md) · [Gen1 构建模式指南](gen1-build-modes.md) · [M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) · [PLAN-1472 报告](../reports/plan-1472.md) · [PLAN-1474 报告](../reports/plan-1474.md) · [PLAN-1475 报告](../reports/plan-1475.md) · [PLAN-1476 报告](../reports/plan-1476.md)

> **定位与诚实披露**：本文档记录 M6 C1 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上对 [服务清单 §5](m6-service-inventory.md) 全部四类冻结工作量（`W1-LARGE-EMIT`、`W2-COMPILE-CACHE`、`W3-GRAPHICS-BATCH`、`W4-LONG-HOST`）的真实制备与实测结果。全部数据直接源自 `$P/run/c1-report.json`，**先核独立输出与工作量等价，再记录成本**；产品默认保持 **RACE**，AACE 显式启用，`aace-dev` 只读保留。本台账不替代正式压力门禁 `cargo t ace-perf`；凡未达既有预算或建议上界者一律如实标注 `OVER_BUDGET` 并注明根因与优化归属，凡满足待确认建议门槛者标注 `SUGGESTED_PENDING_CONFIRMATION`，绝不事后修改门槛。

---

## 1. 测量环境、冻结输入与一键重放

### 1.1 主机与工具链身份

| 维度 | 实测记录 |
|---|---|
| 目标平台 | Spark Linux ARM64（`aarch64-unknown-linux-gnu`，内核 `6.11.0-1014-nvidia`，20 CPUs） |
| 测量基线提交 | `auto-lang` `be5dd5866a1ca62e629ee9cfc617ab0e71f7919d`（`plan-1493-dev`） |
| Rust 工具链 | `rustc 1.100.1 (20ddd0171 2026-11-25)` · LLVM `23.1.5` · sysroot `ld.lld` |
| 驱动与自测 | [m6_c1_workload_cost.py](../../scripts/m6_c1_workload_cost.py) · [test_m6_c1_workload_cost.py](../../scripts/test_m6_c1_workload_cost.py) |
| 采集时间戳与总耗时 | `2026-12-26T10:56:55Z` · `--run` 总墙钟 `506.19s`（`--prepare` 单独制备） |
| 主机并发负载披露 | 运行期间同机存在并发构建负载（`PLAN-1494` 并行专树），`loadavg`：`[4.98, 3.70, 4.33]` → `[3.25, 3.88, 4.27]`；独立空载复验请直接执行下方 §1.2 一键重放命令 |
| 构建档位说明 | 计时宿主工具（`prepare-gen1`、`m5-frontend-cache`、`m6-query-services`、`m4-project-check`、`m5-project-session`、`m6_session_consumer`）使用 `--release` 制备（与 [Gen1 构建模式指南 §2](gen1-build-modes.md) 对齐）；`ace-aac-bridge`/`gen1-worker` 按指南剥离调试表（`objcopy --strip-debug`）；Rust 集成测试二进制（`plan981`、`p1475_v04`、`p1476_v04`）与 `av-worker`/`ace-linux-ac-lang`/`a2x-worker` 使用 workspace `dev` 制备 |

### 1.2 空载主机一键重放命令

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1493"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
python3 -B scripts/m6_c1_workload_cost.py --prepare --out "$P/run"
python3 -B scripts/m6_c1_workload_cost.py --run --out "$P/run"
python3 -B scripts/test_m6_c1_workload_cost.py
```

输出结构化台账落盘于 `$P/run/c1-report.json`（`schema = m6.c1-workload-cost/1`）；若任一等价断言或终态零残留核验失败，脚本直接以非零状态码退出。

### 1.3 冻结输入核验与先验等价门禁总览

| 样本键 | 关键冻结输入 SHA-256（前 8 位） | 等价性核验 | 终态资源归零 |
|---|---|---|---|
| `W1-LARGE-EMIT` | `semantic_driver.at` (`2879e77c`)、`semantic_tree.at` (`461a2b7c`)、`core_hir.at` (`8ef6a01d`)、`lower_base.at` (`e948c923`) | **PASS**（ELF64 AArch64 合法；`14/257/43` ABC SHA-256 精确匹配冻结值且 `debug==release` 逐字节一致；`14/257/43/17` AV 与 Worker 实跑精确一致；`missing_name` 精确报 `ERROR bind.unresolved 0 23..35` 且无 ABC；1093 外部实跑 `9`/`0`/`5` 精确一致） | `debug_temp_leaks=0`, `release_temp_leaks=0` |
| `W2-COMPILE-CACHE` | `m5-frontend-cache-driver.at` (`aacde4ce`)、`frontend_cache.at` (`a4cec6a8`) | **PASS**（`auto`/`auto-plain` 各 10/10 独立进程暖命中 `hit=true, producer_calls=0` 且 CST/AST 节点与载荷 SHA-256 与冷建逐字节一致；5/5 单文件编辑预读 `hit=false` 且重冷建出新载荷；Direct Rust `m6-query-services` CLI 3/3 与 `v02_body_edit_and_av_auto_plain` 通过） | `auto_live_pages=0`, `auto_plain_live_pages=0` |
| `W3-GRAPHICS-BATCH` | `plan981_age_package_av.rs` (`76ad2151`)、`ffi_frame_1219.rs` (`e4c09fbe`)、`m6_bulk_bindings.py` (`1c6228d2`) | **PASS**（AV/Direct AC/A2R 三端 V01 11 项输出与 `direct_control` 精确一致且 `calls_per_batch=1`；V02 `[3,5,8]` 失败回滚后提交 `[4,6,9]` 且 256 元素边界 `65799` 三端一致；AV/A2R V03 RAII 句柄 `6/6/0`；`plan981_age_package_av` 5/5 通过） | `live_object_drift=0`, `release_balance=0`, `sessions=6/6/0` |
| `W4-LONG-HOST` | `check_session.at` (`d6928b09`)、`project_session.at` (`4431c2a0`)、`selectday/{good,bad_swapped}.at` (`d3b9c89f`/`9bf77b92`)、`panel/gen{1,2,3}*.at` (`b0ca2e99`/`2a270474`/`042d60d9`) | **PASS**（`M4PC/1` 与 `M5PS/1` 均检出 `util.at` UTF-16 `(0,28)..(0,34)` `nosuch`、`SelectDay` `(3,42)..(3,44)` 与 `(3,46)..(3,48)` 及修复清空；`M5PS/1` 6 次取消 `rc=5` 与 5 次迟到 `rc=13` 均保旧；Rust `p1475_v04`、`m6_session_consumer`、`p1476_v04` 5/5 全部通过） | `M5PS/1`: `sessions/results/holds/refs/rows/bytes` 全 `0`；`InProcess`: `live_instances/leases/views/owned_bytes/arena` 全 `0` |

---

## 2. `W1-LARGE-EMIT`（大模块发射）实测对照

### 2.1 Gen1 冷建、无变暖重开与编译器纯执行（Direct AC `debug` vs A2R `release`）

| 测量臂 | 模式 / 路径 | 冷/暖 & 重复 | P50 (ms) | P90 (ms) | Max (ms) | 吞吐 (ops/s) | ELF 体积 (B) | 峰值 RSS (MB) | 较 1449 基线 |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| `prepare-gen1 --mode debug --cold` | Direct AC · Cranelift（零 rustc/A2R） | 冷 · n=3 | `21,237.6` | `23,087.0` | `23,087.0` | `0.046` | `13,376,280`（静态 ELF） | `1,578.7` | **`-3.64%`**（基线 `22,040`） |
| `prepare-gen1 --mode release --cold` | A2R → `rustc -C opt-level=3` | 冷 · n=3 | `69,369.0` | `70,240.4` | `70,240.4` | `0.014` | `9,921,376` | `1,808.4` | **`+0.75%`**（基线 `68,850`） |
| `prepare-gen1 --mode debug` | 无变缓存命中（5/5 hit） | 暖 · n=5 | `193.9` | `211.0` | `211.0` | `5.090` | 同上 | `84.4` | 基线 `170`（**≤ 1s**） |
| `prepare-gen1 --mode release` | 无变缓存命中（5/5 hit） | 暖 · n=5 | `189.7` | `192.7` | `192.7` | `5.306` | 同上 | `81.2` | 基线 `160`（**≤ 1s**） |
| Gen1 编译器纯执行（单例 `14`） | `debug`（Cranelift） | 暖件 · n=5 | `752.2` | `767.2` | `767.2` | `1.324` | — | `15.0` | — |
| Gen1 编译器纯执行（单例 `14`） | `release`（LLVM O3） | 暖件 · n=5 | `24.8` | `25.7` | `25.7` | `43.325` | — | `6.5` | 比 `debug` 快 **30.3×** |
| Gen1 编译器纯执行（5 例批） | `debug` / `release` | 批=5 · n=5 | `3,581.8` / `99.3` | `3,596.0` / `112.5` | `3,596.0` / `112.5` | `1.40` / `49.40` 例/s | — | `15.0` / `6.5` | `release` 快 **36.1×** |

**冷建收据分段（末轮 `preparation.receipt.json`）**：
- `debug`（Direct AC，2,373 单元，`rustc_invoked=false, a2r_invoked=false`）：`check = 3,097 ms`、`lowering = 2,300 ms`、`units_admit = 11,270 ms`、`emit = 2,853 ms`、`link = 310 ms`、`total = 20,314 ms`。
- `release`（A2R，`rustc_invoked=true, a2r_invoked=true`）：`gen0-check = 3,102 ms`、`a2r-emit = 6,360 ms`、`rustc-link = 60,342 ms`、`total = 70,065 ms`。

### 2.2 1093 同步 vs 含外部 FFI 发射对照（真实 `gen1-worker` 密封执行）

| 测量臂 | 模式 | 样本 / 重复 | P50 (ms) | P90 (ms) | Max (ms) | 吞吐 (ops/s) | 峰值 RSS (MB) | 外部相对同步增幅 |
|---|---|---|---:|---:|---:|---:|---:|---:|
| `gen1-worker` 纯同步（`14/257/43/17`） | `debug` | n=10 | `2,658.7` | `2,716.5` | `2,717.5` | `0.375` | `116.8` | 基线 |
| `gen1-worker` 1093 外部（汇总：`9/0/5`） | `debug` | n=9（各 3 轮） | `5,489.8` | `5,573.5` | `5,573.5` | `0.212` | `117.7` | **`+106.49%`** |
| ├ `f0_text` Rust UTF-8+NUL (`9`) / 空串 (`0`) | `debug` | 各 n=3 | `5,499.2` / `5,506.8` | `5,514.0` / `5,573.5` | `5,573.5` | `0.182` | `117.7` | `+107%`（Rust staticlib 含 `std` 归档） |
| └ `parity1093_c` C `c_strlen` (`5`) | `debug` | n=3 | `3,129.7` | `3,158.5` | `3,158.5` | `0.320` | `117.6` | `+17.7%`（轻量 C 归档） |
| `gen1-worker` 纯同步（`14/257/43/17`） | `release` | n=10 | `1,863.1` | `1,868.0` | `1,869.5` | `0.538` | `110.4` | 基线 |
| `gen1-worker` 1093 外部（汇总：`9/0/5`） | `release` | n=9（各 3 轮） | `3,859.6` | `4,046.9` | `4,046.9` | `0.299` | `111.3` | **`+107.16%`** |
| ├ `f0_text` Rust UTF-8+NUL (`9`) / 空串 (`0`) | `release` | 各 n=3 | `3,873.9` / `4,025.5` | `3,925.6` / `4,046.9` | `4,046.9` | `0.255` | `111.3` | `+108%`～`+116%` |
| └ `parity1093_c` C `c_strlen` (`5`) | `release` | n=3 | `2,116.4` | `2,312.5` | `2,312.5` | `0.459` | `110.9` | `+13.6%`（C 归档在 15% 内） |

> **W1 观察**：纯同步 Gen1 制备较 1449 基线零回归（`debug -3.64%`、`release +0.75%`），无变暖重开 `193–211 ms` 稳健满足 `<= 1s`；`debug` 冷建中位 `21.24s` 仍略超 1449 的 `20s` 目标（主因 `units_admit` 占 `11.27s`）。含外部 FFI 的 1093 发射在 C 归档上仅增 `13.6%–17.7%`，但在带 Rust `std` 的 `libf0_text_provider.a` 上因每请求重复全成员 ELF/BLAKE3 校验与 LLD `--allow-multiple-definition` 链接而增约 `+107%`，已如实标为 `OVER_BUDGET` 交 AAC 后续做归档校验缓存与按需成员裁剪。

---

## 3. `W2-COMPILE-CACHE`（工程冷暖编译与缓存）实测对照

| 测量臂 | 配置 / 档位 | 冷/暖 & 重复 | P50 (ms) | P90 (ms) | Max (ms) | 吞吐 (ops/s) | 序列化复制字节 | 峰值 RSS (MB) | 冷暖加速比 / 命中率 |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| `m5-frontend-cache` 冷建 | `auto`（release） | 冷 · n=1 | `778.9` | `778.9` | `778.9` | `1.284` | `564 B`（27 节点） | `23.9` | `producer_calls=1` |
| `m5-frontend-cache` 独立进程暖命中 | `auto`（release） | 暖 · n=10 | `587.3` | `593.9` | `594.9` | `1.704` | `564 B` | `24.5` | **`1.33×`** · 命中率 `100%` |
| `m5-frontend-cache` 单文件编辑失效检测 | `auto`（release） | 失效 · n=5 | `6.2` | `6.9` | `6.9` | `173.10` | `0 B`（快速 `miss`） | `23.8` | 5/5 `hit=false` |
| `m5-frontend-cache` 单文件失效重冷建 | `auto`（release） | 重建 · n=5 | `825.3` | `830.8` | `830.8` | `1.210` | `564 B` | `23.8` | 5/5 新载荷哈希 |
| `m5-frontend-cache` 冷建 | `auto-plain`（release） | 冷 · n=1 | `755.3` | `755.3` | `755.3` | `1.324` | `564 B`（27 节点） | `23.7` | `producer_calls=1` |
| `m5-frontend-cache` 独立进程暖命中 | `auto-plain`（release） | 暖 · n=10 | `578.9` | `586.8` | `588.6` | `1.719` | `564 B` | `24.2` | **`1.30×`** · 命中率 `100%` |
| `m5-frontend-cache` 单文件编辑失效检测 | `auto-plain`（release） | 失效 · n=5 | `6.0` | `7.0` | `7.0` | `165.79` | `0 B`（快速 `miss`） | `23.8` | 5/5 `hit=false` |
| `m5-frontend-cache` 单文件失效重冷建 | `auto-plain`（release） | 重建 · n=5 | `819.9` | `828.8` | `828.8` | `1.219` | `564 B` | `23.8` | 5/5 新载荷哈希 |
| 直接 Rust `ace-source-query` 全链 CLI | `m6-query-services`（release） | 全链 · n=3 | `13,365.7` | `13,577.2` | `13,577.2` | `0.075` | 进程内直读 | `1,089.9` | F/T 双档 + 体/签/负读全通过 |
| 直接 Rust `ace-source-query` 局部体编辑 | `v02_body_edit_and_av_auto_plain`（dev） | 单元 · n=1 | `4,712.7` | `4,712.7` | `4,712.7` | — | 进程内直读 | `392.8` | 签名依赖命中 + AV `3→4` 一致 |

> **W2 观察**：`auto` 与 `auto-plain` 独立进程暖命中 P90 为 `586.8–593.9 ms`，远低于既有 `turnaround.rs` 的 `2,000 ms` 参考预算（`MET`），且失效预检测仅 `6.0–6.2 ms`、存活页严格归 `0`；但两档均**未达到**建议上界 `暖命中 P90 <= 250 ms` 与 `冷暖加速比 >= 5.0×`（`OVER_BUDGET`）。根因透明：每个独立 OS 进程在进入 Auto 准入前均需反序列化并重验约 `3.3 MiB` 的预制 AV 字节码闭包（占约 `570 ms` 固定启动地板），而 27 节点小源码的实际解析仅 ~`190 ms`，故单次独立进程加速比受固定闭包装载地板压制在 `1.30×–1.33×`（后续由长驻/进程内前端服务或 M7 原生编译前端消除每进程装载地板）。

---

## 4. `W3-GRAPHICS-BATCH`（图形帧批量提交）实测对照

| 测量臂 | 后端 / 形态 | 调用数/批 & 批大小 | 重复 | P50 (ms) | P90 (ms) | Max (ms) | 吞吐 (批/s · 元素/s) | 复制字节 | 峰值 RSS (MB) | 存活漂移 / 释放余额 |
|---|---|---|---:|---:|---:|---:|---:|---|---:|---|
| Direct Rust 对照 | `direct_control`（原生优化） | `1` · 3 元素 | n=5 | `1.81` | `3.19` | `3.19` | `482.0` · `1,446.0` | `0 B`（进程内） | `1.64` | `0` / `0`（4/4/0） |
| AV AGE 多实例组件 | `plan981_age_package_av`（dev test） | 2 实例组件视图 | n=5 | `121.13` | `128.33` | `128.33` | `8.49` · `16.98` | 进程内 AV | `29.04` | `0` / `0` |
| AV 批量（V01 · 3 元素） | `av-worker` 冷进程（编译+执行） | `1` · 3 元素 | n=5 | `78.44` | `92.32` | `92.32` | `12.05` · `36.14` | `24 B`（结构体切片）+ `9 B`/`4 B` | `29.22` | `0` / `0`（V03 `6/6/0`） |
| AV 批量（V02 · 256 元素） | `av-worker` 冷进程（编译+执行） | `1` · 256 元素 | n=5 | `90.54` | `91.17` | `91.17` | `11.35` · `2,904.7` | `1,024 B`（256×`i32`）+ `12 B`（3×`i32`） | `29.22` | `0` / `0` |
| Direct AC 批量（V01 · 3 元素） | 静态 ELF64 AArch64 纯执行（冷编译 `1,557.9 ms`） | `1` · 3 元素 | n=5 | `1.29` | `1.66` | `1.66` | `775.6` · `2,326.9` | `24 B` + `9 B`/`4 B` | `0.19` | `0` / `0`（ELF `1.24 MB`） |
| Direct AC 批量（V02 · 256 元素） | 静态 ELF64 AArch64 纯执行（冷编译 `1,596.7 ms`） | `1` · 256 元素 | n=5 | `1.63` | `2.31` | `2.31` | `611.0` · `156,419.9` | `1,024 B` + `12 B` | `0.19` | `0` / `0`（ELF `1.25 MB`） |
| A2R 批量（V01 · 3 元素） | ELF64 AArch64 纯执行（冷发射+rustc `1,250.7 ms`） | `1` · 3 元素 | n=5 | `1.34` | `1.93` | `1.93` | `661.1` · `1,983.4` | `24 B` + `9 B`/`4 B` | `1.65` | `0` / `0`（ELF `4.75 MB`，V03 `6/6/0`） |
| A2R 批量（V02 · 256 元素） | ELF64 AArch64 纯执行（冷发射+rustc `1,261.0 ms`） | `1` · 256 元素 | n=5 | `1.63` | `2.07` | `2.07` | `602.7` · `154,281.3` | `1,024 B` + `12 B` | `1.65` | `0` / `0`（ELF `4.72 MB`） |

> **W3 观察与平台边界说明**：
> - `crates/av/tests/cases/ffi_frame_1219.rs` 目标为 Windows PE（`Win32PlatformIo` + `audit_ordinary_pe_imports`），Spark Linux ARM64 批量边界与可写回滚由 PLAN-1474 `m6_bulk_bindings` 在 AV / Direct AC / A2R 三端同源实跑覆盖。
> - Direct AC 与 A2R 在 256 元素批量提交下纯执行 P90 分别为 **`2.31 ms`** 与 **`2.07 ms`**（吞吐超 **15 万元素/s**，Direct AC 零 CRT 峰值 RSS 仅 **`0.19 MB`**），单批业务调用严格为 `1`（满足 `<= 4` 次/帧、`<= 4 ms` 建议上界及 `8 ms` VM / `16 ms` 帧预算）。
> - 冷起子进程 `av-worker` P90 `91.17 ms` 超过 `8 ms` VM 预算（`OVER_BUDGET`），因为每轮含完整前端解析、MIR 降级与进程启动；生产 UI/AGE 须使用长驻或进程内派发（见下方 W4 `InProcessServiceHost` `1.15 ms/次派发`）。

---

## 5. `W4-LONG-HOST`（长期宿主会话 · 30 轮连续编辑）实测对照

同源 `good → bad → repaired` 连续编辑（穿插 `hold`/`read_hold`/`release`、取消 `rc=5` 与迟到 `rc=13`）：

| 测量臂 | 传输 / 形态 | 轮数 & 进程启动数 | 每轮 P50 (ms) | 每轮 P90 (ms) | 每轮 Max (ms) | 吞吐 (轮/s) | 线协议复制字节（发 / 收） | 峰值 RSS (MB) & 30 轮增长 | 终态存活计数 |
|---|---|---|---:|---:|---:|---:|---|---:|---|
| 单次 `M4PC/1` 对照 | `m4-project-check`（release） | 6 轮 · **6 进程** | `1,091.1` | `1,114.2` | `1,114.2` | `0.917` | `1,750 B` / `4,326 B`（6 轮） | `46.2`（单次退出） | 进程退出归零 |
| 长驻 `M5PS/1` 会话 | `m5-project-session`（release，1 长驻进程，97 ops） | 30 轮 · **1 进程** | `112.8` | `167.2` | `255.1` | `10.113` | `24,741 B` / `76,792 B`（30 轮） | `14.7`（`8,516 → 8,516 KiB`，**`+0.00%`**） | `sessions/results/holds/refs/rows/bytes` 全 **`0`** |
| ├ Rust `p1475_v04` 交叉实证 | `m5-host-session`（`ServiceSessionClient`） | 30 轮 · 1 进程 | 总墙钟 `3,067.1 ms` | — | — | `9.78` | 同源协议 | — | 全 `0` + 进程组回收 |
| └ Rust 独立消费方交叉实证 | `m6_session_consumer`（release） | 单次+长驻对拍 | 总墙钟 `1,220.1 ms` | — | — | — | 同源协议 | — | 全 `0` |
| 进程内 `InProcessServiceHost` | `m6_inprocess_service` `p1476_v04`（n=5 组 × 30 轮 / 60 派发） | 30 轮 · **0 外部进程** | **`2.48`**（30 轮总 `74.4 ms`） | **`2.50`**（30 轮总 `75.0 ms`） | `2.50`（均 `1.15 ms/派发`） | **`435.02`** | 进程内零拷贝/转移（10 转移 + 10 副本 + 20 析构） | `21.7`（整测进程峰值） | `live_instances/leases/views/owned_bytes/arena` 全 **`0`**，`allocs==frees` |

> **W4 观察**：
> - 从单次 `M4PC/1`（`1,091.1 ms/轮`，6 进程）迁移到长驻 `M5PS/1`（`112.8 ms/轮 P50`，1 进程），单轮延迟下降 **9.7×**，30 轮总计仅 `2.97 s` 且 30 轮 RSS 增长严格 **`0.00%`**、终态资源全 `0`；但因每第 5 轮含 `submit+cancel+complete`、每第 6 轮含 `stale+fresh` 组合操作，长驻 `M5PS/1` 的 P90 为 `167.2 ms/轮`，略超 `<= 150 ms/轮` 建议上界 `17.2 ms`（已如实标 `OVER_BUDGET`）。
> - 进程内 `InProcessServiceHost` 实现 **0 外部进程启动**，30 轮 / 60 次派发（含 5 次撤权回滚与 2 次换代替换）P90 仅 **`2.50 ms/轮`**（`1.15 ms/派发`），较长驻 `M5PS/1` 再提速 **45×**，较单次 `M4PC/1` 提速 **440×**，远优于 `<= 30 ms/轮` 建议目标，全部计数严格归 `0`。

---

## 6. 诚实预算判定汇总表

> **状态语义**：
> - `MET`：既有冻结预算/基线达标。
> - `SUGGESTED_PENDING_CONFIRMATION`：满足 [服务清单 §5.2](m6-service-inventory.md) 建议 C1 上界，**待性能/UI 负责人正式确认门槛**。
> - `OVER_BUDGET`：未达既有预算或建议上界，如实记录差额、根因与后续优化归属（绝不事后放宽门槛）。

| 样本键 | 预算项 | 实测值 | 门槛 | 门槛类型 | 诚实判定 | 根因与后续优化归属 |
|---|---|---:|---:|---|---|---|
| `W1-LARGE-EMIT` | `debug` 无变暖重开 P90 | `211.0 ms` | `<= 1,000 ms` | 既有基线（1447/1449） | **`MET`** | 5/5 命中缓存，跳过全部生成阶段 |
| `W1-LARGE-EMIT` | `release` 无变暖重开 P90 | `192.7 ms` | `<= 1,000 ms` | 既有基线（1447/1449） | **`MET`** | 5/5 命中缓存 |
| `W1-LARGE-EMIT` | `debug` 冷建 P50 | `21,237.6 ms` | `<= 20,000 ms` | 既有目标（1449 §6.5） | **`OVER_BUDGET`** | 超 `1.24 s`（与 1449 `17.9–22.1 s` 一致）；瓶颈在 `direct-ac-units_admit`（`11.27 s`/2,373 单元）；归 **AAC / Direct-AC** 后续并行/增量准入优化 |
| `W1-LARGE-EMIT` | `debug` 冷建较 1449 基线回归 | `-3.64%` | `<= +15.0%` | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | 较 1449 中位 `22.04 s` 零回归，待性能负责人确认 |
| `W1-LARGE-EMIT` | `release` 冷建较 1449 基线回归 | `+0.75%` | `<= +15.0%` | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | 较 1449 中位 `68.85 s` 基本持平，待性能负责人确认 |
| `W1-LARGE-EMIT` | `debug` 1093 外部发射相对同步增幅 | `+106.49%` | `<= +15.0%` | 建议 C1 上界 | **`OVER_BUDGET`** | C 归档仅 `+17.7%`，但含 Rust `std` 的 `f0_text` `.a` 每次重验全部归档成员并 `--allow-multiple-definition` 链接；归 **AAC / Bridge** 后续按哈希缓存已验归档并裁剪链接输入 |
| `W1-LARGE-EMIT` | `release` 1093 外部发射相对同步增幅 | `+107.16%` | `<= +15.0%` | 建议 C1 上界 | **`OVER_BUDGET`** | C 归档 `+13.6%`（达标），Rust `f0_text` 归档 `+108%`～`+116%`，同上归 **AAC / Bridge** |
| `W2-COMPILE-CACHE` | `auto` / `auto-plain` 暖命中 P90（参考） | `593.9` / `586.8 ms` | `<= 2,000 ms` | 既有预算（`turnaround.rs`） | **`MET`** | 远低于 2s 编辑会话参考上界 |
| `W2-COMPILE-CACHE` | `auto` / `auto-plain` 独立进程暖命中 P90 | `593.9` / `586.8 ms` | `<= 250 ms` | 建议 C1 上界 | **`OVER_BUDGET`** | 独立 OS 进程每轮须反序列化并验 `3.3 MiB` AV 字节码闭包（~`570 ms` 地板）；归 **Frontend / M7 AAV·AAC** 常驻/原生化消除每进程装载开销 |
| `W2-COMPILE-CACHE` | `auto` / `auto-plain` 冷暖 P50 加速比 | `1.33×` / `1.30×` | `>= 5.0×` | 建议 C1 上界 | **`OVER_BUDGET`** | 受同上 `570 ms` 进程装载地板压制，27 节点小源码上无法拉出 `5×`；大工程或长驻进程下收益才充分显现，归 **Frontend / Perf Lead** 评估门槛或迁移长驻服务 |
| `W3-GRAPHICS-BATCH` | 单批跨界业务调用数（全后端） | `1` 次 | `<= 4` 次 | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | 3 元素与 256 元素均严格单次调用，待性能/UI 负责人确认 |
| `W3-GRAPHICS-BATCH` | Direct AC 256 元素批量纯执行 P90 | `2.31 ms` | `<= 4.0 ms`（`8 ms` VM / `16 ms` 帧） | 建议 C1 上界 / 既有帧预算 | **`SUGGESTED_PENDING_CONFIRMATION`** | 远低于 4ms/8ms/16ms，零 CRT 峰值 RSS `0.19 MB` |
| `W3-GRAPHICS-BATCH` | A2R 256 元素批量纯执行 P90 | `2.07 ms` | `<= 4.0 ms`（`8 ms` VM / `16 ms` 帧） | 建议 C1 上界 / 既有帧预算 | **`SUGGESTED_PENDING_CONFIRMATION`** | 远低于 4ms/8ms/16ms，RAII 句柄 `6/6/0` |
| `W3-GRAPHICS-BATCH` | AV 冷进程 256 元素批量 P90 | `91.17 ms` | `<= 8.0 ms`（VM 预算） | 既有预算（`viewport-spec-delta.md`） | **`OVER_BUDGET`** | 冷起 `av-worker` 含编译+AV 启动；生产 UI 须走进程内/长驻路径（W4 `InProcessServiceHost` `1.15 ms/派发`），归 **AAV / UI（B6）** |
| `W3-GRAPHICS-BATCH` | 帧间存活对象漂移（全后端） | `0` | `== 0` | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | 全部后端漂移为 `0` 且释放余额为 `0` |
| `W4-LONG-HOST` | `M5PS/1` 长驻 30 轮每轮 P90 | `167.2 ms/轮` | `<= 150 ms/轮` | 建议 C1 上界 | **`OVER_BUDGET`** | P50=`112.8 ms`、均值=`98.9 ms` 均低于 150ms，但含取消/迟到复合轮次把 P90 推高 `17.2 ms`；归 **Host / Perf Lead** 优化单轮多帧往返与并发负载空载复测 |
| `W4-LONG-HOST` | `InProcessServiceHost` 30 轮每轮 P90 | `2.50 ms/轮` | `<= 30 ms/轮` | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | 60 次派发 + 5 回滚 + 2 换代仅 `75.0 ms` 总墙钟、0 外部子进程，待性能负责人确认 |
| `W4-LONG-HOST` | `M5PS/1` 30 轮 RSS 增长 | `0.00%` | `<= 5.0%` | 建议 C1 上界 | **`SUGGESTED_PENDING_CONFIRMATION`** | `8,516 → 8,516 KiB` 零漂移，待性能负责人确认 |
| `W4-LONG-HOST` | `M5PS/1` 与 `InProcess` 终态存活资源 | `0` | `== 0` | 既有契约（1475/1476） | **`MET`** | 会话、结果、持有、引用、行、字节、实例、租约、视图、AV 缓冲全部严格归 `0` |

---

## 7. 负控自测与回归检查

- `python3 -B scripts/test_m6_c1_workload_cost.py`：验证统计计算（P50 / 最近秩 P90 / Max / 吞吐）、诚实预算分类、UTF-16 含代理对坐标换算、W1～W4 任一单值/单坐标/单泄漏篡改均阻断报告，以及 Schema 校验（10/10 PASS，`<= 10.000s`）。
- `python3 -B scripts/aace-module-dependencies.py --check`：验证本案未触碰任何 Rust crate 或 Auto 模块依赖图（L01–L04 零违例）。
