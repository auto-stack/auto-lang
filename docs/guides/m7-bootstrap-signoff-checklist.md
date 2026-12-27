# M7 统一自举签收清单与 M8 交接台账（Spark Linux ARM64 · `v0.6-M7`）

[PLAN-1506](../plans/1506-m7-c3-clean-rebuild-perf-dual-manifests-and-m7-signoff.md) · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [M7 统一台账与基线](m7-bootstrap-inventory.md) · [M6 统一服务签收清单](m6-service-signoff-checklist.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) · [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

> **签收声明与平台红线**：本清单是联合 **v0.6-M7（共享生成式前端 + AAC + AAV + AA2R 完整自举）** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上面向 **M8（脱 RACE 净仓与产品全能力候选）** 交付的唯一权威自举签收与交接依据。全期严守产品默认 **RACE**、AACE 显式启用、`aace-dev` 只读保留；所有实测数值均来自本机 Spark Linux ARM64 实跑（[m7_c3_joint_verify.py](../../scripts/m7_c3_joint_verify.py) 产出 `$P/m7-c3/*.json`），**零编造、零代签、零隐藏**。所有具名边界、M8 交接债务与 M8.5 跨端/默认切换/物理清理边界均在 §7 如实列账。

---

## 1. 统一冻结基面（仓库提交、依赖锁与工具链）

| 资产 / 工具链 | 冻结身份 / 实测值 | 核验状态与说明 |
|---|---|---|
| `auto-lang`（M7-C3 签收基面） | `41b63ea1ab693c37a54f607456aabde3edc89c45`（`master` 合入 `PLAN-1496`～`1505` 后基面，专树 `plan-1506-dev`） | 10 份前置实施案均已独立复审归档，本案完成终验与签收 |
| `auto-lang/Cargo.lock` | SHA-256 `5cc066a37f65ab6fbdbeec9fc568a649df8c050a5d3e0a2843f5928a95e9aaaa` | `aace-module-dependencies.py --check` PASS（L01–L04 + M7 `aav/`/`aa2r/` 0 违例） |
| `auto-parser`（只读 `main` 协同基面） | `216385f9746183bf38e6feb41d301dfe882d15ca`（`Parser-022` 纯 Auto 10 模块完整文法编译器与五模块发射器） | 40/40 模块与 Rust `aace_codegen.rs` 逐字节一致；`Parser-022` 已同步 M7 交接记录 |
| 工具链与运行主机 | `rustc 1.100.1 (20ddd0171 2026-11-25)` · `cargo 1.100.1` · `Python 3.12.3` · `ld.lld`（LLD 23.1.5，SHA-256 `d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd`） | `Linux spark-805f 6.11.0-1014-nvidia aarch64` · `CARGO_NET_OFFLINE=true` · `RUSTC_WRAPPER=""` |
| 产品默认与分支边界 | `default_product_impl = "RACE"` · `aace_activation = "explicit-opt-in"` · `aace_dev_readonly = true` | 盘上 4 份手写语法机与 `syntax_frontend.at` 零改动保留供 RACE 参考，物理删码留 **M8.5-E** |

---

## 2. 联合 M7 十一案完整交付台账（`PLAN-1496`～`1506` + `auto-parser@216385f974`）

| 批次 | 计划 | 核心交付与实测结果 | 独立复审 / 落地提交 |
|---|---|---|---|
| **Batch 1 (奠基)** | **PLAN-1496** (`M7-A1`) | 冻结统一语料分母（`47` 文件 / `821` Case / `752` required / `67 AC-SCOPE-PYTHON` / `685` 原生适用）、Spark ARM64 真实摸底（`169 PASS / 40 FAIL / 136 named_gap / 407 adapter_error` 6 项精确归因）、双清单 Schema 与 `aav/`/`aa2r/` 零 RACE 回落守卫（13/13 + 39/39 PASS） | ✅ 已归档（`9d1eb5cce6` / `1de63fc898`） |
| **Batch 1 (奠基)** | **PLAN-1497** (`M7-A2`) | 打通 Spark Linux ARM64 静态 ELF64 三代自编译链（`Gen0 → Gen1 → Gen2 → Gen3`）与 `aac-cert` 父门（6 类篡改反控、0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号） | ✅ 已归档（`5b8d9a0d9d` / `3ba5357a85`） |
| **Batch 1 (奠基)** | **PLAN-1498** (`M7-A3`) | 新建纯 Auto `aav/`（4 文件 4,228 行）核心 ABC 解码与执行器，Direct AC 静态 ELF64（`1,991,000 B`）与 `m7_aav_core_diff` 9/9（39 例）全绿 | ✅ 已归档（`f342b9a8b6` / `0ff237cc31`） |
| **Batch 1 (奠基)** | **PLAN-1499** (`M7-A4`) | 新建纯 Auto `aa2r/`（4 文件 3,162 行）核心受检 HIR 消费与离线 Rust 工程发射器，静态 ELF64（`2,456,864 B`）与 `m7_aa2r_core_diff` 14/14 全绿 | ✅ 已归档（`2bf8229e86` / `69767a8927`） |
| **Batch 2 (全能力)** | **PLAN-1500** (`M7-B1`) + **`auto-parser@216385f974`** | 交付 10 模块纯 Auto 文法编译器与五模块发射器（7,033 行，8 配置 + 4 Overlay 共 40/40 与 Rust 逐字节一致），将 `semantic_modules()` 切换为生成式默认（`generated-auto-av`）并严格隔离 4 份手写语法文件，关闭 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF` 与 `age-h0` 诊断差额 | ✅ 已归档（`4cdff0a4d1` / `72abdcaee8` + `auto-parser@216385f974`） |
| **Batch 2 (全能力)** | **PLAN-1501** (`M7-B2`) | 清零全部 6 项 Spark 桥/Worker 车道（`adapter_error` `407 → 0`），关闭 `D-1375-02`（`fmod`/`fmodf`），Gen1 全量 CL 推升至 **`635 PASS / 31 FAIL / 86 named_gap (67 Python + 19 non-Python) / 0 adapter_error`**（0 误接受、1338 21/21、AMP 57/57 全绿），诚实登记 42 条边界与 `D-M7-B2-01..05` 8 条债务 | ✅ 已归档（`87187dbd61` / `fdae6f76f8` / `ecca812cbd`） |
| **Batch 2 (全能力)** | **PLAN-1502** (`M7-B3`) | 纯 Auto `aav/` 扩至 7 文件 7,662 行（IEEE-754 浮点 + 纯 Auto `fmod`、全域 `u64`、闭包、`try/catch/finally`、全局、AGE 多实例受检事件与 AAC CTE `cte.foreign-forbidden` 零外调接管），`m7_aav_core_diff` 9/9 + `m7_aav_full_diff` 9/9 全绿 | ✅ 已归档（`e124aedafc` / `8f121a9b08`） |
| **Batch 2 (全能力)** | **PLAN-1503** (`M7-B4`) | 纯 Auto `aa2r/` 扩至 5 文件 6,090 行（宽整数/浮点、闭包、借用切片、异常、全局、hosted `platform.*`、M6 FFI RAII `created=6/drops=6/live=0` 与 AGE 多实例），首次完成自身 16 文件离线 Rust 自译与 `gen1==gen2` 逐字节固定点 | ✅ 已归档（`6ac109b3c0` / `e2b797c5fc`） |
| **Batch 3 (自举与签收)** | **PLAN-1504** (`M7-C1`) | **路径一认证**：Spark ARM64 `Gen2 == Gen3` 0 字节差 Compiler（`12,983,416 B`）与 Boot（`1,279,696 B`，`MN-LANG-EXIT=1713488671`），821/821 三代全量 CL 逐行 0 差异，三代纯 Auto 生成器 5/5 & 40/40 逐字节一致 + 1B 篡改检出，AMP 57/57+26/26、1338 21/21 与 `aac-cert` 8 类篡改反控全绿 | ✅ 已归档（`7c08e58ef4` / `9b487a5b60`） |
| **Batch 3 (自举与签收)** | **PLAN-1505** (`M7-C2`) | **路径二认证**：纯 Auto `aa2r/`（5 文件 6,726 行，静态 ELF64 `3,391,640 B`）转译四组件全闭包 **120 文件**（0 外依、0 RACE、0 手改 `.rs`），最小 `PATH` 零 Auto 种子 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`（`53.72s`）重建并通过四向自证 | ✅ 已归档（`80bc122270` / `a5f1b4ea85`） |
| **Batch 3 (自举与签收)** | **PLAN-1506** (`M7-C3`) | **本案联合终验与签收**：无手写语法机 80 文件干净重建（48/48 PASS）、Spark ARM64 `debug` vs `release` 实测对照、最终 `verified` 双清单、统一 M7 签收文档与路线同步、里程碑回归与本地打标 `v0.6-M7` | 本案交付（`plan-1506-dev`） |

---

## 3. 两条独立自举与恢复路径并列对照

| 维度 | **路径一：原生三代物理固定点**（`PLAN-1497` / `1500` / `1501` / `1504`） | **路径二：AA2R 无 Auto 种子离线 Rust 恢复**（`PLAN-1498` / `1499` / `1502` / `1503` / `1505`） |
|---|---|---|
| **证明目标** | 证明 `Gen0 → Gen1 → Gen2 → Gen3` 原生静态 ELF64 编译器、Boot、纯 Auto 生成器与生成式前端均收敛至 0 字节物理固定点 | 证明在**完全剥离全部 Auto 二进制与手写 RACE** 的隔离环境中，仅靠 `rustc`/`cargo` 与 AA2R 生成快照即可离线恢复全部四组件 |
| **核心纯 Auto 资产** | `aac/` + 5 模块生成式前端 + `auto-parser@216385f974`（10 文件 7,033 行） | `aa2r/`（5 文件 6,726 行，静态 ELF64 **`3,391,640 B`**，0 禁用符号）+ `aav/`（7 文件 7,662 行）+ `auto-parser-auto` + `aac/` |
| **固定点 / 恢复核心指标** | `Gen2 == Gen3` Compiler **`12,983,416 B`**（`1b4879b0777cdc67…`）**0 字节差**；Boot **`1,279,696 B`**（`a242917c29c2ce28…`，退出码 **`1713488671`**）**0 字节差**；`s.abc` 0 字节差 | 转译四组件共 **`120` 文件**（`aa2r` 16 + `aav` 14 + `auto-parser-auto` 18 + `aac` 72），`Cargo.lock` SHA-256 **`e37fb7ea8a1e3fcae87fe456e9c6291f18a04569f9986a7c3712df3c2e7bdc2a`**（`0` 外依、`0` RACE、`0` 手改 `.rs`）；最小 `PATH` 离线冷建 **`53.72s`** |
| **跨代 / 跨路径一致性** | **821/821** 三代全量 CL 逐行 0 差异（**`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`**）；三代隔离纯 Auto 生成器重生成 **5/5** `aac` & **40/40** 多配置逐字节一致（`ace-core+a2x-rust+rustc-isolated-per-gen`） | 四向自证全通：① `autoparser_recovered` 发射 **5/5** `aac` 前端与路径一及锁件 **逐字节一致**；② `aa2r_recovered` 重自译 **120/120** `gen1==gen2` 逐字节一致；③ `aac_recovered` 报 `generated-auto-av` 并编译 `gcd` 产 **`788 B`** ABC 逐字节一致；④ `aav_recovered` `gcd`(70)/闭包(42)/AGE(`3/5`)/CTE(`cte.foreign-forbidden`, `EXTERNAL_CALLS=0`) 100% 等价 |
| **门禁与反控证据** | AMP **57/57** + **26/26**、1338 内存安全 **21/21**、CS 3×`146/146`、`aac-cert` **8 类**篡改反控（6 ELF64 + 2 前端/生成器，含 1B 篡改检出） | 5/5 零隐式构建恢复日测 + 空目录 fail-closed + `m7_aa2r_core_diff` **14/14** + `m7_aa2r_full_diff` **10/10** + `ace-spark-a2r` PASS |

---

## 4. 无手写语法机干净重建实证（`$P/m7-c3/clean-rebuild-receipt.json`）

通过 `scripts/m7_c3_joint_verify.py --clean-rebuild --out "$P/m7-c3"` 在独立隔离目录 `$P/m7-c3/clean-closure/` 构造零手写语法机默认 AACE 闭包，随后在全新干净目录 `$P/m7-c3/clean-run/` 从零重建并重放全量端到端与故障恢复套件：

- **隔离零手写闭包审计**：总计 **`80` 份 `.at` 源码 / `98,361` 行 / `4,512,008` B**（聚合 SHA-256 `d511b6202aa895213159b7891e0340d0ff8052a4d53c76deba8805e52db8eccd`，`symlinks_count = 0`）：
  - `generated-frontend`（5 文件 22,589 行）+ `aac/semantics`（32 文件 29,175 行，含 `aace_generated_frontend.at` 作为 `semantic_frontend.at` 声明 `generated-auto-av`）+ `aac/hir`（6 文件 12,673 行）+ `aac/mir`（4 文件 4,535 行）+ `aac/support`（7 文件 5,079 行）+ `aac/source`（2 文件 1,005 行）+ `aac/host`（1 文件 60 行）+ `driver`（1 文件 1,824 行）+ `aav`（7 文件 7,662 行）+ `aa2r`（5 文件 6,726 行）+ `auto-parser-auto`（10 文件 7,033 行）。
  - **物理缺席实证**：全部 5 份旧手写文件（`syntax_program.at`、`syntax_lexer.at`、`syntax_parse.at`、`syntax_grammar_data.at`、`syntax_frontend.at`）在隔离闭包内出现 **`0`** 次；全树 `use app.syntax_*` 导入数为 **`0`**。
  - **主仓源码完好保留（RACE 参考直到 M8.5-E）**：`aac/syntax/syntax_program.at`（`73dcd191…`）、`syntax_lexer.at`（`1b34ab83…`）、`syntax_parse.at`（`fc08f468…`）、`syntax_grammar_data.at`（`50aba80e…`）及 `syntax_frontend.at`（`e7702ba0…`）在仓库盘上 5/5 字节零改动保留。

| 干净重建阶段 / 套件 | 产物尺寸与 SHA-256（前 16 位） | 结果与计数 | 墙钟 (s) | 端到端与故障恢复实证 |
|---|---|---|---:|---|
| `prepare_plan022_generator`（隔离 `auto-parser` 副本） | `auto-parser-auto-native` · `7,160,608 B` (`3e87de42ab4c4948…`) | **BUILD OK** | `166.173` | 隔离工作区构建，保持 `auto-parser/Cargo.lock` 零改动 |
| `prepare_m7_frontend_closures` | `semantic-default.bin` · `17,996,144 B` (`3b12a64801901e86…`) | **BUILD OK** | `177.314` | `manifest.json` (`19428a6b412042f2…`)，强制 `assert_strict_handwritten_isolation` |
| `m7_generated_frontend_default` | — | **6/6 PASS** | `74.564` | 含 `v03` 缺件/篡改/错版本/手写顶替 fail-closed 与 `v06` `generated-auto-av` 端到端编译 |
| `prepare_m7_aav` | `aav`（静态 ELF64）· `2,437,712 B` (`37690b92317b42cb…`) | **BUILD OK** | `43.429` | Direct AC → Cranelift → LLD 零 CRT 静态链接 |
| `m7_aav_core_diff` + `m7_aav_full_diff` | — | **9/9 + 9/9 PASS** | `66.199 + 3.277` | 含 AGE 异常原子回滚与 CTE `cte.foreign-forbidden`（`EXTERNAL_CALLS=0`） |
| `prepare_m7_aa2r` | `aa2r` `3,391,640 B` (`d21695b459d38859…`) / `aa2r-recovered` `1,859,208 B` (`0c94c94980e389db…`) | **BUILD OK** | `102.394` | 静态 ELF64 自译 16 文件离线 Rust 固定点 |
| `m7_aa2r_core_diff` + `m7_aa2r_full_diff` | — | **14/14 + 10/10 PASS** | `46.759 + 15.307` | 含 `AA2R_REJECT:INVALID_FFI_FN` / 坏 HIR 零落盘拒控与 RAII `live=0` |
| **合计（5/5 套件全绿）** | **48/48 PASS · 0 FAIL** | **ALL PASSED** | **`695.867`** | 收据 SHA-256 `ee1fa222505b97bc6faf6695410b96d858b49f7334de6ed64ac8b118fce381a5` |

---

## 5. Spark ARM64 `debug`（Direct AC / Cranelift）vs `release`（AA2R / rustc-LLVM）实测性能对照

以下数据全部来自同机同提交（`auto-lang@41b63ea1ab`，`runtime-dev` 静态归档固定一致）实跑 `scripts/m7_c3_joint_verify.py --perf` 产出的 `$P/m7-c3/perf-debug-vs-release.json`（SHA-256 `1ea1c5c865ee9fbf…`）。两模式共享完全相同的 AAC 源树指纹（BLAKE3 `a38e50171039af4783097a69fbc1cc8965309307cbc4fa2b802385418bbe6b9c`），全部 5 项代表负载的报告与 ABC SHA-256 **100% 逐字节一致**：

### 5.1 制备、可执行体尺寸与 `spark_gen1` 对照

| 指标 | `debug`（Direct AC / Cranelift） | `release`（A2R / rustc-LLVM） | 实测比值 / 诚实结论 |
|---|---:|---:|---|
| 冷制备总耗时（`prepare-gen1 --cold` 含 Boot） | **`38.785 s`** | **`87.105 s`** | **`debug` 冷建快 `2.25×`**（无 rustc/LLVM 阶段，适合高频迭代） |
| 暖缓存命中重开耗时 | **`0.141 s`** | **`0.158 s`** | 两模式均 `< 0.20 s`（达标 `<= 1.0 s`） |
| `aac1053-compile.exe` 尺寸与 SHA-256 | **`14,038,864 B`** (`d8df0650d0227d55…`) | **`10,194,744 B`** (`686e6f0d66a6365b…`) | `debug` 体积为 `release` 的 **`1.377×`**（未做 LLVM 体积优化） |
| `aac1053-gen1.exe`（Boot 静态 ELF64） | **`1,841,104 B`** (`5a3a544ec205ab12…`) | **`1,841,104 B`** (`5a3a544ec205ab12…`) | 逐字节一致（均由 Direct AC Cranelift 发射） |
| `spark_gen1`（`--test-threads=1`，5/5 PASS） | **`22.754 s`** | **`14.524 s`** | **`release` 快 `1.57×`**（含跨模式互验与 Worker 固定开销） |

### 5.2 代表 Auto 程序单次编译延迟对照（每例 3 次实测取中位数，ABC 100% 逐字节等价）

| 负载 ID | 说明与输出规格 | `debug` 中位数 (ms) | `release` 中位数 (ms) | `release` 加速比 | 逐字节对等 |
|---|---|---:|---:|---:|---|
| `arith_14` | 最小标量算术（`280 B` ABC `7a485e17…`） | `786.073` | `13.420` | **`58.57×`** | ✅ 0-diff |
| `gcd_loop` | 欧几里得循环与辅助函数（`718 B` ABC `2888b0bb…`） | `1,715.121` | `21.430` | **`80.03×`** | ✅ 0-diff |
| `fib_iter` | 迭代斐波那契循环（`816 B` ABC `f16e2c80…`） | `1,831.171` | `21.748` | **`84.20×`** | ✅ 0-diff |
| `record_methods` | 具名记录构造/字段更新/辅助调用（`1,028 B` ABC `5ab533da…`） | `2,207.568` | `25.299` | **`87.26×`** | ✅ 0-diff |
| `error_unresolved` | 未绑定负控（`ERROR bind.unresolved 0 27..39`，0 ABC） | `670.112` | `12.790` | **`52.39×`** | ✅ 0-diff |
| **5 负载中位数合计** | — | **`7,210.045`** | **`94.687`** | **`76.15×`** | **5/5 逐字节一致** |

- **工程选型结论**：Spark ARM64 日常修改与快速冷建继续默认 **`debug`**（冷建快 `2.25×`、无 rustc 依赖）；全量 CL（752 行）、三代固定点与长语料吞吐显式选用 **`release`**（编译延迟快 **`52×～87×`**，综合 **`76.15×`**）。三代固定点纯 Direct AC 自举优化留 M8/性能专项持续推进，绝不以 `release` 替代原生固定点指标。
- **原生静态 ELF64 `aav` / `aa2r` 实测尺寸**：`aav` **`2,437,712 B`**（制备 `43.429s`，`m7_aav_full_diff` 9/9 仅 `3.277s`）；`aa2r` **`3,391,640 B`**（制备 `102.394s`，离线恢复 `aa2r-recovered` **`1,859,208 B`**，`m7_aa2r_full_diff` 10/10 仅 `15.307s`）。

---

## 6. 最终宿主/目标双清单（`m7.host-manifest/1` `verified` & `m7.target-manifest/1`）

由 `scripts/m7_c3_joint_verify.py --dual-manifests --out "$P/m7-c3"` 生成并通过 `m7_baseline_audit.validate_dual_manifest_pair` 与 `validate_final_verified_dual_manifests` 零错误校验，同时全部 **5/5** 跨目标混用与篡改负控均被严格拒绝：

| 清单文件 | Schema 与 SHA-256 | 核心冻结声明 |
|---|---|---|
| `$P/m7-c3/host-manifest.json` | **`m7.host-manifest/1`** · SHA-256 `b0af07d9d20849dd0fe02d72d4711519338adabb2d0dc92a0e5b5a013474ce36` | `auto_lang@41b63ea1ab`、`Cargo.lock` `5cc066a37f65…`、`auto_parser@216385f974`、`gen0` (`prepare-gen1` `035789e5…`)、`gen1_debug` (`d8df0650…`)、`gen1_release` (`686e6f0d…`)、**`aa2r_recovery_snapshot.state = "verified"`**（绑定 `PLAN-1505` `80bc122270`/`a5f1b4ea85`、120 文件快照锁 `e37fb7ea8a1e3fca…`、`0` 外依、`0` 手改 `.rs`、`53.72s`） |
| `$P/m7-c3/target-manifest.json` | **`m7.target-manifest/1`** · SHA-256 `75f9f83abddc7778354db74371300254816cd732fbbf7a70c9dc0f1f57005462` | `triple="aarch64-unknown-linux-gnu"`、`elf_machine="EM_AARCH64"`、`abi="AAPCS64"`、`pt_interp="none"`、`static_executable=true`、`ld.lld` `d1501960…`、全部 5 份 `runtime-dev` 静态运行库归档：`collections` (`13,247,022 B`, `2fa26df5…`)、`text` (`9,933,766 B`, `069e8457…`)、`data` (`8,778,542 B`, `ff692ca2…`)、`typed_entry` (`8,587,778 B`, `48a592a1…`)、`sched` (`10,240,778 B`, `3e178936…`) |
| **跨目标混用与篡改负控（5/5 拒绝）** | `cross_target_x86_archive` / `cross_target_win64_abi` / `dynamic_pt_interp` / `cargo_lock_drift` / `unverified_recovery_state` | 任意跨架构归档（`EM_X86_64`）、跨 ABI（`Win64`）、动态 `PT_INTERP`、`Cargo.lock` 漂移或回退 `state="not_yet_generated"` 均立即失败关闭 |

---

## 7. M7 → M8 / M8.5 诚实交接边界与具名债务（绝不隐瞒、绝不代签）

1. **已于 M7 正式关闭的债务**：
   - `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`age-h0` 诊断差额（`PLAN-1500` + `auto-parser@216385f974` 关闭）。
   - `D-1375-02`（Spark ARM64 `fmod`/`fmodf` 运行库链接）与全部 6 项 Spark 桥/Worker `adapter_error`（`407 → 0`，`PLAN-1501` 关闭）。
2. **明确留交 M8（Spark 脱 RACE 净仓与产品全能力候选）的具名边界与债务**：
   - **`67` 条 `AC-SCOPE-PYTHON`**（`PLAN-1164`）：Python 外部服务域外边界，继续按既有具名边界保留，不计入原生静态 ELF 必过分子。
   - **`42` 条已裁定 CL 边界**（`PLAN-1501` / `1504`）：`27` 条编译期诊断码/阶段体系差异（27/27 均已正确编译期拒绝、0 误接受）、`9` 条 `D-1144-01` 动态 `DynValue`、`3` 条冻结 `aac/syntax/` 缺 `while`、`2` 条域外能力（`hir.test.trace.v1` / `gen1.nodes`）、`1` 条 `entry-script-coexists-main` 与 `competing_entries_error` 冲突。
   - **`D-M7-B2-01..05`（`8` 条具名静态 AAC 债务）**：保留登记于 `docs/plans/KNOWN-DEBT-AND-RISKS.md`，由 M8 承接清零。
   - **`aac/hir/core_hir.at` 对 `gx_crypto.at` 单处 `Str == str` 边界**（`PLAN-1504` 诚实披露）：三代纯 Auto 生成器本轮经 `ace-core+a2x-rust+rustc-isolated-per-gen` 逐代隔离重建（且路径二 `PLAN-1505` 已走纯 Auto `aa2r/` 全自译闭环），由 M8 补齐 `core_hir.at` 该处字符串比较以实现 AAC 直编 `auto-parser-auto`。
   - **`gen1_modules()` 全编译器主体前端切换与脱 RACE 净仓**：`semantic_modules()` 已切默认生成式前端并由本案实证零手写干净重建；`tests/aac-gen1/src/lib.rs::gen1_modules()` 的编译器主体彻底切离手写语法机、隔离 Rust `project.rs` / `ace-frontend-autoparser` / 旧生成器并演练三路恢复（上一版 ACE、AA2R 快照、冻结 RACE）归 **M8**。
3. **明确留交 M8.5（跨平台双轨与正式替换）的红线边界**：
   - **Windows x64 / Aunix ARM64 KVM / VMware Aunix x64** 跨端验证与回签；
   - **产品默认实现从 RACE 切换至 AACE**（含 `auto-man` CLI `--ace-impl` 与 `SVC-13` `CS-34..37` 核销）；
   - **物理删除仓库盘上 4 份手写语法机文件（`syntax_{program,lexer,parse,grammar_data}.at`）与 `syntax_frontend.at`**（归 **M8.5-E**，M7/M8 期间严禁删盘源码）。

---

## 8. 一键复验命令（供 T-05 独立复审与 M8 交接）

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1506"
mkdir -p "$P/tmp" "$P/m7-c3"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""

# 1. 全量无手写干净重建 + Debug vs Release 性能实测 + 最终 verified 双清单
python3 -B scripts/m7_c3_joint_verify.py --all --out "$P/m7-c3"

# 2. 快速门禁单测（均 <= 10.000s，零隐式构建）
python3 -B scripts/test_m7_c3_joint_verify.py
python3 -B scripts/test_m7_baseline_audit.py
python3 -B scripts/aace-module-dependencies.py --check
```
