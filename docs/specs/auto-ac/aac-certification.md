# auto-ac: AAC 同源代际固定点与独立认证基线

> **Status**: experimental（Phases 1–3 scoped milestone，PLAN-1054；三代真实 CL/CS 对账与自举加速收口，PLAN-1143）
> **当前认证结论**：三代 `Gen1 → Gen2 → Gen3` 同源固定点（Boot 与 Compiler 均 2 字节 COFF `TimeDateStamp` 外全同）及三代逐行完全一致 CL（`508 PASS / 8 FAIL / 108 named_gap / 91 no_paired_av_check / 0 adapter_error`，required 624）与 138 模块 CS 逐模块账本已实证落地；`aac-cert evaluate` 在完整三代真实数据上按契约 fail-closed 返回 `cert.cl-incomplete`（剩余 116 条外部边界/范围外项及最终签章转后续计划，不阻塞 M2）。

## 1. 同源代际编译链与已交付能力（PLAN-1054 Phases 1–3）

本基线在 Windows x64 MSVC（`windows-x64-msvc`）上确立从 `Gen0 (Rust AC)` → `Gen1` → `Gen2` → `Gen3` 的真实原生自编译链，不回退旧 `AAVM`/`AA2R` 且不在自编译路径调用 Rust 源解析/绑定：

- **自举前端分页（T-10）**：`experimental/ace/aac/support/paged.at` 与 `paged_file.at` 为 `syntax_cst`/`syntax_lexer`/`source_ast`/`syntax_program`/`semantic_tree` 提供 ≤32K 行分块页表（全局 row id 经属主访问器读写），在保持冻结合同 `MAX_LIST_ELEMS = 65,536` 与模块 `pub` 签名不变的前提下将自举模块准入扩至 `512 KiB`（524,288 B），覆盖完整 `S` 主体树。
- **G2 16 MiB 验证墙解除（T-12）**：`experimental/ace/crates/av-core/src/ownership.rs` 对无 `Place` 槽位采用精确稀疏 `OwnState`（`variant_roots` 与 `compact_bound`），保留含 `Place` 槽位的最坏界滞留契约与 `MAX_VERIFY_ANALYSIS_BYTES = 16,777,216 B` 上限；`aac/hir/{core_atom_bound.at,core_hir.at}` 拆分超大函数后，全树编译器 `s.abc`（1,504 单元、21,113 块）以最大单函数 `analysis_bytes = 15,225,672 B` 全量通过 `verify_abc`。
- **1051 编译宿主桥与运行时（T-13）**：`experimental/ace/crates/aac-bridge/src/execution.rs` 新增显式 `Mode::NativeHostedCollections` 接纳经 `verify_abc` 与 `scalar_platform_import` 校验的 `platform.*` 导入；`experimental/ace/crates/native/src/` 区分 `make_isa_speed()`（仅供 `emit_hosted_unit_coff`）与冻结的 `make_isa()`（`opt_level = "none"`，`MN_FLAGS` 不变），新增 `emit_hosted_platform_shim_coff()`（`64 MiB` run-bytes，保留非宿主 `MAX_PLATFORM_RUN_BYTES = 1,048,576 B`）并在 `platform_io` 实现 `S_RELEASED != 0 && S_BORROW == 0` 槽位复用（保持 `MAX_NATIVE_SLOTS = 1024` 并发上限）；`collections-runtime` 保持 `GUEST_CAP = 8 MiB`/`MANAGED_CAP = 32 MiB`/`LIMIT = 32 MiB` 冻结合同并将 Arena 清零改为 8 字节 `u64` 写；`text-runtime` 将 `LEDGER` 改为开放寻址哈希表并消除 `core::panicking` 依赖。

## 2. 独立认证父门（V-01..V-05）

`experimental/ace/tests/aac-gen1/src/{pe.rs, certification.rs}` 实现独立认证判定器：

- **`verify_declared_runtime_imports`**：逐个解析 PE32+ 导入表，只允许 `KERNEL32.DLL`、`BCRYPT.DLL` 与具名 Win32 API-MS/VCRUNTIME host 运行库，拒绝任何隐式 Rust 核心库或 `Auto` 语义 DLL 回落。
- **`normalize_pe_for_determinism`**：有界清零 COFF `TimeDateStamp`、Optional Header `CheckSum`、Debug 目录 `TimeDateStamp` 与 CodeView `RSDS` GUID/Age（保留 `.text`/`.rdata`/导入表/符号），对任何代码或常量差异返回 `cert.determinism-code-diff`。
- **`evaluate_bundle`**：串联校验 `Gen1`/`Gen2`/`Gen3` 源码树摘要、`parent_compiler_digest`、Boot 退出码 oracle、PE 导入白名单、CL/CS 全矩阵无遗漏与有界 PE 确定性。任何残缺均 fail-closed 拒绝，合法但缺签名只产 `CertificationOutcome::UnsignedCandidate`。

## 3. 范围边界与已知未关闭项

- 已交付范围覆盖 **S 全树 Boot（86 模块）与 Compiler（73 模块）同源 `Gen1 → Gen2 → Gen3` 自编译固定点**及独立 PE 确定性/导入审计。
- **完整 CL（`language.suite.ad`）尚未闭环（T-14 deferred）**：当前首轮全量实测仅 `31 PASS / 551 checks`（`248 FAIL`、`106 ERROR`、`128 adapter_error`、`32 unsupported_entry`、`5 unsupported_av_options`、`1 no_paired_av_check`），`evaluate_bundle` 在真实 CL 回执上如实拒绝 `cert.cl-incomplete`。剩余语言子系统缺口与适配器修复归后续独立 Plan 承接，见 [KNOWN-DEBT-AND-RISKS](../../plans/KNOWN-DEBT-AND-RISKS.md#d-1054-cl-incomplete--aac-gen1-cl-矩阵仅-31551-通过t-14-转后续独立-planopen2026-11-26-plan-1054-scoped-merge)。

## 4. HIR 规模与全树 Boot 复验（SD-03，PLAN-1142）

- **4× 样本**（238,042 B / 34,005 行）现报 `resource.semantic` 而非
  `source.utf8`（预算拒绝先于解码失败）。
- **全树 S 单包 `gen-next` Boot**：本机仅在**显式 4200 s 预算**下取得通过记录
  （`boot-exit=177196742`、`compile_ms=3,320,744`、ABC 671,531 B、`objects=158`）；
  默认 900 s 与 2400 s 各超时一次。默认预算保持 900 s（PLAN-1142 r7 裁定），
  是否上调沿 PLAN-1068 r18 的待裁项。**这不是认证结论**。
- **CL 矩阵**：645 行 208 PASS / 17 FAIL / 399 named_gap / 0 adapter_error；
  `evaluate_bundle` 对完整 CL 的拒绝（`cert.cl-incomplete`）**不变**，正式认证
  状态由 PLAN-1143 落地。
- **上游构建破损（随 PLAN-1142 合入的修复）**：PLAN-1223（`3300c6cb6a`）新增
  `MnError::MirVerify` 后 `aac-bridge` 的 `native_failure` 未覆盖该变体，master
  自身无法构建；已补为 `FailureKind::Admission`（与 `abc_admission_failure` 对
  同类校验失败的映射一致）。归属 PLAN-1223 的收尾核对。

## 5. 三代真实 CL/CS 全量对账、自举提速与父门收口（SD-01，PLAN-1143）

在 Windows x64 MSVC（`windows-x64-msvc`）上，于冻结三代链完成全量实测验收与父门闭环：

- **三代 Byte-for-Byte 同源固定点与 PE 确定性**：
  - **Compiler 入口**：`Gen1 → Gen2`（`opt7`，Stage 1 `303.38 s`，较原 `750.15 s` 提速 `2.47×`）与 `Gen2 → Gen3`（`opt10` `1,061.78 s` / `opt12` `1,277.34 s`，较原 `>3–4 h` 提速 `>10×`）均产出字节完全一致 `s.abc`（`5,823,912 B`，SHA-256 `88437013ed1516a13eb39c674d044014907334cfb6bebaf4ecab27dd70569df4`，`2,216` objects，Stage 2 object bundle `14,241,927 B`，`compiler-smoke = 7e6838c6...`）；`gen2` vs `gen3` `aac1053-compile.exe`（`11,212,288 B`）仅 COFF `TimeDateStamp` 2 字节（`0x80..0x81`）不同。
  - **Boot 入口**：`gen2-opt12-boot`（`365.99 s`）与 `gen3-opt12-boot`（`1,120.43 s`）均产出字节一致 `s.abc`（`739,114 B`，SHA-256 `be53d212dc5f5c72e151bbdc5b97c0177b845b2f9c714e60257f5299d268f610`，`158` objects，`boot-exit = 177196742`）；`gen2` vs `gen3` `aac1054-gen{2,3}.exe`（`618,496 B`）同样仅 `0x80..0x81` 2 字节不同，且迁至仓外 `reloc/` 目录独立运行均返回 `177196742`。
- **三代逐行一致 CL 与 138 模块 CS 账本**：
  - **CS（T-07）**：`aac-cert emit-cs` 为 Gen1 / Gen2 / Gen3 产出 138 模块（`boot/` + `compile/`）逐模块收据（`abc_blake3 = 05b22043...`），盘上源码哈希与冻结树一致。
  - **CL（T-03）**：串行重放现行 `language.suite.ad`（44 文件 / 715 行 / required 624），Gen1 / Gen2 / Gen3 逐行 **0 差异**，均实测 **`508 PASS / 8 FAIL / 108 named_gap / 91 no_paired_av_check / 0 adapter_error`**（Gen2 `218.08 s`、Gen3 `216.30 s`）。
- **独立父门实测与篡改反控（T-04）**：
  - `aac-cert evaluate` 在完整三代真实链（Gen1 + Gen2 Boot/Compile + Gen3 Boot/Compile + 3 份 CS + 3 份 CL）上完成全树指纹、manifest、实跑 boot 退出码、shared `grammar/stdlib` + cross-gen `BridgeEnv` 与逐行账本校验，诚实 fail-closed 返回 `cert.cl-incomplete`（`exit 3`，`passed=508/624`）。
  - 4 项真实数据篡改反控均 `exit 3` 拒绝：去非 PASS 伪造全绿 → `cert.cl-incomplete`、重复行 → `cert.duplicate-row`、篡改 `oracle_sha256` → `cert.oracle-mismatch`、跨代冒用报告 → `cert.stale-generation-report`。
- **关键基建与运行时修复**：
  - ABC 输入与解码上限调至 `MAX_ABC_INPUT_BYTES = 8 MiB`（`MAX_DECODED_MODULE_BYTES = 32 MiB`，源码/HIR 输入保持 `4 MiB`），自举编译器映像栈保留 `COMPILER_STACK_RESERVE = 16 MiB`；默认发布运行库切换 `--profile runtime-release` 并引入 `gen-next` 内容寻址阶段缓存（`ACE_GEN_NEXT_CACHE_DIR`）、`auto-tool-execution` Windows 管道等待休眠修复、CL 串行断点续跑（`AAC1054_CL_RESUME` / `START_CASE` / `STOP_ON_FAIL`）、`mn_coll_str_slice` 空串切片允许 `(null, 0)`、`mn_coll_frame_open` 在 fiber 调度激活时绕过 `FRAME_SLAB`、以及 `gen-next` 透传 `scalar-trap.manifest` 与 `ace_typed_entry_runtime.lib`。
- **明确移交与范围外剩余项**：
  - 116 条未过 required CL（67 `AC-SCOPE-PYTHON` / `PLAN-1164`、26 `objects-null` / `1142 r5 BOUNDARY`、8 `json-csv`、1 `node-values`、13 AAC 语言余量、1 `legacy.14_borrow.010_borrow_diff_types`）及最终签发证书转后续计划承接；`aac_baseline` 中 `docs/design/59-aac-native-bootstrap-and-compiler-subject.md` 摘要钉陈旧问题保留归原基线维护方处理。

## 6. 同一候选的 A02 Gen1 增量（SD-02，PLAN-1375 T-04，2026-12-18）

本节只记 **Gen1 单代**的新候选实测，不改写 §5 的 1143 三代结论，也不构成三代或最终签发认证：Gen2/Gen3 未在新候选重放，`evaluate_bundle` 的最终签发仍按 §5 fail-closed。候选为 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf`（合并 A08 最终主线 `d7880cd505`、1377 早交 `2b9be23fde` 与 1375 适配器归类修复 `9615f627ea`）；`language.suite.ad` SHA-256 `939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc`，47 文件 / 821 Case / 3104 声明检查；AV 753、AC 636 RUN +117 SKIP、A2R 670、A2PY 668 RUN +2 SKIP、Gen1 29 显式检查。相对 1353 基线（46 文件 / 737 行 / required 648；更早的 1143 历史基线是 44 文件 / 715 行 / required 624）此点为 821 行 / required 752；相对 W3 是 +16 行/5 个净新增 Case、0 删除、0 语义变化，相对 A01 是 +320 行（新增检查涉及 108 个 Case ID，其中 84 个净新增 Case、24 个既有 Case 新增检查；Case 总数 737→821 = +84）、0 删除、4 语义变化。

**冻结与准备**：`gen1_cl_corpus_freeze` exit 0，`current/cl-corpus-manifest.json` 256,059 B（SHA-256 `d25226011d48c86dbbf1319dfbdcfdc96a500a96a8355f3e6cf30cda90267b97`）。按 §6.3 的顺序准备 `runtime-release`、`prepare-av-providers`、`ace-aac-bridge`、`gen1-worker`、`prepare-gen1`，各步 exit 0；耗时 freeze 3.856s、runtime 0.246s、providers 9.475s、bridge 0.362s、worker 0.361s、prepare-gen1 258.211s，合计 272.511s（incremental cache 可复用；无 SKIPPED）。

**真实单代**：`gen1_cl_matrix_replay -- --ignored --exact --nocapture --test-threads=1` exit 0 / 1 passed，`reused_rows=0`、`executed_rows=752`；`gen1-cl-receipt.json` 929,930 B（SHA-256 `21446e198b6216a9450e4af661546d7fda931ad196a98d6de808adfb70bf8e1c`）与 `gen1-cl-rows.jsonl` 771,227 B（SHA-256 `70fadaafcf9bdd655313fabd4961b88712fbb446316e08d1e92ad30392ff60ea`）为 **553 PASS / 50 FAIL / 149 named_gap / 69 no_paired_av_check / 0 adapter_error**，分母 752 = 553+50+149。wall 272.088s（含进程总测试 278.53s）。此前在只含 A08 的预冻结树上首跑为 552 PASS / 50 FAIL / 147 named_gap / 3 adapter_error，原始 receipt/rows 保留在 `plan-artifacts/plan-1375/auto-lang/t04-01/prefreeze-dabf7/gen1-run-01/current`；其中 `legacy.99_idiom2.m07_ext_method` 的 8.499s compile 超时在仅 `spec-methods.case.ad` 的隔离重放 63/63 PASS 中恢复 PASS，属负载瞬时首败；`av.parity.1358.float-nan-signed-zero-and-trunc` 与 `av.parity.1358.nan-to-int-trap` 是真实 `gen1.link` 缺 `fmod/fmodf` 符号边界，见 [D-1375-02](../../plans/KNOWN-DEBT-AND-RISKS.md)。`9615f627ea` 仅把该边界从无 owner 的适配器异常归为 `runtime/gen1.link.fmod/PLAN-1142` 的 `named_gap`（单测 1 passed；隔离 float 5 行得到 2 PASS/1 FAIL/2 named_gap）；最终候选重跑的 149 named_gap 含这两条，仍非 PASS。收据负控 `ac_gen1_receipt::tests::` 11/11 PASS（含伪造全绿、重复、缺行、换期望等拒绝）；pinned-worker 在默认并行首跑发生 fixture `pid+nanos` 临时目录碰撞（accepts/refuses 同目录），保留首败后以 `--test-threads=1` 重放 2/2 PASS，不改测试期望。

**原 1143 六桶与本次增量**：按 1353 已核定的原身份重新对账，原 116 项仍为 8 FAIL +108 named_gap（0 新增 PASS）：67 `AC-SCOPE-PYTHON`（owner PLAN-1164）；`objects-null` 7 FAIL +19 named_gap；`json-csv` 8 named_gap；`node-values` 1 named_gap；`legacy.14_borrow.010_borrow_diff_types` 1 FAIL；AAC 语言余量 13 named_gap（`wide-unsigned-conversion` 1、`references-closures` 1、`nested-match` 1、`imports-globals` 3、`catch-finally` 2、`yield-close` 2、`record-templates` 1、`tasks-actors` 1、`python-mixed` 1）。相对 1353 基线，现测新增 **+43 PASS、+32 FAIL、+29 named_gap**，必验 +104；当前 50 FAIL 按文件为 `array-type-syntax` 9、`array-slice` 9、`syntax-bindings` 8、`objects-null` 7、`overflow-traps` 6、`source-change` 3、`expressions`/`literals-conversions`/`float-boundaries`/`named-arguments`/`references-closures`/`borrows-moves`/`evaluation-macros`/`tasks-actors` 各 1；当前 149 named_gap = 67 Python + `type.unresolved` 28 + `bind.unresolved` 11 + `hir.reference` 8 + `source.syntax` 7 + `hir.unsupported` 6 + `resource.semantic` 3 + `gen1.link.fmod` 2 + `type.member` 2 + `type.operator` 2 + 13 个单条族。回执每行保留 owner；语言/类型/HIR 项交 M4/M6，JSON/CSV 服务与 Python 边界交 M5/PLAN-1164，D-1375-02 交 M7/PLAN-1142 后继；全部需以同一命令重放，不能以本表冒充最终三代认证。

**固定组补充**：最终候选上 `case-aac-gen1-language-parity` 准备 4.558s、运行 26.078s（invocation 22.396s），29 个显式 Gen1 检查 **29 PASS**（348 SKIP，2727 NOT_RUN，不并入上面的 752 行矩阵）。`case-a2r-owned-temporaries-931` 准备 93.258s、运行 0.952s，5/5 FAIL：5/5 `main.rs` 与 `generated.rs` 等于金样，`a2x_runtime.rs` 22,975 B（SHA-256 `1400e697…`）对金样 7,216 B（`7ba09969…`），`manifest.json` 仅文件摘要不同；原样保留 D-1361-01，未刷新金样。证据根为 `D:/autostack/plan-artifacts/plan-1375/auto-lang/t04-01/candidate-final/`；后续可在材料删除后按本节提交/哈希/命令与归档规范重建。

## 7. Spark Linux ARM64 静态 ELF64 三代自编译与独立父门（SD-01，PLAN-1497，2026-12-26）

在保留上述 Windows x64 MSVC PE32+ 全部契约不变的前提下，`tests/aac-gen1` 新增 `TargetFormat::ElfAarch64`（`--target linux-arm64` / `aarch64-unknown-linux-gnu`）与独立 ELF64 审计模块 `tests/aac-gen1/src/elf.rs`：

- **静态 ELF64 运行时导入审计**：对 Gen1 Boot 及全部 Gen2/Gen3 产物强制要求小端 `ELF64` + `EM_AARCH64` + `ET_EXEC`、**零 `PT_INTERP`**、**零 `PT_DYNAMIC`**，并拒绝任何隐式 Rust/RACE 语义回落符号（`ace_core`/`ace_semantics`/`ace_syntax_runtime`/`ace_source_query`/`ace_lowering`）；`verify_declared_gen0_host_elf_runtime` 严格仅适用于 `GenerationId::Gen1` 编译器宿主映像。
- **有界确定性规范化**：`normalize_elf_for_determinism` 仅对与全部可执行 `PT_LOAD (PF_X)` 互不重叠的 `SHT_NOTE` `.note.gnu.build-id`（`NT_GNU_BUILD_ID=3`）载荷做清零；链接阶段显式传入 `ld.lld -static --build-id=none --gc-sections`，任意 `.text`/`.rodata`/`.data`/重定位单字节篡改均返回 `cert.determinism-code-diff`。
- **Spark ARM64 零字节差三代物理固定点**：经 `Gen0 → Gen1 → Gen2 → Gen3`（`Domains::spark(Mode::NativeHostedCollections)` + `sysplat_lnx*` + `ct_domains_lnx.at`）实证，`Gen2` 与 `Gen3` Compiler（`s.abc` `6,238,350 B`，`aac1053-compile.exe` `12,384,872 B`，2,377 对象）及 Boot（`s.abc` `764,040 B`，`aac1054-gen{2,3}.exe` `1,273,208 B`，159 对象）均为 **0 字节原始差异**；仓外重定位运行 Boot 经 `MN-LANG-EXIT` 返回精确 32 位值 `1713488671`，Compiler 编译 `14/257/43/17` 三代逐字节一致。`aac-cert evaluate --target linux-arm64` 通过全部 6 类篡改反控。

<a id="spark-gen1-cl"></a>

## 8. Spark Linux ARM64 Gen1 单代 CL 车道清零与语义清债（SD-01，PLAN-1501 r2，2026-12-27）

本节记录 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）**Gen1 单代**实测进展（Spark 三代链全量 CL 认证正式交接至 `M7-C1`，不以单代冒充三代签发）：

- **6 项 Spark 桥/Worker 车道全清零（`adapter_error`: `407 → 0`）**：`Domains::spark` 真实开放 `Mode::NativeCollections`、`Mode::NativeHostedCollections` 与零 libc Freestanding AArch64 `NativeScheduler` 协程；`linux_lang.rs` 解除 `i32`/`bool`-only 标量限制并接入 `fmod`/`fmodf` 运行库链接（关闭 **`D-1375-02`**，`float-boundaries` 5/5 PASS）；`gen1-worker.rs` 开放 Spark 多文件工程、结构化 `scalar_trap` `1..=9` 证据回传（`overflow-traps` 10/10 PASS）、Spark 1093 provider 布局对齐（5/5 PASS）及不篡改源身份的纯 Auto `std.json`/`std.csv` 接枝（11/11 PASS）。
- **全量 752 行 Gen1 CL 实测结果（`language.suite.ad` `939069704eed…`，`reused = 0`）**：从 `PLAN-1496` 基线（`169 PASS / 40 FAIL / 136 named_gap / 407 adapter_error`）推进至 **`635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error`**（`+69 no_paired_av_check = 821` 总行，`635 / 685 = 92.7%`，净增 `+466 PASS`，超过 Windows `PLAN-1375` 基线 `553` 共 `+82` 行；**`0` 编译期误接受（0 false-accept）**、**`0` 回归**）。1338 内存安全 **21/21 PASS**，AMP `ace-source-cte` **57/57 PASS**，`debug`（16 MiB 预算内）与 `release`（含静态 ELF64 Boot `1713488671`）双模式制备通过。
- **剩余 50 条非 Python 非 PASS 行具名边界与交接**：
  - **42 条规范/配置/跨计划边界**：27 `FAIL` 诊断阶段/码体系与冻结 AAC 一致性套件差异（27/27 均在编译期真实拒绝）、9 条 `D-1144-01` 动态 `DynValue`/`auto-script` 对象模型、3 条冻结 `aac/syntax/` 缺 `while` 关键字、2 条域外能力（`hir.test.trace.v1`、`gen1.nodes`）、1 条 `av.parity.1362.entry-script-coexists-main` 与 `competing_entries_error` 显式冲突。
  - **8 条具名静态 AAC 债务**：登记于 [KNOWN-DEBT-AND-RISKS.md](../../plans/KNOWN-DEBT-AND-RISKS.md)（`D-M7-B2-01..05`：`legacy-global`、`cross-call-finally-cleanup`、跨模块 `~Iter` 载荷/泛型记录、跨模块/多约束/继承约束泛型记录模板、`external_enum_msg`），正式分流 M8；`67` 条 `AC-SCOPE-PYTHON` 沿 `PLAN-1164` 保留。

<a id="m7-c1-three-gen"></a>

## 9. Spark Linux ARM64 M7-C1 三代物理固定点、三代全量 CL 零差异与前端生成器收据父门（SD-01，PLAN-1504 r2，2026-12-27）

在整合 `PLAN-1500`（`auto-parser@216385f974` + 生成式前端默认切换）与 `PLAN-1501`（Spark 6 车道清零与 `635 PASS` CL 清债）后的主线上，实证完成 Spark Linux ARM64 三代认证基线：

- **最新主线三代 0 字节差静态 ELF64 固定点**：`Gen2 == Gen3` Compiler（`12,983,416 B`，SHA-256 `1b4879b0777cdc67…`；`s.abc` `d8ed4e36b4fcfc7f…`）与 Boot（`1,279,696 B`，SHA-256 `a242917c29c2ce28…`；`s.abc` `ae32a036ca35471a…`）均为 **0 字节原始差异**，0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用 RACE 符号；仓外重定位运行 Boot 返回 `1713488671`，Compiler 编译 `p14`/`p257`/`p43`/`p17` 三代逐字节一致。`Mode::NativeHostedCollections` 宿主 guest cap 对齐至既有 `2048 MiB`（`crates/aac-bridge/src/execution.rs:660,843`，非 hosted `8 MiB/32 MiB` 与 `16 MiB` `verify_abc` 不动）。
- **三代全量 752 行 CL 逐行 0 差异对账 + CS + AMP + 1338**：`Gen1`、`Gen2`、`Gen3` 分别实跑全量 `language.suite.ad`（`reused = 0`，`gen1` 严格保持 `8000ms/10s`，显式 `AAC1054_CL_GENERATION=gen2|gen3` Cranelift 子代窗口 `25000ms/30s`），**821/821 逐行 0 差异**，三代同为 **`635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error / 69 no_paired_av_check`**（0 编译期误接受）；CS 3×`146/146`、AMP（`ace-source-cte` 57/57 + `evaluation-macros` 26/26）与 1338（21/21）全绿。
- **三代纯 Auto 生成器五模块重生成与扩展 `aac-cert` 父门**：冻结只读 `auto-parser@216385f974`（10 模块 `auto-parser-auto`）经 `ace-core+a2x-rust+rustc-isolated-per-gen` 逐代隔离重建 `auto-parser-auto-gen{1,2,3}`（诚实登记 `aac/hir/core_hir.at` 对 `gx_crypto.at` 的单处 `Str == str` 自编译边界交 M8；并行 `PLAN-1505` 已走纯 Auto `aa2r/` 离线无种子恢复闭环），直读 `grammars/auto-source.at` 产出的 5/5 `aac` 前端模块（`d75542e39ca9fa88…`）及 40/40 多配置与锁件逐字节一致，1 字节文法篡改 100% 检出；`aac-cert evaluate --target linux-arm64 --frontend-gen-receipt` 通过探针正控、真实 752 行诚实返 `cert.cl-incomplete`（`635/752`）及全部 8 类篡改反控（6 ELF64 + `cert.frontend-gen-mismatch` + `cert.generator-tamper`）。

## 10. M9 跨挂起借用 470 毕业与三代 CL 零差异推进（SD-03，PLAN-1536，2027-01-01）

- **保留 M7/M8 历史差额与 M9 精准毕业**：保留 §8～§9 所记 M7/M8 历史 27 项 `M8_DIAG_TAXONOMY_RULINGS` 差额台账不变；自 M9（PLAN-1536，合入 `master@2a795be2d5`）起，`av.parity.1370.async-borrow-capture-rejects`（470）从 `crates/auto-test-cases/src/ac_gen1.rs::M8_DIAG_TAXONOMY_RULINGS` 精确移除（**`27 → 26`**，逐项核对余集严格等于原 27 项去掉 470，保留 `1363` `av.parity.1363.closure-borrow-escape-rejects`）。
- **错阶段不再通过**：470 现必须直接命中 `verify / verify.closure-borrow-escape`（原调用 UTF-8 跨度），旧错阶段 `resolve / source.closure-capture-unsupported` 送入真实判分器须判失败，不得再借分类例外通过。
- **三代固定点与 CL 零差异推进**：在 Spark Linux ARM64 冻结 v6 候选（`plan-1536-dev@391ae1d081`）上，三代 `Gen1 → Gen2 → Gen3`（`m7-c1-v9`，默认 15 s 预算，0 timeout / 0 `adapter_error`）达成 `Gen2 == Gen3` 4/4 零字节差物理固定点（Compiler `14,482,624 B` / Boot `1,026,768 B`），全量 821 行 CL 跨三代逐行 0 差异推进至 **`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY, 67 AC-SCOPE-PYTHON, 8 other] / 4 FAIL / 0 adapter_error / 69 no_paired_av_check`**（仅 470 单行由 `named_gap` 升级为 `PASS`），`m7_c1_three_gen_certification` 4/4 PASS、`auto-test-cases --lib ac_gen1` 31/31 PASS。
