# M8.5 Station A · Spark ARM64 同源同预算三后端双轨矩阵实测与差异台账（`SD-1518-01`）

[PLAN-1518](../plans/1518-m85-a2-dual-track-same-source-matrix-replay.md) · [PLAN-1517 双轨隔离合同 (`SD-1517-01`)](m85-dual-track-contract.md) · [M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8 联合签收清单 (`v0.6-M8`)](m8-candidate-signoff-checklist.md)

> **红线声明**：产品默认实现严格保持 **RACE**（`default_product_impl = "RACE"` / `AceImplChoice::Rust`），盘上 5 份手写语法源码零改动，零符号链接。所有实测均在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上以**完全相同的 Auto 源码**（逐例核对 `same_source_sha256`）与**相同预算配置**（`m85-a2-spark-arm64-fuel-1000000-mem-64mib`）真实双轨执行，严禁静默回落与隐藏差异。

---

## 1. 冻结基线与收据摘要

| 项目 | 值 |
|---|---|
| 计划 / 规范增量 | `PLAN-1518` / `SD-1518-01`（M8.5 Station A） |
| 目标平台与 ABI | `aarch64-unknown-linux-gnu`（Spark Linux ARM64，AAPCS64 / `EM_AARCH64`） |
| 报告 Schema | `m85.dual-track-parity/1`（通过 `m85_dual_track_gate.py --validate-parity` **0 违例**） |
| 实测收据路径 | `$HOME/autostack/plan-artifacts/plan-1518/m85-a2/a2-matrix-parity.json` |
| 实测收据 SHA-256 | `eba4def5e26c719fa3a4e35f44728a22a8616b18e85c217c88b973a3e1a48bb3` |
| 冻结基线（`PLAN-1516`） | `m8.m85-migration-freeze/1` · SHA-256 `0c1c804ba9e512e13297c85e2b3fd9e3b9badec5ffb5fcbb18cebe2f1cd412ce` |
| 离线 SDK（`PLAN-1510`） | `m8.aace-sdk/1`（`0.6.0-m8.1`）· `sdk_digest` `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7` |
| 双轨总判决 | `passed = true` · 总耗时 `166.479s` · `symlinks_found = 0` · `cases_dropped = 0` · `false_accepts = 0` |
| 跨轨隔离守恒 | `total_race_invocations_on_aace = 0` · `total_project_rs_invocations_on_aace = 0` · `total_aace_invocations_on_race = 0` · `max_aav_live_allocs = 0` |
| 跨轨缓存隔离 | `shared_with_race = false`；RACE 缓存毒化哨兵 `a2-poison-sentinel.bin` 前后 SHA-256 均为 `74299aff6013372da808ec79d13bbf20253dacbf79ddf3ca1fe9442a2aeb5afa`（零触碰） |

### 双轨真实执行入口对照

| 后端对 | Track 1 · RACE（`--ace-impl=rust`，`sdk_probed=false`） | Track 2 · AACE（`--ace-impl=auto`，`race_invocations=0`，`project_rs_invocations=0`） |
|---|---|---|
| **AV vs AAV** | `av-worker case-serve`（`ac-av/language-source-run-v1`）+ `m8-aace-cli --ace-impl=rust check` | `m8-aace-cli --ace-impl=auto run`（纯 Auto `aac` + `aav`，`aav_live_allocs=0`）及 AMP 严格 `aav cte-eval` |
| **Direct AC vs AAC** | `ace-linux-ac-lang --aarch64`（`ac/mir-native-language-v1` 静态 AArch64 ELF64 实跑） | `m8-aace-cli --ace-impl=auto build --verify-run`（纯 Auto `aac` + `ace-aac-bridge` + `ld.lld` 静态 `EM_AARCH64` ELF64；1338 文本运行库经同 SDK `libac_text_runtime.a`） |
| **A2R vs AA2R** | `a2x-worker`（`daily-emit`, `profile=language`）+ 离线 `rustc --edition 2021` 实跑 | `m8-aace-cli --ace-impl=auto emit-rust --cargo-build-and-run`（纯 Auto `aac` + `aa2r` + 离线 `cargo build` 实跑） |

---

## 2. 14 例同源同预算双轨矩阵实测明细

统计汇总：**14 例全部实跑** — `EXACT_MATCH = 9`、`APPROVED_BOUNDARY = 5`、`AACE_IMPROVEMENT = 0`、`UNRESOLVED_DIFF = 0`、`FAIL = 0`、`false_accepts = 0`、`cases_dropped = 0`。

| # | `case_id` | 领域 | 源码 SHA-256 | 独立预期 (`independent_expected`) | RACE (AV / Direct AC / A2R) | AACE (AAV / AAC / AA2R) | `parity_class` |
|---:|---|---|---|---|---|---|---|
| 1 | `arith_expr` | 算术与优先级 | `d4b8fe16a797` | `clean_and_value: 42` | AV `42` (48.3ms) · AC `42` (229.2ms / 2,856B) · A2R `42` (273.9ms / 4,664,152B) | AAV `42` (2124.4ms / 525B, live=0) · AAC `42` (2098.8ms / 4,600B) · AA2R `42` (3047.8ms / 4,614,688B) | `EXACT_MATCH` |
| 2 | `control_while_gcd` | 循环控制流 + GCD | `6e8c8987b08e` | `clean_and_value: 6` | AV `6` (64.3ms) · AC `6` (224.1ms / 2,800B) · A2R `6` (299.3ms / 4,665,256B) | AAV `6` (2119.8ms / 578B, live=0) · AAC `6` (2153.2ms / 4,496B) · AA2R `6` (3026.7ms / 4,613,464B) | `EXACT_MATCH` |
| 3 | `recursion_fib` | 递归 Fibonacci | `619ad63f263e` | `clean_and_value: 55` | AV `55` (66.3ms) · AC `55` (231.9ms / 3,032B) · A2R `55` (281.1ms / 4,664,064B) | AAV `55` (2186.8ms / 579B, live=0) · AAC `55` (2168.8ms / 4,752B) · AA2R `55` (3026.1ms / 4,611,504B) | `EXACT_MATCH` |
| 4 | `record_methods` | `type` 结构体与方法 | `5eea469c8ce4` | `clean_and_value: 29` | AV `29` (63.1ms) · AC `29` (229.7ms / 2,832B) · A2R `29` (265.8ms / 4,664,128B) | AAV `29` (2106.2ms / 571B, live=0) · AAC `29` (2137.1ms / 4,544B) · AA2R CLI 边界 `aace.hir/unsupported-type` (2081.7ms) | `APPROVED_BOUNDARY` |
| 5 | `enum_is_match` | `enum` + `is` 模式匹配 | `9fe9fa733eb7` | `clean_and_value: 107` | AV `107` (50.0ms) · AC `107` (283.8ms / 1,214,376B) · A2R `107` (279.0ms / 4,665,064B) | AAV `107` (2154.1ms / 889B, live=0) · AAC `107` (2170.7ms / 1,215,320B) · AA2R CLI 边界 `aace.hir/unsupported-type` (2071.8ms) | `APPROVED_BOUNDARY` |
| 6 | `array_slice_sum` | 数组索引循环求和 | `e24f8001fa65` | `clean_and_value: 150` | AV `150` (64.2ms) · AC `150` (271.5ms / 1,226,984B) · A2R `150` (317.6ms / 4,692,280B) | AAV `150` (2165.9ms / 866B, live=0) · AAC `150` (2213.0ms / 1,227,496B) · AA2R CLI 边界 `aace.hir/unsupported-type` (2098.4ms) | `APPROVED_BOUNDARY` |
| 7 | `multi_module_import` | 多模块 `app.math` 导入 | `cf00f197bf00` | `clean_and_value: 84` | AV `84` (129.1ms) · AC `84` (225.6ms / 2,808B) · A2R `84` (310.3ms / 4,664,008B) | AAV `84` (2101.9ms / 403B, live=0) · AAC `84` (2123.8ms / 4,496B) · AA2R `84` (3048.8ms / 4,612,888B) | `EXACT_MATCH` |
| 8 | `s1338_move_reinit` | 1338 P0 移动重初始化 | `0ce9c7b6fa84` | `clean_and_value: 12` (live=0) | AV `12` (63.7ms) · AC `12` (232.8ms / 804,752B) · A2R `12` (287.6ms / 4,672,128B) | AAV `12` (2168.3ms / 693B, live=0) · AAC `12` (105.9ms / 806,088B, live=0) · AA2R `12` (1025.0ms / 4,687,744B) | `EXACT_MATCH` |
| 9 | `s1338_try_finally_cleanup` | 1338 P1 `try`/`finally` 清理 | `0a90a1db96c5` | `clean_and_value: 20` (live=0) | AV `20` (51.7ms) · AC `20` (293.4ms / 1,248,208B) · A2R `20` (257.3ms / 4,678,192B) | AAV `20` (2143.9ms / 1,037B, live=0) · AAC `20` (130.0ms / 1,238,944B, live=0) · AA2R `20` (1052.6ms / 4,689,096B) | `EXACT_MATCH` |
| 10 | `neg_1338_use_after_move` | 1338 负控：移动后使用 | `54847665bcbd` | `diagnostics: mir.use-after-move` | AV REJECT `mir.use-after-move` · AC REJECT `mir.use-after-move` · A2R REJECT `lowering` | AAV REJECT `mir.use-after-move` · AAC REJECT `mir.use-after-move` (0 ELF) · AA2R REJECT `mir.use-after-move` | `EXACT_MATCH` |
| 11 | `neg_1338_immutable_write` | 1338 负控：不可变赋值 | `bbd330182277` | `diagnostics: verify.immutable-write` | AV REJECT `verify.immutable-write` · AC REJECT `verify.immutable-write` · A2R REJECT `frontend` | AAV REJECT `verify.immutable-write` · AAC REJECT `verify.immutable-write` (0 ELF) · AA2R REJECT `verify.immutable-write` | `EXACT_MATCH` |
| 12 | `neg_unresolved_symbol` | 多模块未定义符号负控 | `d2de0ae70835` | `diagnostics: unresolved_identifier` | AV REJECT `source.undefined` · AC REJECT `Bind/source.undefined` · A2R REJECT `frontend` | AAV REJECT `bind.unresolved` · AAC REJECT `bind.unresolved` (0 ELF) · AA2R REJECT `bind.unresolved` | `APPROVED_BOUNDARY` |
| 13 | `amp_cte_static_eval` | AMP 严格 CTE 静态求值 | `3e53ccc7883a` | `clean_and_value: 42` (`EXTERNAL_CALLS=0`) | AV `42` (61.0ms) · AC `42` (222.8ms / 2,616B) · A2R `42` (304.4ms / 4,663,616B) | AAV `42` + `aav cte-eval` `i32:42` (18.9ms, `EXT=0,live=0`) · AAC `42` (2095.3ms / 4,344B) · AA2R `42` (2947.9ms / 4,609,880B) | `EXACT_MATCH` |
| 14 | `neg_amp_cte_foreign_forbidden` | AMP CTE 外部调用负控 | `2d82c9135f36` | `reject: cte.foreign-forbidden` (`EXTERNAL_CALLS=0`) | AV REJECT `host.unauthorized` (`EXT=0`) · AC N/A (非 CTE 评估器) · A2R REJECT `host.unauthorized` | `aav cte-eval strict` REJECT `cte.foreign-forbidden` (30.2ms, `EXT=0,live=0`) | `APPROVED_BOUNDARY` |

### 5 项 `APPROVED_BOUNDARY` 诚实边界说明（零隐藏差异）

1. **`record_methods` / `enum_is_match` / `array_slice_sum`（3 例）**：`AV vs AAV`（`29/107/150`）与 `Direct AC vs AAC`（`29/107/150` 静态 ARM64 ELF64）均为 100% `EXACT_MATCH`；仅 `m8-aace-cli emit-rust` 外壳的内置 HIR 投影器在 M8 离线 SDK 中限标量/函数签名（返回具名 `aace.hir/unsupported-type`），而纯 Auto `aa2r` 本身对结构体/枚举/列表/闭包/FFI 的完整等价性已由下方 Stage 2 实跑 `m7_aa2r_full_diff` **10/10 PASS** 独立证明。
2. **`neg_unresolved_symbol`（1 例）**：双轨均在 bind/resolve 阶段以 0 误放行拒控未定义符号，仅诊断码前缀存在既定命名差异（RACE `source.undefined` vs AACE `bind.unresolved`），归类 `APPROVED_BOUNDARY`。
3. **`neg_amp_cte_foreign_forbidden`（1 例）**：双轨均在任何外部调用发生前拒控受限 `print`（`EXTERNAL_CALLS = 0`、`LIVE_ALLOCS = 0`、0 误放行），仅策略码命名不同（RACE `host.unauthorized` vs AACE `cte.foreign-forbidden`），归类 `APPROVED_BOUNDARY`；裸 Direct AC ELF 链接器为运行时构建面而非 CTE 评估器，故本例仅覆盖 `AV_vs_AAV` 与 `A2R_vs_AA2R`。

---

## 3. 三后端性能与产物大小实测对照

| 后端对 | 样本数 | RACE 中位耗时 | RACE 总耗时 | AACE 中位耗时 | AACE 总耗时 | RACE 中位产物大小 | AACE 中位产物大小 |
|---|---:|---:|---:|---:|---:|---:|---:|
| **AV vs AAV** | 14 | `63.71 ms` | `949.67 ms` | `2122.10 ms` | `29794.89 ms` | — (内存执行) | `579 B` (`.abc`) |
| **Direct AC vs AAC** | 13 | `229.25 ms` | `2657.62 ms` | `2116.62 ms` | `23688.78 ms` | `2,944 B` (静态 ARM64 ELF64) | `4,676 B` (静态 ARM64 ELF64) |
| **A2R vs AA2R** | 14 | `276.42 ms` | `3072.41 ms` | `2092.74 ms` | `29732.11 ms` | `4,664,608 B` (Rust ELF64) | `4,613,464 B` (Rust ELF64) |

> **性能差异客观归因**：`m8-aace-cli --ace-impl=auto` 每次冷启动均执行全量 73 文件离线 SDK 清单与工具二进制 SHA-256 完整性重验（单次 CLI 启动固定开销约 `~2.0 s`）；剥离 CLI 冷校验后，直接调用离线 SDK 工具的纯 Auto 执行延迟实测为：`aav cte-eval` **`18.9 ms` – `30.2 ms`**、1338 静态 ARM64 ELF64 编译+原生执行 **`105.9 ms` – `130.0 ms`**（反而快于 RACE Direct AC 同期 `232.8 ms` – `293.4 ms`！），静态 ELF64 产物大小在含 `libac_text_runtime.a` / `libace_collections_runtime.a` 时与 RACE 处于同一量级（例如 `s1338_try_finally_cleanup`：RACE `1,248,208 B` vs AACE `1,238,944 B`）。

---

## 4. Stage 2 · 全量核心回归套件与 752 行 CL 实盘对账

### 4.1 净仓 AACE B4 实盘重放与工作区核心套件实跑

| 套件 | 执行方式 | 通过 / 失败 | 耗时 | 关键守恒 |
|---|---|---:|---:|---|
| `m8_b4_safety_amp_verify.py --replay-only` | 实盘零 RACE 重放 | **6/6 冻结样本 PASS / 0 FAIL** | `41.837s` | 收据 SHA-256 `48461a5dd6f2679a1181b029ac37f649a6a4a7ee7ce874768b2f155e3064499d`（与 `PLAN-1514` 比特一致），`race_invocations=0`，`false_accepts=0`，`live_allocs=0`，`external_calls=0` |
| `1338` 内存安全参考套件（`ace-av` + `ace-native` + `auto-lang-ace-host`） | 实盘 `cargo test --offline` | **21 / 0**（8 + 7 + 6） | `0.805s` | P0/P1 所有权、借用、drop 与跨模块清理全绿 |
| `AMP` `ace-source-cte` | 实盘 `cargo test --offline` | **57 / 0** | `2.109s` | CT 沙箱、缓存、确定性展开全绿 |
| `m7_aav_full_diff`（对接离线 SDK `bin/aav`） | 实盘 `cargo test --offline` | **9 / 0** | `0.508s` | AAV 全量差分等价性全绿 |
| `p1007_foreign_views`（ROS2 ForeignView 兼容） | 实盘 `cargo test --offline` | **7 / 0** | `0.238s` | ForeignView 内存布局与零拷贝视图全绿 |
| `m7_aa2r_full_diff`（对接 `aa2r`） | 实盘 `cargo test --offline` | **10 / 0** | `2.646s` | 含 M6 FFI RAII `created=6 / drops=6 / live=0` |

### 4.2 冻结 `PLAN-1509` 全量 752 行 CL 收据逐项对账

- 来源收据：`$HOME/autostack/plan-artifacts/plan-1509/cl-full/gen1-cl-receipt.json`（SHA-256 `ce230dd0b7810e77fd5ec70f7176d4a948b7ea76f86e686a39f4bc8d82c65725`）
- 总行数 `821`（扣除 `69` 行 `no_paired_av_check`，有效分母 **`752`**）：

| CL 原始状态 | 行数 | M8.5 差异分类 (`parity_class`) | 说明 |
|---|---:|---|---|
| `PASS` | **646** | `EXACT_MATCH` | RACE 与 AACE 同源结果完全一致 |
| `FAIL` | **4** | `AACE_IMPROVEMENT` | 全部 4 行均为 `av.parity.1084.*`（`wrong-object-value-type` / `missing-object-key` / `nil-arithmetic-script` / `null-boxed-callee`），AACE 在静态 `typecheck`/`resolve` 阶段提前拒控，早于旧预期动态 `run` 阶段报错（0 误放行） |
| `named_gap` | **102** | `APPROVED_BOUNDARY` | 显式具名边界：`ffi=67`、`diag-taxonomy=27`、`resource=2`、`typecheck=2`、`compile=1`、`entry-ruling=1`、`nodes=1`、`resolve=1` |
| `adapter_error` | **0** | — | 零基础设施/适配器错误 |
| 未解差额 (`UNRESOLVED_DIFF`) | **0** | `UNRESOLVED_DIFF` | **0 未解语义回归，0 误放行** |

---

## 5. 盘上 5 份手写语法源码零改动守恒（保留至 M8.5-E）

| 相对路径 | 字节数 | 冻结 SHA-256（与盘上实测 100% 一致） |
|---|---:|---|
| `aac/syntax/syntax_program.at` | 53,369 | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` |
| `aac/syntax/syntax_lexer.at` | 27,295 | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` |
| `aac/syntax/syntax_parse.at` | 107,278 | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` |
| `aac/syntax/syntax_grammar_data.at` | 390,518 | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` |
| `aac/syntax/syntax_frontend.at` | 9,540 | `e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466` |

---

## 6. 一键离线复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1518"
mkdir -p "$P/tmp" "$P/m85-a2"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 全量实跑 14 例同源同预算双轨矩阵 + 核心套件与 752 行 CL 对账
python3 -B scripts/m85_a2_matrix_replay.py --run --out "$P/m85-a2"

# 2. 通过 PLAN-1517 门禁与 PLAN-1518 校验器 + 台账文档一致性核验
python3 -B scripts/m85_dual_track_gate.py --validate-parity "$P/m85-a2/a2-matrix-parity.json"
python3 -B scripts/m85_a2_matrix_replay.py --validate "$P/m85-a2/a2-matrix-parity.json"
python3 -B scripts/m85_a2_matrix_replay.py --verify-doc docs/guides/m85-a2-matrix-parity-ledger.md

# 3. 快速单元测试与负控（<= 10.000s，零 Cargo 调用）及 M8/M8.5 联合门禁回归
python3 -B scripts/test_m85_a2_matrix_replay.py
python3 -B scripts/test_m85_dual_track_gate.py
python3 -B scripts/test_m8_c2_joint_signoff.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
