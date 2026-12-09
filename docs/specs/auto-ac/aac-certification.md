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
