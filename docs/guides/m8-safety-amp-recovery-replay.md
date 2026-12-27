# M8 B4 · 脱 RACE 净仓下 1338 内存安全、AMP 持久化/故障恢复与 ROS2 `ForeignView` 重放指南

[PLAN-1514](../plans/1514-m8-b4-clean-aace-1338-amp-persistence-and-ros2-replay.md) · [M8 基线与隔离台账](m8-candidate-inventory.md) · [M8 净仓 CLI 与离线 SDK 指南](m8-aace-cli-and-sdk.md) · [Design 78 §6](../design/78-v06-aace-and-product-architecture.md#safety-amp) · [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2)

> **定位与红线声明**：本文冻结并记录 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上脱 RACE 净仓 AACE 候选（`PLAN-1508` 生成式前端 + `PLAN-1509` 静态清债 + `PLAN-1510` 离线 SDK）的三阶段可靠性与互操作重放合同，并向 Batch 3 **`M8-C1`** 三路独立恢复提供统一可复用样本集与 CLI 入口。M8 全期保持产品默认 **`RACE`**、AACE 显式启用（`--ace-impl=auto`），盘上手写语法机源码零删改保留至 M8.5-E。

---

## 1. 统一样本集与 `m8.b4-safety-amp/1` 冻结合同

`scripts/m8_b4_safety_amp_verify.py` 冻结了 6 个稳定样本 ID，均在仓外隔离目录中仅通过 M8 净仓离线 SDK（`m8.aace-sdk/1`）与显式 `m8-aace-cli --ace-impl=auto` 执行，全程强制验证 **`race_invocations = 0`**、**`project_rs_invocations = 0`**、**`handwritten_syntax_files = 0`**、**`race_crates_count = 0`**：

| 样本 ID | 归属阶段 | 覆盖承诺 | 期望判定与核心不变量 |
|---|---|---|---|
| `s1338_move_reinit` | 阶段 1 · 1338 P0 | 所有权显式 `.move`、重初始化与消费 `Str` | 三端（`aac` 静态 ELF64 / `aav` / `aa2r` 离线 Rust）均得值 `12`，`live_allocs = 0`，`race_invocations = 0` |
| `s1338_try_finally_cleanup` | 阶段 1 · 1338 P1 | `try/catch/finally` 异常展开与恰好一次清理 | 三端均得值 `20`（`10 + len("handled") + len("fin")`），`aac` 实测 `MN-COLL allocs=6/frees=6/live=0`，`aav_live_allocs = 0` |
| `s1338_neg_use_after_move` | 阶段 1 · 1338 P0 负控 | 移动后继续读取（`use-after-move`） | 编译期 MIR 阶段拒控 `mir.use-after-move`（`false_accepts = 0`、`aav`/`bridge` 零启动、零 ELF 产物） |
| `s1338_neg_immutable_write` | 阶段 1 · 1338 P0 负控 | 对不可变 `let` 绑定赋值 | 编译期 `check` 拒控 `verify.immutable-write`（`false_accepts = 0`） |
| `samp_cte_foreign_forbidden` | 阶段 2 · AMP CTE 隔离 | 静态展开 vs 真 `aav` CTE vs 缓存命中三路径区分 + 禁外部调用与步数上限 | 静态展开 `aav_cte_invocations=0`；真 `aav` CTE `AR01/OK/i32:42`（`STEPS=4`、`EXTERNAL_CALLS=0`、`LIVE_ALLOCS=0`）；跨进程缓存命中 `aav_cte_invocations=0`；`print("forbidden")` 拒控 `cte.foreign-forbidden`（`rc=3`、`EXTERNAL_CALLS=0`、`LIVE_ALLOCS=0`）；死循环限步 `av.resource.instr-steps`（`rc=2`、`EXTERNAL_CALLS=0`） |
| `samp_cache_persist_and_tamper_recover` | 阶段 2 · AMP 持久化与故障恢复 | RACE 隔离缓存冷建持久化 → 新进程暖命中 → 源码变更失效重算 → 盘上 1B 篡改 fail-closed 拒绝与原 SHA-256 恢复重算 | 冷建得 `i32:42`；新进程零重算命中（`recomputed=false`、`aace_invocations=0`）；改源失效重算得 `i32:49` 与新摘要；翻转盘上缓存 `s.abc` 1 字节被新进程以 `aace.cache/corrupt-artifact` 拒控（零执行坏字节）；清缓存重算后 `hir_sha256` 与 `abc_sha256` 逐字节恢复原始 SHA-256（`live_allocs = 0`） |

---

## 2. Spark Linux ARM64 三阶段实测矩阵（`m8.b4-safety-amp/1`）

基线 SDK：`sdk-v1`（`0.6.0-m8.1`，`sdk_digest = 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`），全量收据落盘 `$HOME/autostack/plan-artifacts/plan-1514/m8-b4/b4-safety-amp-report.json`，重放摘要 `replay_receipt_sha256 = 48461a5dd6f2679a1181b029ac37f649a6a4a7ee7ce874768b2f155e3064499d`。

### 2.1 阶段 1 · 脱 RACE 净仓三端 1338 内存安全重放 + 既有 21/21 对照

| 项 | `aac`（静态 ARM64 ELF64） | `aav`（纯 Auto 字节码） | `aa2r`（纯 Auto 离线 Rust） | 隔离与结论 |
|---|---|---|---|---|
| `s1338_move_reinit` | `exit=12`, `806,088 B`, `EM_AARCH64` 静态 (`runtime=text`, `live=0`) | `OK`, `i32:12`, `steps=22`, `live_allocs=0` | `cargo build --offline` + `value:12` (`exit=0`) | 三端一致 `12` · `race_invocations=0` · `project_rs_invocations=0` |
| `s1338_try_finally_cleanup` | `exit=20`, `1,238,944 B`, `EM_AARCH64` 静态 (`runtime=collections`, `allocs=6/frees=6/live=0`) | `OK`, `i32:20`, `steps=28`, `live_allocs=0` | `cargo build --offline` + `value:20` (`exit=0`) | 三端一致 `20` · `race_invocations=0` · `project_rs_invocations=0` |
| `s1338_neg_use_after_move` | `build` 阶段编译期拒控 `mir.use-after-move`（0 ELF 产出） | `run` 阶段编译期拒控 `mir.use-after-move`（未启动 `aav`） | — | `false_accepts = 0` · `race_invocations=0` |
| `s1338_neg_immutable_write` | `check` 编译期拒控 `verify.immutable-write` | — | — | `false_accepts = 0` · `race_invocations=0` |
| `cli_four_command_parity` | `m8-aace-cli build --verify-run` → `exit=42` | `m8-aace-cli run` → `i32:42`, `live=0` | `m8-aace-cli emit-rust --cargo-build-and-run` → `value:42` | 四命令全通 · `race_invocations=0` · `project_rs_invocations=0` |
| 既有 1338 宿主与执行层参照 | `ace-native --test conformance plan1338_memory_safety` **7/7 PASS** | `ace-av --test conformance plan1338_memory_safety` **8/8 PASS** | `auto-lang-ace-host --test m6_inprocess_service` **6/6 PASS** | **21/21 PASS**（0 失败） |

### 2.2 阶段 2 · 脱 RACE 净仓 AMP 持久化、故障恢复与真 `aav` CTE 隔离

| 验证项 | 实测结果 | 关键收据与不变量 |
|---|---|---|
| `samp_cte_foreign_forbidden` · 静态展开 | **PASS** | `hir_sha256 = eca321bf07cffa73...`, `aav_cte_invocations = 0`, `race_invocations = 0` |
| `samp_cte_foreign_forbidden` · 真 `aav` CTE 执行 | **PASS** | `FORMAT=AR01`, `STATUS=OK`, `RESULT=i32:42`, `STEPS=4`, `EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0` |
| `samp_cte_foreign_forbidden` · 跨进程缓存命中 | **PASS** | `cache_hit = true`, `aav_cte_invocations = 0`, `RESULT=i32:42`, `LIVE_ALLOCS=0` |
| `samp_cte_foreign_forbidden` · 外部调用拒控 | **PASS** | `print("forbidden")` → `rc=3`, `FORMAT=AR01`, `STATUS=REJECT`, `CODE=cte.foreign-forbidden`, **`EXTERNAL_CALLS=0`**, `LIVE_ALLOCS=0` |
| `samp_cte_foreign_forbidden` · CT 步数上限 | **PASS** | 无限循环 `fuel=2000` → `rc=2`, `STATUS=TRAP`, `CODE=av.resource.instr-steps`, `EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0` |
| `samp_cache_persist_and_tamper_recover` · 冷建持久化 | **PASS** | RACE 隔离命名空间 `cache_key=27182d99abd16798...`（`race-cache` 零写入），`hir_sha256=b1bf0b03...`, `abc_sha256=960009a2...`, `i32:42`, `live_allocs=0` |
| `samp_cache_persist_and_tamper_recover` · 新进程暖命中 | **PASS** | 独立 Python 子进程重开校验命中，`recomputed=false`, `aace_invocations=0`, `race_invocations=0` |
| `samp_cache_persist_and_tamper_recover` · 改源失效重算 | **PASS** | `MISS_SOURCE_CHANGED` 触发重算，产出新 `hir_sha256=61f352ec...` / `abc_sha256=4f8262da...` 与 `i32:49`（`live_allocs=0`） |
| `samp_cache_persist_and_tamper_recover` · 1B 篡改拒控与恢复 | **PASS** | 翻转盘上 `s.abc` 1B → 新进程 fail-closed 拒控 `aace.cache/corrupt-artifact`（`executed_corrupt_bytes=false`）；净仓重算后 `hir_sha256` 与 `abc_sha256` **100% 恢复原 SHA-256**（`live_allocs=0`） |
| 既有 AMP 套件参照 | **PASS** | `ace-source-cte --lib --tests` **57/57 PASS** + `ace-av --test m7_aav_full_diff` **9/9 PASS**（含 `M7_AAV_BIN=<sdk>/bin/aav`）；结合 `PLAN-1509` CL `evaluation-macros` **26/26 PASS** |

### 2.3 阶段 3 · ROS2 `ForeignView` 与 M6 FFI RAII 兼容性复核（含诚实边界）

| 套件 | 实测结果 | 覆盖要点 |
|---|---|---|
| `ace-av --test p1007_foreign_views` | **7/7 PASS** | 4 MiB 零拷贝跨 `.wait` 视图、`view_slice`/`view_share` 跨任务引用计数、显式物化、取消/迟到/会话拆毁恰好一次释放、驻留预算与只读/过期代负控 |
| `ace-a2x-rust --test m7_aa2r_full_diff` | **10/10 PASS** | 含 `m7_aa2r_full_m6_ffi_static_lib_and_raii_drop`：真实静态归档链接、名义非 `Clone`/`Copy` `A2xHandle_Session` RAII（`created=6 / drops=6 / live=0`，输出 `value:6147`） |

> **诚实边界声明（严禁跨边界宣称）**：
> - **ROS2 实板执行**：本案在 Spark Linux ARM64 复核了既有的 `ForeignView` 宿主契约（`p1007_foreign_views` 7/7）与 M6 FFI RAII（`created=6/drops=6/live=0`），**未执行 ROS2 物理硬件实板测试**（`physical_board_tested = false`）；ROS2 实板与 `R06-01..12` 义务仍归 **ROS2 专项**。
> - **M13 类型化跨进程 IPC**：新的类型化跨进程共享与失联恢复仍严格归属 **M13**，不纳入 M8 退出门槛。

---

## 3. 复验命令与 `M8-C1` 三路恢复复用接口

### 3.1 全量复验命令（PLAN-1514）

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1514"
mkdir -p "$P/tmp" "$P/m8-b4"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 显式构建 CLI（脚本严禁隐式 cargo build）
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli

# 1. 全量三阶段实跑并产出 m8.b4-safety-amp/1 结构化收据
python3 -B scripts/m8_b4_safety_amp_verify.py --run --out "$P/m8-b4"
python3 -B scripts/m8_b4_safety_amp_verify.py --validate-report "$P/m8-b4/b4-safety-amp-report.json"

# 2. 快速单元测试与全部负控（<= 10.000s，零隐式构建）
python3 -B scripts/test_m8_b4_safety_amp_verify.py

# 3. M8 依赖与隔离门禁
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

### 3.2 `M8-C1` 三路恢复统一重放调用契约

Batch 3 `M8-C1` 在三条恢复路径（`previous_ace`、`aa2r_zero_seed_rust_snapshot`、`frozen_compatible_race`）各自装配出目标 `m8.aace-sdk/1` 后，直接调用同一冻结样本集重放器即可产出绑定该路径 SDK 摘要的 `m8.b4-safety-amp/1` 收据与 `replay_receipt_sha256`（可直接回填至 `m8.three-path-recovery/1` 的 `replay_receipts.memory_safety_1338` 与 `replay_receipts.amp_persistence`）：

```bash
python3 -B scripts/m8_b4_safety_amp_verify.py \
  --run --replay-only \
  --sdk "<recovered-path-sdk-dir>" \
  --cli "<path-to-m8-aace-cli>" \
  --out "<recovery-path-out-dir>"
```

- `--replay-only` 仅执行仓外隔离目录内的 6 个冻结样本（`s1338_move_reinit`、`s1338_try_finally_cleanup`、`s1338_neg_use_after_move`、`s1338_neg_immutable_write`、`samp_cte_foreign_forbidden`、`samp_cache_persist_and_tamper_recover`）及 CLI 四命令对照，跳过 Rust 参照单测，保证三路均在零 RACE 依赖、零缓存串扰的前提下核对同一组语义与 `replay_receipt_sha256`。
