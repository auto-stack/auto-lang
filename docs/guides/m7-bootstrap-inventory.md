# M7 AACE 自举统一台账、Spark CL/CS 基线与双清单合同（Spark Linux ARM64）

[PLAN-1496](../plans/1496-m7-aace-bootstrap-baseline-and-dual-manifests.md) · [**M7 统一自举签收清单 (`v0.6-M7`)**](m7-bootstrap-signoff-checklist.md) · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [M6 统一服务签收清单](m6-service-signoff-checklist.md) · [平台分工与双清单](../design/strategy/v06-m4-m13-platforms.md#m7) · [1143/1375 认证基线](../specs/auto-ac/aac-certification.md)

> **基线声明与诚实边界**：本台账是联合 **v0.6-M7（共享生成式前端 + AAC + AAV + AA2R 完整自举）** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上的单点事实起点，冻结于 `auto-lang@0546e27070620bd1666ce4854d1b07bcd01dc9fb`、`Cargo.lock` SHA-256 `bc95528dd5016c3ac8e8f6f448b34fdd688511bf1d9de48a4f1932917b22e784` 与只读 `auto-parser@1f0973b43a43837f3229ef71b751ac5a1a14ff1c`。所有 CL/CS 与双清单数字均为本机 Spark ARM64 实测产出，**绝不以 Windows `PLAN-1375` 数据冒充 Spark 基线**。产品默认保持 **RACE**、AACE 显式启用、`aace-dev` 只读保留。

---

## 1. 冻结 M7 统一语料分母（`m7.bootstrap-corpus/1`）

通过 `scripts/m7_baseline_audit.py --freeze-corpus` 静态扫描并与 Rust `auto_test_cases::ac_gen1::tests::gen1_cl_corpus_freeze`（`cl-corpus-manifest.json`）逐项交叉验证一致：

### 1.1 语言共享语料（`crates/auto-lang/test/cases/language.suite.ad`）

| 指标 | 冻结实测值 | 核验来源 / 说明 |
|---|---:|---|
| `language.suite.ad` SHA-256 | `939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc` | 与 `gen1_cl_corpus_freeze` 逐字节一致 |
| 47 份 `.case.ad` 聚合 SHA-256 | `f72b34985066658b4145c6bf097730d9b2f84882ec84feb266790e84dfcdcd6c` | `50,519` 行 / `937,534` B |
| 语料文件数 | **`47`** | 全部 47 份 `.case.ad` 盘上存在，0 缺失 |
| Case 总数 | **`821`** | 0 重复 Case ID |
| 声明检查总数（`declared_checks`） | **`3104`** | `2,875` `Probe` + `229` `VM` |
| CL 总行数（`rows_total`） | **`821`** | `752 required + 69 no_paired_av_check + 0 declared_skip` |
| CL 必验分母（`required`） | **`752`** | 对应 `ac-av/language-source-run-v1` 配对行 |
| `AC-SCOPE-PYTHON` 具名边界（`PLAN-1164`） | **`67`** | 保留具名边界，不计入原生静态 ELF 必过分子 |
| 原生静态 ELF 适用分母（`native_elf_applicable`） | **`685`** | `752 - 67 = 685`（`M7-B2` 须清零的目标集合） |
| 语料自带排除（`no_paired_av_check`） | **`69`** | 无配对 AV 源探针检查；`declared_skip = 0` |

**3,104 项声明检查按配方分布**：`ac-av/language-source-run-v1` = `752`、`ac-av/collections-source-run-v1` = `1`、`ac/mir-native-language-v1` = `628`、`ac/mir-native-scalar-v1` = `125`、`ac-a2r/hir-language-run-v1` = `670`、`ac-a2py/hir-language-run-v1` = `599`、`ac-a2py/hir-stdlib-run-v1` = `71`、`ac-aac-gen1/native-run-v1` = `29`、`vm` = `229`。

### 1.2 内存安全（1338）、AMP 编译期与 AGE 受检事件冻结语料

| 语料集合 | 关键资产路径 | 精确计数 | 聚合 / 文件 SHA-256（前 16 位） |
|---|---|---|---:|
| **1338 内存安全** | `crates/av/tests/cases/plan1338_memory_safety.rs`（8 例 / 570 行）、`crates/native/tests/cases/plan1338_memory_safety.rs`（7 例 / 544 行）、`crates/auto-lang-ace-host/tests/m6_inprocess_service.rs`（6 例 / 1,688 行） | `3` 文件 · **`21`** `#[test]` · `2,802` 行 | `04327080785e5c54`（`602f63ad` / `165f4f31` / `4646d129`） |
| **AMP 编译期样本** | `crates/auto-lang/test/cases/ac-cte/`（`ac-cte.suite.ad` + 12 `.case.ad` + 4 `.atomdata`）、`crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad`（26 Case / 104 检查 / 1,387 行）、`crates/source-cte/src/tests.rs`（36 `#[test]` / 2,254 行） | `17` `ac-cte` 文件 + `26` 语言 CT Case + `36` `source-cte` 单测 | `74b119d45671fc9f`（`ac-cte.suite.ad`: `531b71ab`, `eval-macros`: `f55af4a2`, `source-cte`: `6f29d47a`） |
| **AGE 受检事件样本** | `tests/aac-syntax/tests/m4/checked_events.rs`（12 `#[test]` / 1,201 行）、`tests/aac-syntax/examples/m4-checked-events/samples/`（`age-counter.json` + `age-counter/main.at` + `component-selectday.json` + `component-selectday/main.at`） | `12` 受检事件测试 + `4` 样本文件 | `58acc0abc333ee90`（`checked_events.rs`: `11e7caeb`） |

---

## 2. Spark Linux ARM64 Gen1 实测 CL/CS 基线与 `M7-B2` 待清工作清单

### 2.1 真实 Spark ARM64 实测 vs Windows `PLAN-1375` 历史对照

> 以下 Spark 数据来自 `m7_baseline_audit.py --all --out "$P/run"` 在 Spark Linux ARM64 上对已制备 `gen1-release` 实跑 `auto_test_cases::ac_gen1::tests::gen1_cl_matrix_replay`（全量 `821` 行、`reused_rows = 0`、`wall = 1,492.178s`），严格满足分桶守恒 **`169 + 40 + 136 + 407 = 752`** 与 **`752 + 69 = 821`**。Windows `PLAN-1375` 列仅作历史参考，绝不混用。

| 分桶指标 | **Spark ARM64 实测（Gen1 `release` · `0546e27070`）** | Windows x64 历史参考（`PLAN-1375` · `9dc0f8c675`） | Spark − Windows 差额 | 守恒 / 说明 |
|---|---:|---:|---:|---|
| 总行数（`rows_total`） | **`821`** | `821` | `0` | 同一 `language.suite.ad`（`939069704eed…`） |
| 必验分母（`required`） | **`752`** | `752` | `0` | `PASS + FAIL + named_gap + adapter_error` |
| **`PASS`** | **`169`** | `553` | `-384` | 纯标量运行 + 编译期诊断已过 |
| **`FAIL`** | **`40`** | `50` | `-10` | 10 条 Windows 运行期 FAIL 目前被 Spark 桥 `adapter_error` 挡在前面 |
| **`named_gap`**（总计） | **`136`** | `149` | `-13` | `67 AC-SCOPE-PYTHON + 69 non-Python` |
| 　其中 `AC-SCOPE-PYTHON` | **`67`** | `67` | `0` | 沿 `PLAN-1164` 保持具名边界 |
| 　其中非 Python `named_gap` | **`69`** | `82` | `-13` | 含编译期 `type.unresolved` / `bind.unresolved` / `hir.*` |
| **`adapter_error`** | **`407`** | `0` | **`+407`** | **Spark ARM64 真实桥/Worker 缺口（6 类精确归因见 §2.2）** |
| `no_paired_av_check` | **`69`** | `69` | `0` | 语料自带排除 |
| `declared_skip` | **`0`** | `0` | `0` | 无声明跳过 |

- **Spark 实测产物摘要**：`gen1-cl-receipt.json`（SHA-256 随每次实跑记录于 `$P/run/spark-cl-baseline.json`）、`gen1-cl-rows.jsonl`（821 行全量账本，0 重复行，`corpus_freeze_cross_check` 三项全 `true`）。
- **CS（Compiler Subject `S`）Spark ARM64 实测起点**：
  - `prepare-gen1 --mode debug`（`direct-ac` / `cranelift`）：`aac1053-compile.exe` `13,376,280 B`（SHA-256 `08926f7037f314b09e0a67a764d578761730fc172452ddf45648e9a6b9ea6a32`）
  - `prepare-gen1 --mode release`（`a2r` / `rustc-llvm`）：`aac1053-compile.exe` `10,128,040 B`（SHA-256 `0177f42288f9a4faf466c15cbbbe53acf8016a2e2bb65bfb9a07070e837c8754`）
  - 两者共享同一完整 AAC 源树指纹（BLAKE3 `86b844fc5727a59e1dd8a4a1f652fe0234466edfa7b5e66c726cf85f2523762e`）。`Gen1 → Gen2 → Gen3` 静态 ELF64 三代物理固定点与 `aac-cert emit-cs`/`evaluate` 由并行 **`PLAN-1497`** 承接。

### 2.2 `M7-B2` 必须优先解除的 6 类 Spark `adapter_error`（共 `407` 行）

| 归因桶 | 行数 | 精确代码定位与实测报错 | 责任切片与修复动作 |
|---|---:|---|---|
| `spark.bridge.unsupported-native-collections` | **`163`** | `crates/aac-bridge/src/protocol.rs:80` `Domains::spark(Mode::NativeCollections)` 返回 `None` → `unsupported Spark service NativeCollections` | **`M7-B2` 前置（Spark Bridge）**：开放 `Mode::NativeCollections` 静态 ELF64 ARM64 链接与 `libace_collections_runtime.a` 接线 |
| `spark.bridge.unsupported-native-hosted-collections` | **`139`** | `crates/aac-bridge/src/protocol.rs:80` `Domains::spark(Mode::NativeHostedCollections)` 返回 `None` → `unsupported Spark service NativeHostedCollections` | **`M7-B2` 前置（Spark Bridge）**：开放 `Mode::NativeHostedCollections` 与 `console.stdout`/`stderr` 宿主桥接 |
| `spark.bridge.arm64-probe-i32-bool-only` | **`64`** | `gen1.bridge` → `mn.unsupported.scalar: "ARM64 probe requires pure i32/bool code, () -> i32 and a nonzero nonce"`（拦截所有 `i8`/`u8`/`u32`/`i64`/`f32`/`f64`，含全部 5 行 `float-boundaries.case.ad` 及 `D-1375-02` `fmod`） | **`M7-B2`（Direct-AC ARM64 标量/浮点降层）**：解除 `i32/bool` 探针限制，放开全宽度整数与浮点指令，并补齐 **`D-1375-02`** `fmod`/`fmodf` 运行库链接 |
| `spark.worker.single-file-only` | **`30`** | `tests/aac-gen1/src/bin/gen1-worker.rs:725` `if SPARK && project.is_some()` → `gen1.scope.project: Spark accepts one source file` | **`M7-B2`（Spark Gen1 Worker）**：开放多文件工程编译模式（`AAC1047_PROJECT` / `AAC1047_SYS_TARGET=Linux`） |
| `spark.worker.scalar-trap-channel` | **`6`** | `tests/aac-gen1/src/bin/gen1-worker.rs:658` `spark_exit()` 直接返回 `Err(("gen1.trap", label))`（未填充 `scalar_trap` 观测证据；覆盖 `overflow-traps` 5 行 + `literals-conversions` 1 行） | **`M7-B2`（Spark Gen1 Worker）**：将 `MN-LANG-TRAP` 映射为结构化 `evidence.scalar_trap.native_reason` 供 `ac_gen1` 判官消费 |
| `spark.foreign.provider` | **`5`** | `imports-callbacks.case.ad` 5 行 `av.parity.1093.*`：`load_provider_for_native` 按 Windows `provider.closure.json` 查找而 Spark `ace-linux-foreign-prep` 产出 `*.descriptor.json`（M6 `p1472_gen1_foreign_exec_{debug,release}` 已在 Spark 上实证 1093 **9/9 PASS**） | **`M7-B2`（CL 外部适配器对齐）**：令 `ac_gen1` 消费 M6 已验 `ace-linux-foreign-prep` + `m6.foreign-approval/1` 目录格式 |

### 2.3 Spark 实测 `40` 条 `FAIL` 与 `69` 条非 Python `named_gap`（`M7-B2` 语言语义清零清单）

1. **`40` 条 `FAIL`（全部发生在编译期诊断/类型检查阶段：`typecheck` 28、`resolve` 8、`hir` 2、`mir` 1、`parse` 1）**：
   - `array-slice.case.ad`：**`9`**（切片类型/越界/逃逸未实现，`type.unresolved` / `source.undefined`）
   - `array-type-syntax.case.ad`：**`8`**（`[]T` 与定长数组长度/移动检查，`type.unresolved`）
   - `syntax-bindings.case.ad`：**`8`**（基础诊断码与阶段与 AV 判官未对齐：`bind.unresolved` vs `source.undefined`、`type.operator` vs `source.type-mismatch`、`mir.base-profile` vs `lower`）
   - `objects-null.case.ad`：**`7`**（动态对象键/值与 `nil` 语义）
   - `source-change.case.ad`：**`3`**（作用域与类型推断诊断码未对齐）
   - 单条文件各 `1`（共 `5`）：`evaluation-macros.case.ad`（`cte.capability/denied`）、`expressions.case.ad`、`literals-conversions.case.ad`、`named-arguments.case.ad`、`tasks-actors.case.ad`（`verify.closure-borrow-escape`）。
   - *注*：一旦 §2.2 的 `407` 条 Spark `adapter_error` 解除，预计 Windows 1375 实测中剩余的 `~10` 条运行期 FAIL（含 `overflow-traps` 6、`float-boundaries` 1、`borrows-moves` 1、`references-closures` 1、`array-type-syntax` 1）以及 `D-1375-02`（`fmod`/`fmodf` 2 条）将在 Spark 显露并同批归入 `M7-B2` 清零。
2. **`136` 条 `named_gap` = `67` `AC-SCOPE-PYTHON`（`PLAN-1164` 保留） + `69` 非 Python 具名缺口**：
   - 按码分布：`type.unresolved` (`28`)、`bind.unresolved` (`10`)、`hir.reference` (`8`)、`hir.unsupported` (`4`)、`resource.semantic` (`3`)、`source.syntax` (`3`)、`type.operator` (`2`)，以及 11 个单条族（`aac.pending-work/1`、`hir.owner`、`hir.type`、`source.array-lit-empty`、`source.cte.in-name`、`source.module-duplicate-declaration`、`source.undefined`、`type.member`、`type.return`、`type.value`、`verify.immutable-write` 各 `1`）。
   - 按文件热点：`objects-null` (`19`)、`array-type-syntax` (`13`)、`json-csv` (`9`)、`array-slice` (`4`)、`references-closures` (`4`)、`catch-finally` (`3`)、其余 10 文件各 `1–2`。
3. **前端与主线保留债务归口**：
   - **`D-1375-02`（`fmod`/`fmodf`）** → **`M7-B2`**（解除 Spark ARM64 浮点限制并接入 `fmod`/`fmodf` 运行库支持）。
   - **`D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`age-h0` 诊断差额** → **`M7-B1`**（对接 `Parser-022` 纯 Auto 语法源直读与五模块发射并设为 AACE 默认前端）。

---

## 3. AACE 模块拓扑、手写语法机待隔离清单与零 RACE 回落守卫

### 3.1 `aac/`、`aav/`、`aa2r/` 与 `auto-parser-auto` 冻结盘点

| 目录 / 资产 | 角色与归属 | `.at` 文件数 | 总行数 | 总字节数 | 聚合 SHA-256（前 16 位） | 状态 |
|---|---|---:|---:|---:|---:|---|
| `aac/`（总计） | AAC 原生编译器主体（含共享语义/HIR/MIR） | **`83`** | **`66,923`** | `3,299,253` | `02b1781169ce6b6e` | M7 演进与三代固定点主体 |
| 　`aac/semantics/` | 绑定/类型/实例/CT/域/脱糖 | `32` | `26,592` | `1,280,087` | — | 共享语义主体 |
| 　`aac/hir/` | Core HIR / 受检事件 / 原子表 | `6` | `12,649` | `678,240` | — | AAC + AA2R 消费基面 |
| 　`aac/syntax/` | 语法机（含下表 4 份待隔离手写文件） | `11` | `11,104` | `673,831` | — | **`M7-B1` 切生成式前端并隔离 4 文件** |
| 　`aac/support/` | 分页页表 / 编解码 / 摘要 / 索引 | `7` | `5,079` | `163,496` | — | 共享支撑库 |
| 　`aac/mir/` | MIR IR / 降层 / 校验 / ABC 编码 | `4` | `4,535` | `219,267` | — | AAC + AAV 共享 ABC 基面 |
| 　`aac/driver/` | 驱动 / 包装配 / 查询 / 长驻会话 | `6` | `2,171` | `88,134` | — | 共享驱动层 |
| 　`aac/source/` | Source AST / 位置 / 诊断响应 | `5` | `2,011` | `87,155` | — | 共享源模型 |
| 　`aac/host/` | Bridge 客户端 / CT 域入口 / 宿主壳 | `10` | `1,855` | `64,514` | — | 消费 M6 宿主服务 |
| 　`aac/store/` | 存储 / 前端缓存 | `2` | `927` | `44,529` | — | 增量与缓存层 |
| **`aav/`** | 纯 Auto 字节码执行器（`M7-A3 / PLAN-1498`） | **`0`** | **`0`** | `0` | `e3b0c44298fc1c14` | 已纳 `aace-module-dependencies.py` 守卫 |
| **`aa2r/`** | 纯 Auto Rust 转译器（`M7-A4 / PLAN-1499`） | **`0`** | **`0`** | `0` | `e3b0c44298fc1c14` | 已纳 `aace-module-dependencies.py` 守卫 |
| **`auto-parser/bootstrap/auto-parser-auto/`** | 只读纯 Auto 生成器原型（`auto-parser@1f0973b4`） | **`3`**（含同级 `stage-a-auto-bundle.at` 共 `4`） | **`2,379`**（含 bundle 共 `2,449`） | `90,533`（含 bundle `93,173`） | `9ea73e98868ea007` | 只读基线：`auto_parser_auto.at` (1,072行)、`direct_reader.at` (297行)、`overlay_reader.at` (1,010行) |

### 3.2 已由 `PLAN-1500` 隔离的 4 份手写语法机文件（`M7-B1` ✅ 已从 AACE 默认闭包隔离、`M7-C3` 从 `gen1` 闭包移除，盘上源码保留供 RACE 对照）

| 文件路径 | 行数 | 字节数 | SHA-256 |
|---|---:|---:|---|
| `aac/syntax/syntax_program.at` | `1,849` | `53,369` | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` |
| `aac/syntax/syntax_lexer.at` | `901` | `27,295` | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` |
| `aac/syntax/syntax_parse.at` | `2,944` | `107,278` | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` |
| `aac/syntax/syntax_grammar_data.at` | `2,775` | `390,518` | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` |
| **合计（`PLAN-1497` 校准后现行盘上，零改动保留供 RACE）** | **`8,469`** | **`578,460`** | 已通过 `m4_profiles::assert_strict_handwritten_isolation` 与 `semantic_modules()` 严格隔离 |

### 3.3 零 RACE 回落静态守卫规则（`scripts/aace-module-dependencies.py`）

- 完整保留既有 **L01–L04** 依赖分层规则、Profile Identity 单元单向检查与 37 项调用点台账检查（当前 `84` 仓内包、`6` 根、`0` 违例）。
- 新增 **`m7_roots`** 守卫（`check_m7_roots`）：自动巡检 `aav/` 与 `aa2r/` 全部 `.at` 源码（经词法去注释与去字符串字面量，避免误报），**禁止任何对 Rust RACE 主体入口的反向回落引用**：
  - `race-parser`：`ace_core::source::parser` / `ace_source_parser` / `auto_lang_core::parser`
  - `race-a2x-rust`：`ace_a2x_rust` / `ace-a2x-rust` / `ace_a2x_rust_*`
  - `race-av-run`：`ace_av::run` / `ace_av::eval` / `ace_av::interpret` / `ace_av_run_*`
  - `race-fallback-use`：`use race` / `use ace_core` / `use ace_av` / `use ace_a2x_rust`
- 任何命中立即报 `VIOLATION m7.race-fallback <file> -> <owner>` 并返回非零退出码 `1`，由 `scripts/test_m7_baseline_audit.py` 正反例锁定。

---

## 4. M6 → M7 服务消费映射（承接 `m6-service-signoff-checklist.md`）

| M7 主体组件 | 消费的已签收 M6 服务（Spark ARM64） | M7 消费方式与边界 |
|---|---|---|
| **共享生成式前端 + AAC** | `SVC-01`（离线前端装配/缓存）、`SVC-03`（F/T 查询）、`SVC-04`（CT 授权调度）、`SVC-05`（本地桥与 CT 域）、`SVC-06`（Direct AC 静态 ELF64 发射链接）、`SVC-08`（Gen1 外部准入与实链）、`SVC-10`（零 CRT 异步与取消）、`SVC-12`（AAPCS64 聚合与批量） | 8/8 已于 [m6-service-signoff-checklist.md](m6-service-signoff-checklist.md) 签收；`M7-A2`（1497 ✅）跑通 Spark 零字节差三代 ELF64；`M7-B1`（1500 ✅，`4cdff0a4d1`/`72abdcaee8` + `auto-parser@216385f974`）交付 10 模块纯 Auto 文法编译器与五模块发射器（40/40 与 Rust 逐字节一致），关闭 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF` 与 `age-h0` 诊断差额，将 AACE 默认前端切至生成式五模块并隔离 4 份手写文件；**`M7-B2`（1501 ✅，`87187dbd61`/`fdae6f76f8`/`ecca812cbd`）清零全部 6 项 Spark 桥/Worker 车道（`adapter_error` `407 → 0`）、关闭 `D-1375-02`（`fmod`/`fmodf`），Gen1 单代全量 CL 达 `635 PASS / 31 FAIL / 86 named_gap (67 Python + 19 non-Python) / 0 adapter_error`（0 误接受、1338 21/21、AMP 57/57 全绿，42 条边界与 `D-M7-B2-01..05` 8 条债务已具名登记，三代 CL 交 `M7-C1`）** |
| **AAV（`aav/`）** | `SVC-02`（长驻诊断会话）、`SVC-04`（CT 授权）、`SVC-05`（CT 域隔离）、`SVC-07`（AV 执行核与既有视图基准）、`SVC-09`（进程内派发与四源诊断）、`SVC-10`（回调租约与取消）、`SVC-14`（`auto-ui` 三宿主采用协议） | 7/7 已签收；`M7-A3`（1498 ✅）建纯 Auto ABC 核心执行器，**`M7-B3`（1502 ✅，7 文件 7,662 行，`e124aedafc`/`8f121a9b08`）已完成浮点/全域 `u64`/闭包/异常/全局/AGE 多实例受检事件并实现纯 Auto AAV 接管 AAC CTE 执行路径（`cte.foreign-forbidden` 零外调隔离，0 禁用 Rust 解释符号）** |
| **AA2R（`aa2r/`）** | `SVC-01`（受检前端输入）、`SVC-11`（A2R 外部桥、RAII 与换目录离线装配）、`SVC-12`（AAPCS64 绑定）、关联 `SVC-13`（默认 RACE 隔离） | 3/3 已签收；`M7-A4`（1499 ✅）建核心发射器、`M7-B4`（1503 ✅）补齐完整语言/FFI/AGE/16 文件自译；**`M7-C2`（1505 ✅，5 文件 6,726 行，`80bc122270`/`a5f1b4ea85`）已升级流式大闭包发射与 `std::process::Command`，用静态 ELF64 `aa2r`（`3,391,640 B`，0 禁用符号）产出全 AACE 四组件 120 文件零外部依赖、零手写 RACE、零手改 `.rs` 离线 Rust 快照（`aa2r` 16 + `aav` 14 + `auto-parser-auto` 18 + `aac` 72），并在最小 `PATH` 零 Auto 二进制隔离目录经 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`（`53.72s`）恢复并完成四向逐字节/行为自证（5/5 前端重生成逐字节一致 + 120/120 `gen1==gen2` 逐字节一致 + AAV/AAC 行为等价）** |

---

## 5. 双清单合同（`m7.host-manifest/1` & `m7.target-manifest/1`）

依据 [平台分工 #m7](../design/strategy/v06-m4-m13-platforms.md#m7)，宿主构建工具/种子信息与目标链接/运行库信息严格分离，禁止跨字段混写与跨目标混用（`validate_dual_manifest_pair` 强校验）：

### 5.1 宿主清单 `m7.host-manifest/1`（`$P/run/host-manifest.json`）

| 顶层字段 | Spark ARM64 实测冻结值 / 合同约束 |
|---|---|
| `schema` | `"m7.host-manifest/1"`（禁止包含目标专属 `runtime_archives` / `elf_policy`） |
| `host` | `os="linux"`, `arch="aarch64"`, `triple="aarch64-unknown-linux-gnu"`, `uname="Linux spark-805f 6.11.0-1014-nvidia ... aarch64 GNU/Linux"` |
| `toolchain` | `rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1`、`python 3.12.3`、`ld.lld`（LLD 23.1.5，SHA-256 `d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd`） |
| `source_baseline` | `auto_lang_commit=0546e27070620bd1666ce4854d1b07bcd01dc9fb`、`cargo_lock_sha256=bc95528dd5016c3ac8e8f6f448b34fdd688511bf1d9de48a4f1932917b22e784`、`auto_parser_commit=1f0973b43a43837f3229ef71b751ac5a1a14ff1c` |
| `compilers` | `gen0`（`prepare-gen1` SHA-256 `f8fb9d1b09f80426...`）、`gen1_debug`（`direct-ac`/`cranelift`，`compile_exe_sha256=08926f7037f314b0...`）、`gen1_release`（`a2r`/`rustc-llvm`，`compile_exe_sha256=0177f42288f9a4fa...`），共享源指纹 BLAKE3 `86b844fc5727a59e...` |
| `seed_provenance` | `policy="dual-path-bootstrap"`, `default_product_impl="RACE"`, `aace_activation="explicit-opt-in"`, `aace_dev_readonly=true` |
| `aa2r_recovery_snapshot` | 基线起点 `state="not_yet_generated"`（`owner="M7-C2"`）；**现已于 `PLAN-1505`（`M7-C2` ✅，`a5f1b4ea85`）推进至 `state="verified"`，并由 `PLAN-1506`（`M7-C3`）写入最终签收双清单**（见 [m7-bootstrap-signoff-checklist.md](m7-bootstrap-signoff-checklist.md) §6：四组件 120 文件零外依离线快照 `Cargo.lock` `e37fb7ea8a1e3fca…`，零 Auto 种子 `cargo build --offline --locked --release` 四向自证通过，5/5 跨目标与状态负控全拒） |

### 5.2 目标清单 `m7.target-manifest/1`（`$P/run/target-manifest.json`）

| 顶层字段 | Spark ARM64 实测冻结值 / 合同约束 |
|---|---|
| `schema` | `"m7.target-manifest/1"`（禁止包含宿主专属 `aa2r_recovery_snapshot` / `compilers`） |
| `target` | `triple="aarch64-unknown-linux-gnu"`, `os="linux"`, `arch="aarch64"`, `env="gnu"`, `elf_machine="EM_AARCH64"`, `abi="AAPCS64"` |
| `elf_policy` | `format="ELF64"`, `endianness="little"`, **`pt_interp="none"`（`PT_INTERP=none`）**, `static_executable=true`, 禁止动态导入 `libc.so.6` / `libpthread.so.0` / `ld-linux-aarch64.so.1` |
| `linker` | `identity="ld.lld"`, SHA-256 `d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd`（须与宿主清单一致） |
| `host_manifest_ref` | 绑定 `schema="m7.host-manifest/1"`、`host_triple` 与 `cargo_lock_sha256`（任何锁漂移即拒） |

**目标静态运行库归档（`--profile runtime-dev --target aarch64-unknown-linux-gnu`，全部 `EM_AARCH64`）**：

| 角色（`role`） | Crate | 归档文件名 | 字节数 | SHA-256 |
|---|---|---|---:|---|
| `collections` | `ace-collections-runtime` | `libace_collections_runtime.a` | `12,918,842` | `36d1d4e4ec1eefc60cb0c9ec07a0557bd3747238f2355442f648f711dd231d12` |
| `text` | `ace-text-runtime` | `libac_text_runtime.a` | `9,925,998` | `e44a8d8465a995cd03f897d430747f1338fa815b1c7b61e9133c88bd2fcd46bc` |
| `data` | `ace-data-runtime` | `libace_data_runtime.a` | `8,778,542` | `78fa038faf58ed045d72f062f854e83fe3f9ec6d2e9f28e4d14dcca81b1760dc` |
| `typed_entry` | `ace-typed-entry-runtime` | `libace_typed_entry_runtime.a` | `8,587,778` | `f6ff7254291e988b514ae871a897b744737ddc6cde3706029409b9b3fc1a8cd3` |
| `sched` | `ace-sched-runtime` | `libac_sched_runtime.a` | `10,233,010` | `fad5599ff11b8541a25cd4cd64ffb7a0ae83d013a30057f76b3e5513f36a9e41` |

**跨目标混用拒绝对照（由 `scripts/test_m7_baseline_audit.py` 锁定）**：
- 任意运行库 `elf_machine` 或 `target_triple` 混入 `EM_X86_64` / `x86_64-unknown-linux-gnu` → 拒绝；
- `target.abi` 混入 `Win64` / `SysV-AMD64` → 拒绝；
- `elf_policy.pt_interp != "none"` 或 `static_executable != true` → 拒绝；
- 宿主与目标清单 `Cargo.lock` SHA-256 漂移或互相混入对方专属字段 → 拒绝。

---

## 6. Batch 1–3 依赖图与一键复验命令

```text
Batch 1 (奠基)                Batch 2 (全能力补齐)              Batch 3 (双路径自举与签收)
PLAN-1496 (本案: 分母/基线/守卫) ─┬─► M7-B1 (生成式前端切换 + 隔离4文件) ─┐
PLAN-1497 (Spark 三代 ELF64)   ─┼─► M7-B2 (清零 Spark 407+40+69 CL)   ─┼─► M7-C1 (全闭环三代固定点) ─┐
PLAN-1498 (AAV 纯Auto 核心)    ─┼─► M7-B3 (AAV 全语义 + 接管 CTE)      ─┤                             ├─► M7-C3 (移除手写语法机 + 性能 + v0.6-M7)
PLAN-1499 (AA2R 纯Auto 核心)   ─┴─► M7-B4 (AA2R 全闭包自译准备)        ─┴─► M7-C2 (无Auto种子离线恢复) ─┘
```

### 一键复验命令（零源码污染，产物全部落 `$P`）

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1496"
mkdir -p "$P/tmp" "$P/run"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=6

# 1. 全量分母冻结 + Spark ARM64 Gen1 CL 实测 + 双清单生成与校验
python3 -B scripts/m7_baseline_audit.py --all --out "$P/run"

# 2. 快速单测（<= 10.000s，零隐式构建：分母/守恒/篡改反控/双清单跨目标负控/M7 守卫/台账）
python3 -B scripts/test_m7_baseline_audit.py

# 3. AACE 模块依赖与 M7 零 RACE 回落门禁
python3 -B scripts/aace-module-dependencies.py --check
```

> **M7-C3 终验与签收入口（`PLAN-1506`）**：完整双路径自举收据、无手写语法机 80 文件干净重建（48/48 PASS）、Spark ARM64 `debug` vs `release` 实测对照、最终 `verified` 双清单与 M8/M8.5 交接边界详见 [m7-bootstrap-signoff-checklist.md](m7-bootstrap-signoff-checklist.md)（校验入口：`scripts/m7_c3_joint_verify.py` & `scripts/test_m7_c3_joint_verify.py`）。
