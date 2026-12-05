# auto-ac: AAC 同源代际固定点与独立认证基线

> **Status**: experimental（Phases 1–3 scoped milestone，PLAN-1054）
> **当前认证结论**：`UnsignedCandidate`（PE 导入白名单与 `Gen2 == Gen3` 有界确定性已验证；完整 CL/签名证书因 [D-1054-CL-INCOMPLETE](../../plans/KNOWN-DEBT-AND-RISKS.md) 保持 `cert.cl-incomplete` 拒绝，未签发完整 AAC 证书，也不阻塞 M2）。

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
