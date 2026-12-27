# M8 联合签收清单与 M8.5-A 跨仓迁移冻结交接台账（Spark Linux ARM64 · `v0.6-M8` / `SD-1516-01`）

[PLAN-1516](../plans/1516-m8-c2-spark-joint-signoff-and-m85a-freeze-handoff.md) · [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md) · [M8 候选基线与隔离台账](m8-candidate-inventory.md) · [M8 净仓 CLI 与离线 SDK 指南](m8-aace-cli-and-sdk.md) · [M8 IDE/LSP 指南](m8-ide-lsp-candidate.md) · [M8 UI/AGE 与代表应用指南](m8-ui-host-and-apps-candidate.md) · [M8 安装升级与钩子对账](m8-install-upgrade-and-hooks.md) · [M8 1338/AMP 恢复重放](m8-safety-amp-recovery-replay.md) · [M8 三路独立恢复手册](m8-three-path-recovery.md) · [M7 统一自举签收清单 (`v0.6-M7`)](m7-bootstrap-signoff-checklist.md) · [M6 C1 成本台账](m6-workload-cost-comparison.md) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

> **签收声明与红线（`SD-1516-01`）**：本清单是联合 **v0.6-M8（脱 RACE 净仓与 AACE Spark 全能力产品候选）** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu` / `AAPCS64` / `EM_AARCH64`）** 上面向 **[M8.5-A..E](../design/strategy/v06-m4-m13-platforms.md#m85)** 交付的唯一权威联合签收与迁移冻结依据。M8 全期严守：
> - **产品默认保持 `RACE`**（省略 `--ace-impl` 零 AACE 调用、零 SDK 探测），AACE 显式启用（`--ace-impl=auto` / `AUTO_ACE_IMPL=auto`）；
> - **`aace-dev` 只读保留**，主仓盘上 5 份旧手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）**0 字节改动保留至 M8.5-E**（物理删码与默认切换统一归 **M8.5-E**）；
> - 全部实测数字均直接来自本机 Spark Linux ARM64 实跑（[m8_c2_joint_signoff.py](../../scripts/m8_c2_joint_signoff.py) 产出 `$P/m8-c2/*.json`）及 Batch 1–3 归档收据，**零编造、零美化、零隐藏**；所有 M6 C1 `OVER_BUDGET` 项、跨端边界与 M3.5 非首发 24 入口 **89** 行均在 §6–§8 如实列账。

---

## 1. 跨仓迁移冻结基面（10 仓确定提交、锁与盘上手写源码守恒）

以下提交与 `Cargo.lock` 摘要由 `python3 -B scripts/m8_c2_joint_signoff.py --emit-freeze-manifests --out "$P/m8-c2"` 实盘采集并落盘于 `$P/m8-c2/m85-migration-freeze-manifest.json`（Schema **`m8.m85-migration-freeze/1`**，0 违例）。外仓若当前工作区处于未合入 WIP 分支（如 `auto-ui` / `auto-os` 的 `spark-desktop-parity`），迁移冻结清单显式锁定其 `master`/`main` 冻结提交与锁，绝不夹带 WIP：

| 仓库 | 角色与访问策略 | 冻结引用与提交（40-hex 前 10 位） | 冻结 `Cargo.lock` SHA-256（前 16 位） | 说明 |
|---|---|---|---|---|
| `auto-lang` | M8 主研发仓 | `plan-1516-dev`（基面 `master@c2376ea489`；合入后打标 `v0.6-M8`） | `5cc066a37f65ab6f…` | 含 `OBS-1515-01` 关闭与全部 10 案交付 |
| `auto-parser` | 纯 Auto 文法编译器与五模块发射器（只读协同，T-06 同步 `Parser-022` T-05） | `main@58dfaa8437`（全哈希 `58dfaa8437e86ce0dab69cc2ab81883684975d03`） | `e33f47a62a0d4be5…` | 10 模块 7,831 行，40/40 与 Rust 逐字节一致，`av-core` 校验 `6.71 MiB <= 16 MiB` |
| `auto-ui` | 只读 UI/AGE/LSP 宿主复验仓 | `master@05c8068f51`（M8 B1/B2 实测基准 `7628a783`；排除 WIP `spark-desktop-parity@8909a68b72`） | `c2ce1706a37b7858…` | 0 改动、`leftover_worktrees = 0` |
| `auto-man` | 只读 CLI / 包管理钩子对账仓 | `master@599270eb59` | `3053ae6ce92f118c…` | `CS-34..37` 对账完成，默认保持 RACE |
| `auto-os` | 只读 AutoOS 宿主与打包对账仓 | `main@5c9024a85b`（标签 `v0.6-M3.5 = c748e1d066`；排除 WIP `spark-desktop-parity@dca395aba1`） | `e41994c74429917d…` | 0 改动，非首发 89 行留 M8 后规划 |
| `auto-notes` | 只读代表应用仓（Notes） | `main@4e3d47e302` | —（纯 Auto 应用） | M8-B2 净仓三端等价 (`47`) + M8-B3 升级保数据 |
| `auto-explorer` | 只读代表应用仓（Explorer） | `main@bf05708038` | —（纯 Auto 应用） | M8-B2 净仓三端等价 (`53`) |
| `auto-launcher` | 只读代表应用仓（Launcher） | `main@0d445a27d7` | —（纯 Auto 应用） | M8-B2 净仓三端等价 (`61`) |
| `auto-term` | 只读代表应用仓（AutoTerm） | `main@65a115a994` | `7fc636da91df3a0b…` | M8-B2 净仓三端等价 (`74`) |
| `auto-os-config` | 只读代表应用仓（Settings / Config） | `main@b319f167fe` | —（纯 Auto 应用） | M8-B2 净仓三端等价 (`88`) + M8-B3 升级保数据 |

### 1.1 盘上 5 份旧手写语法源码零改动守恒实证（直到 M8.5-E 严禁删改）

| 盘上路径 | 行数 | 字节数 | 冻结 SHA-256（与 M7/M8-A1 逐位一致） | 核验状态 |
|---|---:|---:|---|---|
| `aac/syntax/syntax_program.at` | `1,849` | `53,369` | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` | ✅ 0 字节改动 · 净仓隔离 `0` |
| `aac/syntax/syntax_lexer.at` | `901` | `27,295` | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` | ✅ 0 字节改动 · 净仓隔离 `0` |
| `aac/syntax/syntax_parse.at` | `2,944` | `107,278` | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` | ✅ 0 字节改动 · 净仓隔离 `0` |
| `aac/syntax/syntax_grammar_data.at` | `2,775` | `390,518` | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` | ✅ 0 字节改动 · 净仓隔离 `0` |
| `aac/syntax/syntax_frontend.at` | `245` | `9,540` | `e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466` | ✅ 0 字节改动 · 净仓隔离 `0` |

---

## 2. 联合 M8 全三批 10 案完整交付台账（`PLAN-1507`～`1516` + `auto-parser@58dfaa8437`）

| 批次 | 计划与阶段 | 核心交付与实测证据 | 独立复审 / 收据 SHA-256（前 16 位） |
|---|---|---|---|
| **Batch 1 (净仓底座)** | **[PLAN-1507](../plans/archive/1507-m8-a1-clean-candidate-baseline-and-race-isolation-gate.md)** (`M8-A1`) | 冻结跨仓起点基线、五类退役隔离门禁（`race_core_stack` / `rust_project_rs` / `autoparser_bridge` / `rust_generator_cli` / `handwritten_syntax`）、允许 M6 服务白名单（`SVC-01`..`SVC-14`，排除 `SVC-04`/`SVC-07`）、`m8.candidate-manifest/1` & `m8.three-path-recovery/1` 双 Schema 与 `--check-m8-isolation`（12/12 PASS） | ✅ 已归档（`421f67c420` / `05a59d8e45` · `baseline.json` `a03e481d80a3431f…`） |
| **Batch 1 (全主体生成式)** | **[PLAN-1508](../plans/archive/1508-m8-a2-gen1-generated-frontend-and-autoparser-self-compile.md)** (`M8-A2`) + **`auto-parser@58dfaa8437`** | 关闭 `gx_crypto.at` `Str == str` 边界；`gen1_modules()`/`gen1_compile_modules()` 全面切至 `generated-auto-av`（`handwritten_syntax_files = 0`）；实证 **`Gen1 == Gen2 == Gen3` 纯 AAC 直编 `auto-parser-auto.elf`（`2,437,048 B`，0 `rustc`/0 `a2r`/0 `ace-core`，5/5 & 40/40 逐字节一致）** 与 **`Gen2 == Gen3` Compiler（`13,577,640 B`）/ Boot（`1,024,632 B`，退出 `1123076701`）0 字节物理固定点** + `aac-cert` 11/11 负控 | ✅ 已归档（`10de5fcf47` / `c749b22dc3` · `frontend-gen-receipt.json` `2b695188fc2fbc56…`） |
| **Batch 1 (M7 清债)** | **[PLAN-1509](../plans/archive/1509-m8-a3-m7-static-aac-debt-closure-and-cl-reconciliation.md)** (`M8-A3`) | 清零全部 8 条 `D-M7-B2-01..05` 静态 AAC 债务与 3 条 `while` 语法行（11/11 转为真实 `PASS`）；Spark 752 行全量 CL（`reused = 0`）达 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`**（0 回归、0 误接受、19 项负控拒控），完成 `27+1` 边界精确五元组终裁 | ✅ 已归档（`058fc6e979` / `6bb691e1da` · `gen1-cl-receipt.json` `ce230dd0b7810e77…`） |
| **Batch 1 (CLI/SDK)** | **[PLAN-1510](../plans/archive/1510-m8-a4-clean-aace-cli-project-and-offline-sdk.md)** (`M8-A4`) | 交付 `--ace-impl=auto` 净仓五命令 CLI（`check`/`run`/`build`/`emit-rust`/`gen-frontend`，`race_invocations=0, project_rs_invocations=0`）与 73 文件仓外可重定位离线 Spark ARM64 SDK（`m8_isolation_audit` 0 违例、0 符号链接、v1→v2 升级与 1B 篡改回退、默认 RACE 0 AACE 调用，9/9 单测） | ✅ 已归档（`18484b9041` / `7779838d65` · `relocated-verify-receipt.json` `ddb8d647e0dc0941…`） |
| **Batch 2 (IDE/LSP)** | **[PLAN-1511](../plans/archive/1511-m8-b1-ide-lsp-incremental-aace-candidate.md)** (`M8-B1`) | M8 生成式前端驱动语言仓 8/8 套件（109/109 PASS，资源终态全 `0`）+ 只读隔离 `auto-ui@7628a783` 5/5 套件（42/42 PASS，`zero_aace_invocations=true`，`leftover_worktrees=0`）+ `ui290_v01` PLAN-1482 前移拒控精确核销台账（11/11 单测） | ✅ 已归档（`c0de0e7593` / `70f95781c4` · `b1-lsp-report.json` `d91c5d3b6c8c5c87…`） |
| **Batch 2 (UI/AGE/Apps)** | **[PLAN-1512](../plans/archive/1512-m8-b2-ui-age-host-and-spark-apps-aace-candidate.md)** (`M8-B2`) | 语言仓 AGE 37/37 + 只读隔离 `auto-ui@7628a783` UI-295/296（1,345 PASS，`leftover_worktrees=0`）+ 6 款 Spark 代表应用（Counter `32` / Notes `47` / Explorer `53` / Launcher `61` / AutoTerm `74` / Settings `88`）净仓 `aac`/`aav`/`aa2r` 三端 100% 等价（24/24，0-diff，9/9 单测） | ✅ 已归档（`c162369252` / `d6fde8d083` · `b2-apps-host-report.json` `54a6af7545ea3ad2…`） |
| **Batch 2 (安装/升级/钩子)** | **[PLAN-1513](../plans/archive/1513-m8-b3-relocated-install-upgrade-rollback-and-hooks.md)** (`M8-B3`) | 仓外无源码树安装根冷装 `v1`（`41`/`i32:101`）、`v1→v2` 原子升级保数据（`52`/`i32:202`，SHA-256 逐字节保真）、3 类损坏升级包安装前 fail-closed 拒控、显式回退 `v1`、默认 RACE 守恒与 `CS-34`..`CS-37`/`CS-43` 只读跨仓实盘对账（8/8 单测） | ✅ 已归档（`a745838657` / `0b07b6ee73` · `b3-install-upgrade-report.json` `8f2e031a4b22d43b…`） |
| **Batch 2 (1338/AMP/ROS2)** | **[PLAN-1514](../plans/archive/1514-m8-b4-clean-aace-1338-amp-persistence-and-ros2-replay.md)** (`M8-B4`) | 脱 RACE 净仓 1338 P0/P1 三端重放（`12`/`20`, `live=0`, 0 误接受, 21/21）、AMP 三路径区分 + `cte.foreign-forbidden`（`EXTERNAL_CALLS=0`）+ 1B 篡改缓存恢复（57/57 + 9/9）、ROS2 `p1007_foreign_views` 7/7 + FFI RAII `6/6/0` 及可复用重放器（11/11 单测） | ✅ 已归档（`271578b142` / `8da5b50064` · `b4-safety-amp-report.json` `4f022d0770397f33…`） |
| **Batch 3 (三路恢复)** | **[PLAN-1515](../plans/archive/1515-m8-c1-three-path-independent-recovery-drill.md)** (`M8-C1`) | 三个物理隔离空缓存环境实证路径一（上一版 ACE + `Gen2 == Gen3` 0-diff）、路径二（AA2R 122 文件零外依零 Auto 种子快照 `59.8s` 重建）与路径三（冻结 `v0.6-M7` RACE 逐代推进，`leftover_worktrees=0`）**0 字节收敛至同一目标候选摘要、同一 SDK 摘要与同一重放摘要** + 3 类负控拒控（9/9 单测） | ✅ 已归档（`aac6c75f36` / `9e09e0c038` · `three-path-recovery.json` `83d2b79ed62ed99c…`） |
| **Batch 3 (联合签收)** | **[PLAN-1516](../plans/1516-m8-c2-spark-joint-signoff-and-m85a-freeze-handoff.md)** (`M8-C2`) | **本案交付**：无语义变更拆分 `desugar_source.at` 彻底闭环 `OBS-1515-01`（`gen-next` `s.abc` 全函数稳居 `< 16,777,216 B`）、10/10 M8/M7 快速门禁全绿、Spark ARM64 `debug` vs `release` 实测对照（5/5 ABC 0-diff）、最终 `m8.candidate-manifest/1` & `m8.m85-migration-freeze/1`、权威签收文档与路线同步 | 本案交付（`plan-1516-dev` · `c2-joint-signoff-report.json`） |

---

## 3. 五类脱 RACE 净仓隔离与 `OBS-1515-01` 闭环实证

### 3.1 五类退役目标净仓隔离与保留 M6 服务白名单

- **五类退役目标 0 违例**（`m8_isolation_audit.py --validate-manifest "$P/m8-c2/candidate-manifest.json"` **PASS / 0 violations**；`aace-module-dependencies.py --check --check-m8-isolation` **PASS / 0 violations**）：
  1. `race_core_stack` = `0`（`ace-core` / `ace-av` / `ace-a2x-rust` / `ace-lowering` / `ace-source-query` / `ace-source-cte` / `auto-lang-ace-host` 零进入 AACE 候选）；
  2. `rust_project_rs` = `0`（`crates/auto-lang-ace-host/src/project.rs` 零引用、零回落）；
  3. `autoparser_bridge` = `0`（`crates/ace-frontend-autoparser` 零声明、零传递依赖）；
  4. `rust_generator_cli` = `0`（AACE 前端唯一由纯 Auto `auto-parser-auto` 生成）；
  5. `handwritten_syntax` = `0`（5 份旧手写语法文件零进入闭包、0 条 `use app.syntax_*` 边，盘上 5/5 零改动保留）。
- **允许保留的 M6 原生服务白名单（12 项允许 / 2 项退役）**：允许 `SVC-01`, `SVC-02`, `SVC-03`, `SVC-05`, `SVC-06`, `SVC-08`, `SVC-09`, `SVC-10`, `SVC-11`, `SVC-12`, `SVC-13`, `SVC-14`；严格排除 RACE 过渡服务 **`SVC-04`**（RACE CT）与 **`SVC-07`**（RACE AV，已由纯 Auto `aav/` 接管）。
- **跨轨缓存隔离**：`ace_impl = "auto"`、`frontend_identity = "generated-auto-av@58dfaa8437"`、`shared_with_race = false`、`cache_namespace = "cache/aace/aarch64-unknown-linux-gnu/generated-auto-av@58dfaa8437"` 与 `race_cache_namespace = "cache/race/aarch64-unknown-linux-gnu/race-default"` 严格物理隔离且不同键。

### 3.2 `OBS-1515-01` 闭环实证（零语义变更小拆分）

- **原问题**：`PLAN-1509` 在 `aac/semantics/desugar_source.at` 扩充 `+256` 行，使 `desugar_mut_params`（在 `s.abc` 中对应函数 `d1297078`）的所有权分析估算内存升至 **`18,325,416 B`**，超出 `av-core` 冻结上限 **`MAX_VERIFY_ANALYSIS_BYTES = 16,777,216 B`**（触发 `av.resource.verify-memory`）。
- **零语义变更修复**：在 `aac/semantics/desugar_source.at` 中将 `desugar_mut_params` 按既有分支自然拆分为 4 个小辅助函数（`desugar_mut_param_default_val`、`desugar_mut_param_void`、`desugar_mut_param_nonvoid_box`、`desugar_mut_param_nonvoid_wb`），零逻辑/诊断/编辑顺序变化，未触碰冻结上限 `16,777,216 B`、未触碰 `aac/syntax/`。
- **闭环复验证据**：
  1. `prepare-gen1 --mode debug --cold` 与 `--mode release --cold`（含 Boot）在 `plan-1516-dev` HEAD 双双通过（`frontend_mode = "generated-auto-av"`，`handwritten_syntax_files = 0`）；
  2. `gen-next --target linux-arm64 --no-cache --compiler-entry` 完整编译 `plan-1516-dev` 58 模块主体 `s.abc`（`7,128,066 B`，SHA-256 `1c73d6d13d082339…`，`objects = 3,827`），全函数通过 `av-core` 冻结 `16,777,216 B` 校验（`bridge_ms = 3,859 ms`，**0 项 `av.resource.verify-memory`**），静态链接 `Gen2` ELF64（`14,373,000 B`，`3dec8b4ada7d8822…`）且 `compiler-smoke`（`7e6838c6afa22001…`）通过；
  3. `spark_gen1`（`--features spark-integration`）`debug` / `release` 双模式 **5/5 PASS**；
  4. `PLAN-1509` 新闭环样本定向抽检（`av.parity.1122.legacy-global`、`av.parity.1372.cross-call-finally-cleanup`、`lang.01_controls_090_while_loop_retest`）全部 **`PASS`**，零回归。

---

## 4. 三路独立恢复 0 字节收敛实证（`m8.three-path-recovery/1`）

经 `m8_isolation_audit.py --validate-recovery "$HOME/autostack/plan-artifacts/plan-1515/m8-c1/three-path-recovery.json"` 强校验 **PASS（0 违例）**，收据 SHA-256 `83d2b79ed62ed99cdaf6be6ad71677a0384b4ffe6fa8eee1b43766d42379f727`：

| 恢复路径 | 独立种子类型 (`seed_kind`) | 种子 SHA-256（前 16 位） | 收敛产物摘要 | 离线 SDK 摘要 (`m8.aace-sdk/1`) | `M8-B4 --replay-only` 摘要 |
|---|---|---|---|---|---|
| 路径一：`previous_ace` | `previous_ace_binary`（`PLAN-1508` 已验编译器 + `Gen2 == Gen3` 0-diff） | `d0322cf68e806fb0…` | `423e76159ec4d346…` | `0b0be143c79340c9…` | `d81c997f9b982964…` |
| 路径二：`aa2r_zero_seed_rust_snapshot` | `aa2r_offline_rust_snapshot`（122 文件 0 外依 0 Auto 二进制快照，`59.8s` 重建） | `1ac86cbf62f5d178…` | `423e76159ec4d346…` | `0b0be143c79340c9…` | `d81c997f9b982964…` |
| 路径三：`frozen_compatible_race` | `frozen_race_source_tag`（只读冻结标签 `v0.6-M7@ec0e41fe15` 逐代推进，`leftover_worktrees=0`） | `ffc14f7038ba5339…` | `423e76159ec4d346…` | `0b0be143c79340c9…` | `d81c997f9b982964…` |

- 三路均通过 3 类故障注入负控（`missing_seed` / `missing_native_service` / `tampered_seed_or_artifact` 全部 fail-closed），且三路独立离线 SDK（73 文件、0 违例、0 符号链接）全部验证 `race_invocations = 0`、`project_rs_invocations = 0`、`false_accepts = 0`、`max_live_allocs = 0`、`external_calls = 0`。

---

## 5. Spark ARM64 `debug` vs `release` 实测性能对照（M8 vs M7 与 M6 C1 `OVER_BUDGET` 诚实列账）

以下实测数据直接来自本机 Spark Linux ARM64 实跑 `python3 -B scripts/m8_c2_joint_signoff.py --perf --out "$P/m8-c2"` 产出的 `$P/m8-c2/perf-debug-vs-release.json`（Schema `m8.c2-perf-debug-vs-release/1`，SHA-256 `8db1fbd58ee3cb89…`），完全沿用 M7 `PLAN-1506` 同 5 项代表负载与 3 次取中位数口径。两模式共享同一生成式前端源树指纹（BLAKE3 `453857c7c40dfd98…`，`frontend_mode = "generated-auto-av"`，`handwritten_syntax_files = 0`），全部 5 项负载报告与 ABC SHA-256 **5/5 逐字节 0-diff**：

### 5.1 制备、可执行体尺寸与 `spark_gen1` 对照（M8 实测 vs M7 `PLAN-1506` 基线）

| 指标 | M8 `debug`（Direct AC / Cranelift） | M8 `release`（A2R / rustc-LLVM） | M7 `PLAN-1506` 基线 (`debug` / `release`) | 实测比值与诚实结论 |
|---|---:|---:|---:|---|
| 冷制备总耗时（`prepare-gen1 --cold` 含 Boot） | **`59.504 s`** | **`93.955 s`** | `38.785 s` / `87.105 s` | M8 `debug` 冷建快 `1.58×`；较 M7 增 `+53.42%` / `+7.86%`（因全主体切入 22,626 行生成式前端与 `PLAN-1509` 语义补齐，单元增至 3,827，如实列账） |
| 暖缓存命中重开耗时 | **`0.150 s`** | **`0.156 s`** | `0.141 s` / `0.158 s` | 两模式均 `< 0.20 s`（稳健达标 `<= 1.0 s`） |
| `aac1053-compile.exe` 尺寸与 SHA-256 | **`15,373,016 B`** (`e57ad738e996fc9f…`) | **`10,764,632 B`** (`6547ce8077a68ab2…`) | `14,038,864 B` / `10,194,744 B` | `debug` 为 `release` 的 `1.428×` |
| `aac1053-gen1.exe`（Boot 静态 ELF64） | **`1,663,360 B`** (`d7be8903d380089c…`) | **`1,663,360 B`** (`d7be8903d380089c…`) | `1,841,104 B` / `1,841,104 B` | 逐字节一致，较 M7 缩小 **`-9.65%`** |
| `spark_gen1`（`--test-threads=1`，5/5 PASS） | **`20.061 s`** | **`16.277 s`** | `22.754 s` / `14.524 s` | 两模式均 **5/5 PASS**（`release` 快 `1.23×`） |

### 5.2 五项代表 Auto 程序单次编译延迟对照（3 次中位数，ABC 5/5 逐字节 0-diff）

| 负载 ID | 输出与 ABC SHA-256（前 8 位） | M8 `debug` (ms) | M8 `release` (ms) | M8 `release` 加速比 | M7 `debug` / `release` (ms) | 相对 M7 变化 (`debug` / `release`) |
|---|---|---:|---:|---:|---:|---:|
| `arith_14` | `280 B` ABC (`7a485e17…`) | `286.830` | `3.876` | **`74.00×`** | `786.073` / `13.420` | **`-63.51%`** / **`-71.12%`** |
| `gcd_loop` | `718 B` ABC (`2888b0bb…`) | `1,034.878` | `8.158` | **`126.85×`** | `1,715.121` / `21.430` | **`-39.66%`** / **`-61.93%`** |
| `fib_iter` | `816 B` ABC (`f16e2c80…`) | `1,142.459` | `8.006` | **`142.70×`** | `1,831.171` / `21.748` | **`-37.61%`** / **`-63.19%`** |
| `record_methods` | `1,028 B` ABC (`5ab533da…`) | `1,500.620` | `10.057` | **`149.21×`** | `2,207.568` / `25.299` | **`-32.02%`** / **`-60.25%`** |
| `error_unresolved` | `ERROR bind.unresolved 0 27..39`（0 ABC） | `223.846` | `2.618` | **`85.50×`** | `670.112` / `12.790` | **`-66.60%`** / **`-79.53%`** |
| **5 负载中位数合计** | **5/5 逐字节 0-diff** | **`4,188.633`** | **`32.715`** | **`128.03×`** | `7,210.045` / `94.687` | **`-41.91%`** / **`-65.45%`** |

- **实测解读**：切入生成式前端（`generated-auto-av@58dfaa8437`）后，单次编译运行期较 M7 手写语法机大幅提速——`debug` 快 **`41.91%`**、`release` 快 **`65.45%`**（`94.687 ms → 32.715 ms`，近 **`2.9×`** 提速），同时保持 `debug` vs `release` **5/5 逐字节 0-diff**；但冷制备时间因生成式表体积扩大增至 `59.504s` / `93.955s`，如实留交后续 Direct-AC 并发/增量准入优化。

### 5.3 M6 C1（`PLAN-1493`）既有 `OVER_BUDGET` 项诚实状态延续表（绝不隐藏、绝不改门槛）

| 工作量 | 预算项 | M6 C1 实测 | 既有/建议门槛 | 诚实状态与优化归属 |
|---|---|---|---|---|
| `W1-LARGE-EMIT` | `debug` 冷建 P50 | `21,237.6 ms`（M8 含 Boot `59.504 s`） | `<= 20,000 ms`（1449 目标） | **`OVER_BUDGET`** · 瓶颈在 `units_admit`，归 AAC / Direct-AC 并行与增量准入优化 |
| `W1-LARGE-EMIT` | 1093 Rust `f0_text` 外部发射增幅（`debug`/`release`） | `+106.49%` / `+107.16%`（C 归档 `+17.7%`/`+13.6%`） | `<= +15.0%`（建议上界） | **`OVER_BUDGET`** · Rust `std` `.a` 每次重验全成员与链接，归 AAC / Bridge 归档缓存 |
| `W2-COMPILE-CACHE` | 独立进程暖命中 P90（`auto`/`auto-plain`） | `593.9` / `586.8 ms`（`<= 2,000 ms` `MET`） | `<= 250 ms`（建议上界） | **`OVER_BUDGET`** · 每进程装载 `3.3 MiB` AV 闭包的 `~570 ms` 固定地板，归常驻/原生前端服务 |
| `W2-COMPILE-CACHE` | 独立进程冷暖 P50 加速比 | `1.33×` / `1.30×` | `>= 5.0×`（建议上界） | **`OVER_BUDGET`** · 同上每进程装载地板，归 Frontend / Perf Lead |
| `W3-GRAPHICS-BATCH` | 冷起 `av-worker` 256 元素批量 P90 | `91.17 ms`（Direct AC `2.31 ms`、A2R `2.07 ms`） | `<= 8.0 ms`（VM 帧预算） | **`OVER_BUDGET`** · 冷进程启动含全编译+启动；生产 UI 须走 `InProcessServiceHost`（`1.15 ms/派发`） |
| `W4-LONG-HOST` | `M5PS/1` 长驻 30 轮 P90 | `167.2 ms/轮`（P50 `112.8 ms`, RSS `+0.00%`, `InProcess` `2.50 ms`） | `<= 150 ms/轮`（建议上界） | **`OVER_BUDGET`** · 取消/迟到复合轮次抬高尾延迟 `+17.2 ms`，归 Host / Perf Lead |

---

## 6. 最终候选清单与 M8.5-A 迁移冻结清单（`$P/m8-c2/`）

| 产物文件 | Schema 与校验状态 | SHA-256（实跑采集） | 核心内容 |
|---|---|---|---|
| `$P/m8-c2/candidate-manifest.json` | **`m8.candidate-manifest/1`** · `m8_isolation_audit.py --validate-manifest` **PASS (0 violations)** | `a5410c49fc8d3e0223430e2eefac53607a44d6e8bae2b06e3c301be948c86462` | 净仓 5 组件摘要（`aac` 78 / `aav` 7 / `aa2r` 5 / `auto_parser_auto` 10 / `generated_frontend` 5）、12 项允许 M6 服务、5 类退役隔离 `count=0`、跨轨缓存隔离、`candidate_digest = 1613ac7fa886e83c…` |
| `$P/m8-c2/m85-migration-freeze-manifest.json` | **`m8.m85-migration-freeze/1`** · `validate_m85_freeze_manifest` **PASS (0 violations)** | `d334abe2a796049548cf4468fb5d40eca1934fda84c14dd029bc75393100fd4c` | 10 仓冻结提交与锁、RACE 基线 vs AACE 净仓对照、5/5 盘上手写源码守恒、Batch 1–3 全部收据摘要、M7 vs M8 性能与 M6 C1 `OVER_BUDGET`、三路恢复摘要、M8.5-A..E 五站判据与 M8 后 89 行交接 |
| `$P/m8-c2/perf-debug-vs-release.json` | `m8.c2-perf-debug-vs-release/1` · **ALL PASSED** | `8db1fbd58ee3cb89b2166e4e3f2f10c1ce5e682c0c7e54f9dc4244388ec8cc57` | Spark ARM64 `debug` vs `release` 冷暖制备、`spark_gen1` 5/5、5 负载 0-diff 延迟对照与 M7/M6 C1 对比 |
| `$P/m8-c2/c2-joint-signoff-report.json` | `m8.c2-joint-signoff-report/1` · **ALL PASSED** | `62d73521e3a95be7…`（随最终实跑更新） | 10/10 M8 & M7 快速门禁（`8.191s`）、`symlinks_in_out_dir = 0`、5/5 盘上手写完好与全套摘要 |

---

## 7. M8.5-A..E 五站交接判据与诚实边界（绝不越界、绝不代签）

### 7.1 M8.5 五站推进红线（[平台分工 §M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)）

| 站次 | 目标平台与主责仓 | 进站门槛与核心动作 | 放行下一站条件 |
|---|---|---|---|
| **M8.5-A** | Spark Linux ARM64 · `auto-lang` | 接收本清单与 `m85-migration-freeze-manifest.json`，在相同输入/预算下显式双轨对比 RACE 与 AACE 全矩阵（AV / AC Native / A2R / CLI / SDK / IDE / 宿主 / 应用），严验跨轨缓存与句柄零串扰 | 冻结 Spark ARM64 双轨已验候选、差额表与 ARM64 应用包，交 M8.5-B |
| **M8.5-B** | Aunix ARM64 KVM/QEMU · `auto-os` | KVM/QEMU 冷启，核包、动态库、真实 Wayland/COSMIC 应用、服务断连重连、持久化、更新与恢复，逐项复核既有 AV 排除 | A、B 同过，冻结可从 Git 实际领取的跨仓候选与复建说明，集中交 Windows |
| **M8.5-C** | Windows x64（MSVC / Win64）· `auto-lang` + `auto-ui` | 保留 RACE 默认并显式双轨运行 AACE：核 MSVC/PE/COFF/DLL/Win64、原生三代与恢复、SDK/插件/IDE/真实桌面/安装回退、`session_restore.rs:476`（OS error 32）及 M4–M8 全部 Windows 项 | 通过后交付同版 Linux AMD64 目标制备清单与应用组合，交 M8.5-D |
| **M8.5-D** | VMware Aunix x64（SysV AMD64 / Wayland）· `auto-os` | 核同源 AMD64 客户端、ELF、动态加载器、SysV ABI、已登录 Wayland 真交互、系统服务、首发应用、升级保数据、失效与回退 | 交付同版实测与差额，A–D 四站全过方可进入 M8.5-E |
| **M8.5-E** | 全四平台联合切换 · 各产品负责人 | 对齐版本与三路恢复，批准后切换默认实现 `RACE → AACE`（核销 `auto-man --ace-impl` 与 `CS-34`..`CS-37`），验证回退后再**物理删除**日常构建与源码中的旧 RACE 主体、`ace-frontend-autoparser`、Rust `project.rs` 与 5 份手写语法源码（闭环 `Parser-022` T-06），干净重建复测 | 恢复 ACE/AC/AV/A2R 产品命名，保留恢复材料与白名单原生服务，放行 **M9** |

### 7.2 明确留交 M8.5 / M8 后的诚实边界

1. **M3.5 非首发 24 入口 `89` 行（归 `auto-os` M8 后另行分批规划）**：按 2026-12-22 裁定，原表 89 行（失败 `6`、阻塞 `1`、未验 `82`，见 `auto-os/docs/plans/DEBTS.md#os105-after-m8`）不作 M3、M3.5 或 M8 退出门槛，在 M8 完成后由 `auto-os` 用新工具链另行分批规划与验证。
2. **`auto-ui` `ui290_v01` 断言对齐（归 M8.5）**：`m4_aace_checked_events.rs:206` 命中 `PLAN-1482` 前移拒控（`source.session.checked-failed: producer-manifest-refused`），已在 `PLAN-1511`/`1512` 精确核验登记，待 `auto-ui` `spark-desktop-parity` 合并后在 M8.5 对齐旧断言。
3. **`SVC-13` `CS-34`..`CS-37` 产品运行钩子（归 M8.5-E）**：已在 `PLAN-1513` 完成 `auto-lang`/`auto-ui`/`auto-man`/`auto-os` 只读行号对账，默认保持 RACE 至 M8.5-E。
4. **`Parser-022` T-05 / T-06 分界**：`PLAN-1516` T-06 同步勾选 `auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md` `[x] T-05`（V-05），诚实保留 `[ ] T-06` 归 **M8.5-E** 物理删码。
5. **ROS2 实板与 M13 IPC**：`p1007_foreign_views` 7/7 与 FFI RAII `6/6/0` 已在净仓 AACE 通过；Humble/实板 `R06-01..12` 与类型化 IPC 仍归各自专项与 M13。

---

## 8. 一键复验命令（供 T-05 独立终审与 M8.5-A 接收）

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1516"
mkdir -p "$P/tmp" "$P/m8-c2"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 全量联合签收复验（10/10 M8/M7 快速门禁 + Spark ARM64 debug vs release 性能对照 + 最终双冻结清单）
python3 -B scripts/m8_c2_joint_signoff.py --all --out "$P/m8-c2"

# 2. 强校验最终候选清单与 PLAN-1515 三路恢复收据
python3 -B scripts/m8_isolation_audit.py --validate-manifest "$P/m8-c2/candidate-manifest.json"
python3 -B scripts/m8_isolation_audit.py --validate-recovery "$HOME/autostack/plan-artifacts/plan-1515/m8-c1/three-path-recovery.json"

# 3. 快速负控与跨文档一致性单测（<= 10.000s，零隐式构建）+ M8 隔离依赖守卫
python3 -B scripts/test_m8_c2_joint_signoff.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation

# 4. 确认盘上 5 份旧手写语法源码零改动
git diff aac/syntax/
```
