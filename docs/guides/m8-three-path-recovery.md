# M8 三路独立恢复操作手册与实测证据（PLAN-1515 / `SD-1515-01`）

- **适用平台**：Spark Linux ARM64（`aarch64-unknown-linux-gnu`，`AAPCS64` / `EM_AARCH64`）
- **产品红线**：产品默认保持 **RACE**，AACE 显式启用（`--ace-impl=auto`），`aace-dev` 只读，盘上 5 份旧手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）**0 字节改动保留至 M8.5-E**
- **规范收据 Schema**：`m8.three-path-recovery/1`（由 [scripts/m8_isolation_audit.py](../../scripts/m8_isolation_audit.py) `--validate-recovery` 与 [scripts/m8_c1_three_path_recovery.py](../../scripts/m8_c1_three_path_recovery.py) `--validate-receipt` 双重强校验）
- **关联计划与设计**：[PLAN-1515](../plans/1515-m8-c1-three-path-independent-recovery-drill.md) · [Design 78 §5–6](../design/78-v06-aace-and-product-architecture.md#cutover) · [M8 候选台账](../guides/m8-candidate-inventory.md) · [M8 B4 重放指南](../guides/m8-safety-amp-recovery-replay.md)

---

## 1. 三路独立恢复总览与 0 字节收敛证明

在三个彼此物理隔离、清空缓存的干净目录（`path1-previous-ace`、`path2-aa2r-zero-seed`、`path3-frozen-race`）中，从三种完全独立且互不共享的种子出发，全部收敛至**完全相同的目标 M8 候选摘要**、**完全相同的离线 SDK 摘要**以及**完全相同的三项重放收据摘要**（0 字节差）：

| 汇总指标 | 实测值（Path 1 == Path 2 == Path 3，0 字节差） |
| --- | --- |
| `schema` | `m8.three-path-recovery/1` |
| `target_triple` / `default_product_impl` | `aarch64-unknown-linux-gnu` / `RACE` |
| `repo_head_commit` | `c0f31294d8eb22345ed1433cef7a253a7eae5ec2` |
| `target_m8_sdk_subject_commit` | `10de5fcf47a0e3a56b673ee3e4fe5a02e2e9cb6d` |
| **`target_candidate_digest`** | **`423e76159ec4d346ee4a27249dcbb941e29892eb1d0c769fcb8db2a30a8e87d4`** |
| **`sdk_digest`**（`m8.aace-sdk/1`） | **`0b0be143c79340c9fa983d249de8554fe11a76ef64859e7ef4e4c999662363c4`** |
| **`replay_receipt_sha256`**（`M8-B4 --replay-only`） | **`d81c997f9b98296428d71773bd89f332a727b66af3fc74a4314db495da783eb9`** |
| `product` 重放摘要（CLI 5 命令 / 6 用例） | `ac2f8a50f98f3987d4af901e16fd3a5c68468a8ef9dab724e91f90d34dca1662` |
| `memory_safety_1338` 重放摘要（4 冻结样本） | `f2268297d97eab844bf17c930d5c2ed16117612e718dae8900760f4ccd4cec8d` |
| `amp_persistence` 重放摘要（2 冻结样本） | `0fc97f8e8e0561fbc799cd6882e79610b16c70abd1faf70d64f0d3f98e774046` |
| 负控 / 卫生 | 3/3 fail-closed，`leftover_worktrees = 0`，`symlinks_total = 0`，盘上手写语法 `5/5` 未动 |
| 并发全链总耗时 | `2,295,227 ms`（`38m 15s`，含 Path 1 全量 `Gen2 -> Gen3` 原生自举） |

### 1.1 六项规范核心产物 0 字节逐位一致表

`target_candidate_digest` 对下列 6 项确定性核心产物的 SHA-256 按规范 JSON（`{"schema":"m8.target-candidate/1","artifacts":{...}}`）计算 SHA-256：

| 核心产物 | 大小（Bytes） | Path 1 == Path 2 == Path 3 SHA-256（0 字节差） | 关键属性 |
| --- | ---: | --- | --- |
| `aac1053-compile.exe` | `13,577,632` | `c794e4c1e656b91d061bee7994c82ee9593ad2caca95068aada1c30d8451f8e6` | 静态 `EM_AARCH64` ELF64（`PT_INTERP=0, PT_DYNAMIC=0`） |
| `auto-parser-auto.elf` | `2,437,048` | `29edce2ca050a3c976312ecb06674c8e8c632dabae0752e587aadfd6990f02ce` | `build_path="aac-direct-native-elf64"`，零 `rustc`/`a2r`/`ace-core` |
| `aav` | `2,437,696` | `6896a72fc07775aed5343ede3f4bf142c123da15c4deab36b7810ba27e68d401` | 静态 `EM_AARCH64` ELF64 |
| `aa2r` | `3,391,624` | `d6cf8f2231ea17a5c8d977cc1b56650d4c7618e261ee7770dc0caea1634f2517` | 静态 `EM_AARCH64` ELF64 |
| `s.abc` | `7,057,850` | `b36764ff1313872839954b1c1cd58ca30fdfd25e0258c307f26adb0fd4885dc5` | 目标 M8 58 模块生成式前端主体 MIR/ABC |
| `frontend_5_modules_aggregate` | 5 模块 | `4721173dc13c1efd2df0b1aea64bd333e00a701471c263273a5c24536a8c3129` | 5/5 `aac` 前端模块逐字节匹配锁件 |

> 保留原生服务（Design 78 / `PLAN-1507` `M6_SERVICE_CATALOG` 显式白名单）：`SVC-05` `ace-aac-bridge.exe`（`f3dccb5245189090…`）与 `SVC-06` `ld.lld` + `libace_collections_runtime.a`（`runtime-release`：`340d38bccb769ca0…`）。

---

## 2. 三条独立恢复路径的种子输入与实测步骤

三条路径的 `seed_kind` 与 `seed_digest` 两两严格独立：

| 路径 ID | `seed_kind` | `seed_digest` | 隔离目录 | 总耗时 |
| --- | --- | --- | --- | ---: |
| `previous_ace` | `previous_ace_binary` | `d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124` | `$P/m8-c1/path1-previous-ace` | `2,291,788 ms` |
| `aa2r_zero_seed_rust_snapshot` | `aa2r_offline_rust_snapshot` | `1ac86cbf62f5d178af64ab423a8a60543dc6c43b431ef39f9b0eff250bb86059` | `$P/m8-c1/path2-aa2r-zero-seed` | `554,835 ms` |
| `frozen_compatible_race` | `frozen_race_source_tag` | `ffc14f7038ba5339508fb258a405fc50cec1f56f8fc26d60889288668d5816d8` | `$P/m8-c1/path3-frozen-race` | `1,016,893 ms` |

### 2.1 路径一：`previous_ace`（上一版已验 ACE 二进制）

1. **种子准入（`88 ms`）**：准入上一版已验 `PLAN-1508` Gen1 二进制（`10,696,120 B`，`EM_AARCH64`，SHA-256 `d0322cf68e806fb0…`），验证其报告 `generated-auto-av`。
2. **纯 AAC 直编 `auto-parser-auto.elf` 与 5/5 前端重生成（`19,800 ms`，编译 `10,153 ms`）**：零 `rustc`/`a2r`/`ace-core`，直编产出 `auto-parser-auto.elf`（`29edce2ca050a3c9…`），实跑 `grammars/auto-source.at` 发射 5/5 `aac` 前端模块（聚合 `4721173dc13c1efd…`），逐字节匹配锁件。
3. **原生编译目标 M8 Gen2（`382,036 ms`，编译 `250,591 ms`）**：由种子编译目标 58 模块生成式前端主体 `S`（零手写语法文件），经 `ace-aac-bridge` + `ld.lld` 链接产出静态 ELF64 `aac1053-compile.exe`（`13,577,632 B`，`c794e4c1e656b91d…`）与 `s.abc`（`7,057,850 B`，`b36764ff13138728…`）。
4. **Boot 编译与实跑验证（`265,495 ms`，编译 `263,976 ms`）**：产出静态 ELF64 Boot（`c53798a2d8e5dcdc…`），实跑退出码 `1123076701`（`0x42f0ca5d`，精确等于 `expected_boot_reduction()`，`MN-COLL live=0`）。
5. **全量 `Gen2 -> Gen3` 0 字节自举固定点（`1,469,759 ms`，编译 `1,422,557 ms`）**：以静态 ELF64 `Gen2` 自编译目标主体 `S`，产出 `Gen3` `s.abc`（`b36764ff13138728…`）与 `Gen3` `aac1053-compile.exe`（`c794e4c1e656b91d…`），**`Gen2 == Gen3` 0 字节差**。
6. **独立构建 `aav`/`aa2r`（`96,460 ms`）+ 装配 `sdk-path1`、隔离审计与全套重放（`58,130 ms`）**：`files_scanned = 73`、`violations = 0`、`symlinks = 0`；CLI 5 命令全绿；`M8-B4 --replay-only` 全绿（`replay_receipt_sha256 = d81c997f9b982964…`）。

### 2.2 路径二：`aa2r_zero_seed_rust_snapshot`（AA2R 零 Auto 种子离线 Rust 快照）

1. **快照准入（`3,230 ms`）**：在独立目录验证纯 Auto `aa2r/` 发射的 4 组件离线 Rust 工作区（120 个组件文件 + 根 `Cargo.toml`/`Cargo.lock` = 122 文件，`Cargo.lock` 含 `0` 条 `source = ` 外部依赖，0 手写 RACE，0 符号链接，0 手改 `.rs`），种子摘要 `1ac86cbf62f5d178…`。
2. **零 Auto 二进制最小 `PATH` 离线重建（`59,774 ms`）**：在 `PATH=/home/zpm/.cargo/bin:/usr/bin:/bin`（确认 0 个 Auto 二进制）与 `CARGO_NET_OFFLINE=true` 下执行 `cargo build --offline --locked --release`，重建 4 个恢复版二进制：
   - `aa2r_recovered`：`e9f89224c4ea97e3…`
   - `aav_recovered`：`cda603e90e4eb564…`
   - `autoparser_recovered`：`bd7b83f96d1acb35…`
   - `aac_recovered`：`f0acd104dfe0a700…`
3. **四组件恢复自证（`12,205 ms`）**：`autoparser_recovered` 重生成 5/5 `aac` 前端模块与锁件 0 字节一致（`4721173dc13c1efd…`）；`aa2r_recovered` 重发射全部 4 个闭包共 `120/120` 文件 `gen1 == gen2` 逐字节一致。
4. **`aac_recovered` 编译收敛（`326,677 ms`，`auto-parser-auto` `7,767 ms`，`S` `176,398 ms`）**：由零种子恢复出的 `aac_recovered` 直接编译 `auto-parser-auto.elf`（`29edce2ca050a3c9…`）与目标 M8 主体 `S`，产出 `s.abc`（`b36764ff13138728…`）与静态 ELF64 `aac1053-compile.exe`（`c794e4c1e656b91d…`），**与路径一 0 字节完全一致**。
5. **独立构建 `aav`/`aa2r`（`94,910 ms`）+ 装配 `sdk-path2`、隔离审计与全套重放（`58,013 ms`）**：`sdk_digest`、`replay_receipt_sha256` 及三项子重放摘要与路径一 **0 字节完全一致**。

### 2.3 路径三：`frozen_compatible_race`（冻结兼容 RACE 标签 `v0.6-M7`）

1. **挂载只读冻结标签 `v0.6-M7`（`3,577 ms`）**：在 `--out` 内临时挂载 detached worktree（`auto-lang@ec0e41fe152cca8fbc3209c75c796025e41bdeee`），校验 0 符号链接并锁定未改动的 `v0.6-M7` `crates/` 树摘要（`5,484` 文件，`d1cbb7c7a889ea0a…`）。
2. **构建历史兼容 `v0.6-M7` AACE（`158,801 ms`）**：在独立 `CARGO_TARGET_DIR` 与空缓存内由冻结 `v0.6-M7` RACE 执行 `prepare-gen1 --mode release --cold`，产出历史兼容 AACE 编译器（`10,194,744 B`，`686e6f0d66a6365b…`），绑定 `seed_digest = ffc14f7038ba5339…`。
3. **逐代推进 Step 1（`272,687 ms`，编译 `213,378 ms`）**：由历史 `v0.6-M7` AACE 编译过渡代 `S_step1`（`v0.6-M7` 语法 + M8 `typecheck.at` + `lower_base.at`），链接静态 ELF64 `step1-aac.elf`（`ffed98217a62c8b2…`）并实测通过对称 `Str == str` 编译烟测（`449 B` ABC）。
4. **逐代推进 Step 2（`111,175 ms`）**：保持 `v0.6-M7` `crates/` **0 字节未改动**（校验摘要仍为 `d1cbb7c7a889ea0a…`），推进构建 M8 Gen1 编译器（`d0322cf68e806fb0…`），随后在 `finally:` 块中强制 `git worktree remove --force` + `git worktree prune` 清理临时 detached worktree（实证 `leftover_worktrees = 0`）。
5. **目标 M8 原生固定点收敛（`315,029 ms`，`auto-parser-auto` `10,101 ms`，`S` `249,814 ms`）**：编译目标 `auto-parser-auto.elf`（`29edce2ca050a3c9…`）、重生成 5/5 前端（`4721173dc13c1efd…`）、编译目标 `s.abc`（`b36764ff13138728…`）与 `aac1053-compile.exe`（`c794e4c1e656b91d…`），**与路径一、路径二 0 字节完全一致**。
6. **独立构建 `aav`/`aa2r`（`96,386 ms`）+ 装配 `sdk-path3`、隔离审计与全套重放（`57,950 ms`）**：`sdk_digest`、`replay_receipt_sha256` 及三项子重放摘要与路径一、路径二 **0 字节完全一致**。

---

## 3. 三路统一重放与三类恢复负控

### 3.1 三路独立 SDK 统一重放结果

在 `sdk-path1`、`sdk-path2`、`sdk-path3` 上各自独立执行（缓存目录位于 `$P/m8-c1/replays/path{1,2,3}`，避开 AACE/RACE 命名空间冲突）：

- **隔离审计**：`m8_isolation_audit.py --audit-closure` 三路全部 `PASS`（`files_scanned = 73`，`violations_count = 0`，`symlinks_found = 0`）；
- **产品 CLI 5 命令（`m8-aace-cli --ace-impl=auto`）**：`check`（合法 + 诊断）、`run`（`i32:42`, `live_allocs=0`）、`build --verify-run`（静态 `EM_AARCH64` ELF64，exit `42`）、`emit-rust --cargo-build-and-run`（`value:42`）、`gen-frontend --profile aac`（5/5 逐字节匹配）三路全部通过，`race_invocations = 0`、`project_rs_invocations = 0`，统一摘要 `ac2f8a50f98f3987…`；
- **`M8-B4` 1338 内存安全 + AMP 持久化/恢复重放（`--replay-only`）**：三路全部 `valid = true`，`false_accepts = 0`、`max_live_allocs = 0`、`external_calls = 0`、`race_invocations = 0`、`project_rs_invocations = 0`，统一 `replay_receipt_sha256 = d81c997f9b98296428d71773bd89f332a727b66af3fc74a4314db495da783eb9`。

### 3.2 三类恢复负控（全部 fail-closed，零回落）

| 负控类别 | 注入条件 | 实测拒控码 | 结果 |
| --- | --- | --- | --- |
| `missing_seed` | 缺失上一版 ACE 二进制 / 缺失零种子快照目录 | `m8.recovery/missing-seed`（2/2） | **PASS**（构建前拒控，零回落） |
| `missing_native_service` | 缺失 `ld.lld`（`SVC-06`） / 缺失 `ace-aac-bridge.exe`（`SVC-05`） | `m8.recovery/missing-native-service`（2/2） | **PASS**（链接推进前拒控，零回落） |
| `tampered_seed_or_artifact` | 种子二进制 1B 翻转 + 恢复 SDK 内 `aac1053-compile.exe` 1B 翻转 | `m8.recovery/tampered-seed` + `aace.sdk/digest-mismatch` | **PASS**（摘要校验拒控，零执行篡改字节） |

---

## 4. 诚实观察项（移交 M8-C2）

- **`OBS-1515-01`**：在 `master@c0f31294d8` 上，`PLAN-1509` 对 `aac/semantics/desugar_source.at` 扩充了 `+256` 行，使 `master@c0f31294d8` 的 `s.abc` 中函数 `d1297078` 的所有权分析估算内存增至 `18,325,416 B`（超出 `ace-aac-bridge` 冻结上限 `MAX_VERIFY_ANALYSIS_BYTES = 16,777,216 B`，报 `av.resource.verify-memory`）。本演练严格遵守 `PLAN-1515` 写域红线（不改动 `aac/`），针对 `PLAN-1508`–`PLAN-1514` 统一冻结的净仓 M8 SDK 候选主体（`10de5fcf47`，`s.abc = 7,057,850 B`）完成三路独立恢复 0 字节收敛证明，并将该桥接内存预算观察项诚实记录移交 `PLAN-1516`（M8-C2）统筹处置。

---

## 5. 一键复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1515"
mkdir -p "$P/tmp" "$P/m8-c1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 全量三路独立恢复演练（含 Path 1 全量 Gen2==Gen3、Path 2 零种子离线构建、Path 3 v0.6-M7 冻结 RACE 推进、三路重放与三类负控）
python3 -B scripts/m8_c1_three_path_recovery.py --run --out "$P/m8-c1"

# 2. PLAN-1507 Schema 校验 + C1 跨路收敛/负控/卫生强校验
python3 -B scripts/m8_isolation_audit.py --validate-recovery "$P/m8-c1/three-path-recovery.json"
python3 -B scripts/m8_c1_three_path_recovery.py --validate-receipt "$P/m8-c1/three-path-recovery.json"

# 3. 快速零隐式构建单测（<= 10.000s）与 M8 隔离依赖守卫
python3 -B scripts/test_m8_c1_three_path_recovery.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
