# auto-ac: AAC 语法、源码与模块候选

> **Status**: experimental（PLAN-1046 已交源码前端切片）
> 主体与阶段范围见 [AAC 基线合同](aac-baseline-and-subject.md)。

## 语法入口和产物身份

Auto 源码主体位于 `aac/syntax/` 和 `aac/source/`。
规则程序来自共享的 [grammar 合同](../auto-syntax/grammar-contract.md)，由 Gen0 生成 canonical bytes。
阶段驱动消费该程序及原始源码，词法、解析、编辑、CST/AST 投影、位置和模块候选提取由 Auto 执行。
Rust 前端继续提供独立参考。Windows x64 阶段入口已有 A2R 与真实 AC 文件宿主验证。

已内嵌 `auto`、`age-package`、`packages-ct`、`packages-modules`、
`text-record-instances`、`scalar`、`scheduler`、`aac` 八个 profile。
`aac` 组合普通、AGE 和包内编译期语法，同时保留类型修饰、泛型、标注的目标与参数，
以及条件臂和领域节点。类型、标注和值按语法边和源码范围归属其声明或字段。

## Spark 上的可移植前端验证（PLAN-1395）

在仓库根目录使用下面的独立入口。`$P` 指向本机本轮材料目录，按[执行指南](../../guides/m35-spark-execution.md#d-work)初始化。

```bash
cargo t ace-aac-frontend --prepare-only --out "$P/front-prep"
cargo t ace-aac-frontend --run-prepared "$P/front-prep/prepared.json" --out "$P/front"
```

该组只启用 `ace-aac-syntax-conformance` 的 `portable-frontend` feature 和
[`portable_frontend` 目标](../../../tests/aac-syntax/tests/portable_frontend.rs)。
可在 Linux ARM64 实跑 4 例。原 `ace-aac-syntax` 仍走 Windows x64 驱动，
默认 feature 下在 Spark 发现 0 例。两组均须显式选择。

Gen0 按 aggregates 规则装配 [Auto 冒烟驱动](../../../aac/syntax/syntax_smoke.at)，
AV 在内存中执行 `parse_case` 和 `decode_truncated_case`。只在这条 AV 路径移除
依赖文件服务的 `paged_file.at` 和 `source_catalog.at`。装配参数仍为 `AssemblyBackend::Av`、`TargetOs::Windows`，
执行宿主是 Linux ARM64，未接入 Linux 文件服务，无需 Windows 驱动、PE 或 Gen1。独立参考从 `grammars/auto-source.at` 编译
`scalar` 规则，按有符号哨兵约定逐字节对照 CST 和诊断。改宽整数后旧 CST 必须失配，
缺右花括号的声明在 `0..24` 恢复，同一程序接着解析修复源。截断规则程序须返回 `REFUSED 2`。

重新生成内嵌语法表或修改词法器会改变 Windows 驱动和 Gen1 的源指纹。
对端需从同一版本重新准备 1046、1047、适用的 CT 驱动与 1053。
可移植组的通过范围限于上述样本，原生执行、完整语料和认证仍按[认证规范](aac-certification.md)核验。

## 原始字节、恢复与编辑

原始 UTF-8 字节是 CST 无损重建、AST 半开字节范围与诊断坐标的依据。
`auto` 和 `aac` 使用常规插值，`scheduler` 使用 Scheduler 插值。
规格化后的格式串子树带生成标记，映回原始分隔符、片段和表达式范围。
手写 `__fstr` 调用保留作者源码身份。位置采用一基行列、UTF-8 字节列与 UTF-16
单元列，换行和代理对中点规则沿用共享 `LineIndex`。

快照内容身份随原始 bytes 改变，撤销到同一内容恢复其身份。
逻辑文档、工程和来源定位由调用方持有。合法冷/热解析交付同一观察结果。
增量编辑可嫁接影响范围外兼容的声明，跨未闭合构造等不安全状态转冷路径。
坏 UTF-8、无效编辑、语法恢复和资源拒绝分别保留其阶段结果。
恢复树可查询且保留错误标记，严格准入拒绝有语法错误的候选。失败保留已发布的旧快照与树。

## 模块候选和下游归属

`source_catalog.catalog_directory` 按调用方 inventory 顺序分配 sourceId，
对公共文件及 `.at.at`、`.c.at`、`.rs.at`、`.py.at` 各自解析并保留所属逻辑模块。
`use`、`pub use` 和符号表导入保留原 AST 和来源，符号表按成员顺序形成逐成员路径。
`#in` 保留条件臂及其候选。公共无条件本包导入进入依赖图并检查缺失与环；
未选 provider、条件导入及外包依赖保留候选，由下游决定绑定。
可区分函数体依赖与值初始化依赖。名字绑定、条件求值、provider 选择及初始化环语义归
PLAN-1047/1048。后续代际和整机验收归 PLAN-1053/1054。

PLAN-1055 在共享条件循环规则中从组合 profile 选取一个 `cond` 表达式，保留 `body`
范围及缺条件诊断。AAC 和标量面的嵌入程序与当前 grammar 重新绑定。
组合 `aac` 面接受现有整数值实参的调用形状，实例化权威仍在后继阶段。

交付记录见 [PLAN-1046](../../plans/archive/1046-aac-syntax-source-and-modules.md)，
装配模型见 [ACE 标准库 context 装配](../stdlib/design/context-source-assembly.md)。

## PLAN-1068 增量（SD-AACCL-01）

- **`for <binding> in <collection>`（`aac` profile）**：`for-in-stmt` 的可迭代形状拆为独立 alt，保持 `range-for` 语义与既有 parse goldens 逐字节不变，CST 无损投影并保留绑定角色；非法形（缺 `in`、range 误用、绑定重名）在 source 阶段具名拒绝。
- **上下文相关 AGE 裸标签**：`spacer` / `divider` / `sep` / `outlet` 改为 `age-bare-*` 上下文名称（`role=bare-tag`），避免在 `aac` profile 下污染普通函数参数名（如 `std/text` `sep Str`）。
- **节点 arena 逻辑前沿回收**：`t` 节点池支持 `m_thi` + `node_slot` 复用与 `save/restore` 前沿回退，消除密集模块解析时的 `t.len() > 60000` 伪 `source.projection`。
- **文法数据确定性生成**：`aac/syntax/syntax_grammar_data.at` 必须由 `cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --output aac/syntax/syntax_grammar_data.at`（只读比对用 `--check`）从当前 `auto-source.at` 与 `auto-file-mode.at` 确定性生成纯 LF 输出，禁止手改数据文件；原 `tests/aac-syntax/src/bin/generate-grammar.rs` 已随 PLAN-1439 在 `aace-dev` 退役，手写参考前端继续保留可用。

## PLAN-1423 增量（SD-01，仅 `aace-dev` 研发线生效）

本节仅记录 `auto-lang/aace-dev` 研发线上 M4 L2 的双路前端装配与适配契约；`master` 与 M3/M3.5 候选入口保持不变。

- **双路模块身份与显式选路**：`aac/semantics/semantic_tree.at` 通过 `app.semantic_frontend` 适配层暴露 `active_frontend_id()`、`active_frontend_contract()` 与原签名不变的 `parse_semantic_source(...)`。
  - 默认手写路径（`aac/semantics/semantic_frontend.at`，`handwritten-auto-av`）：随 `semantic_modules()` 与 `gen1_modules()` 装配，保留 `SourceProfile::Aggregates` 与 `SourceProfile::Auto` 双车道兼容，无行为变更。
  - 显式生成路径（`tests/aac-syntax/aace_generated_frontend.at`，`generated-auto-av`）：按模块独立导入锁定版本（`auto-parser@2f7175c`，`tests/aac-syntax/fixtures/aace-frontend/scalar/manifest.json`）的五个未改生成文件（`aace_frontend_rt.at`、`aace_gen_kinds.at`、`aace_gen_lexer.at`、`aace_gen_parser.at`、`aace_gen_ast.at`），不展平、不装配任何手写 `syntax_*.at` / `source_ast.at`。
  - 禁止根据输入失败在两条前端之间切换或回退。
- **编译车道边界**：`auto-parser@2f7175c` 生成的五个模块使用 `for (cond)`、`else if` 与非入口函数借用 `str` 形参，目标车道为 `SourceProfile::Auto`（`bind_packages_auto` / `compile_package_product_auto`）。受限 `SourceProfile::Aggregates` 车道（`compile_assembled_aggregates_inputs`）会显式拒绝并报 `source.syntax`，不得静默绕过。
- **共享语义与下游入口**：`binding.at`、`numeric_literal.at`、`foreign_contract.at`、`facts_report.at`、`core_globals.at`、`core_hir.at` 经 `app.semantic_frontend` 引用 `flag_generated`、`format_text_flag`、`join_rows`、`str_to_bytes`，使两条前端共享同一套 `semantic_tree.at` 与 `binding.at::bind_source`。
- **32 函数门面与签名差异**：相对手写版，`project_format_text` 在 `aace-frontend/v2` 下已对齐为 3 参数；其余 11 项（`parse_cst` 9→7、`parse_cst_for_semantics` 12→8、`ast_kind_name` / `ast_kind_name_len` / `find_ast_kind` / `field_name` / `field_name_len` / `rule_name` 2→1、`ast_kind_is` / `field_name_is` 3→2、`n_rules` 1→0）因 AOT 省略运行期表参数而存在固定差异，并额外暴露 6 参 `parse_semantic_source` 与 `parse_semantic_source_host`。
- **跨页与拒绝码**：生成版内部采用 256 项分页，`aac/support/paged.at` 宿主采用 32768 项分页；`aace_generated_frontend.at` 在 `parse_semantic_source` 边界使用 `paged_check_layout`、`paged_from_host_checked` 与 `paged_to_host_checked` 校验并转换：
  - `-3`：资源拒绝（>524288 B 或解析步数/列表上限）
  - `-4`：非法 UTF-8（流式校验，无产物发布）
  - `-7`：语法错误或错误节点（保留原始诊断，`rows` 保持空）
  - `-8`：无损校验失败（`rows` 保持空）
  - `-9`：存储布局不兼容（非 32768 宿主分页或输出非空）
  - `-10`：生成前端契约版本/容量/标志/`mode` 不兼容（要求 `mode=0`、`contract=2`、`max_source_bytes=524288`、`page=256`、`host_page=32768`、`flag_generated=8`、`format_text_flag=16`）
- **实测范围与对照边界**：
  - **日常调试组 `ace-aac-frontend`**（内存 AV，18/18，`m4::frontend::*` 最高 `4.598s` / 门槛 `<= 10.000s`）：验证 `255/256/257/513` 跨页往返、非 32768 布局与非空输出缓冲拒绝（`-9`）、`mode != 0` 与契约/标志失配拒绝（`-10`）、非法 UTF-8 拒绝（`-4`）、30 行 AST 与 `DIAG 2 0 32 2` 逐字节一致、`bind_source` 原始表长度与摘要一致（`P=30 OK=1 B=0 D=90:2097589 U=30:3091598 M=0:7 E=0`）、`Rust`/`Handwritten`/`Generated` 三路 CST 0-Diff，以及独立 Rust 管线对 `fn main() int { return 2 + 3 * 4 }` 的受检执行 sanity check（`14`）。
  - **显式生成前端全链验证入口 `prepare-m4-generated`**（`--features m4-generated-driver`，`tests/aac-syntax/src/bin/prepare-m4-generated.rs` + `tests/aac-syntax/m4_generated_driver.at`）：在 AV（`PackageAvTarget::cold`）上装配 35 模块纯生成闭包（5 个未改生成模块 + `aace_generated_frontend.at` + 26 个真实 `core_hir.at` 闭包模块 + 数据模块，零手写 `syntax_*.at` / `source_ast.at`），产出与手写 `aac1053-compile.exe` 逐字节一致的 Checked HIR（`auto.hir.core.draft`）、280 字节 `abc`（`abc_blake3=110ecfaf0ca54cd46e4360fd617650394b93d68624df3169e16ccae7e9666ebb`）并经 `ace_av_core` 受检执行得 `14`，破损源码输出逐字节一致的 `ERROR source.syntax 0 0..32` 且不发布 HIR/ABC。
  - **已知限制**：`32767/32768/32769` 单块 `ListPush` 在 AV debug 模式下触及 `deep_size_capped` 二次开销（`>60s`），其全量往返由 Parser-021 Spark `--release` 证据（`47.84s`）单独记录；Windows/Aunix 复验交 `M4-W`/`M4-A`。

## PLAN-1424 增量（SD-01，仅 `aace-dev` 研发线生效）

本节仅记录 `auto-lang/aace-dev` 研发线上 M4 L3 的目录准入、插值原文范围与诊断坐标约定；`master` 与 M3/M3.5 候选入口保持不变。

- **统一单模块 512 KiB 准入与流式 UTF-8 校验**：`aac/source/source_catalog.at` 对齐 `aac/semantics/semantic_frontend.at`：
  - `catalog_directory` 改用 `app.paged_file.paged_read_file` 分块读取文件（移除平面 `std.file.read_bytes` 与 `paged_from_flat` 全文件拷贝）。
  - `catalog_file` 移除旧 `60000 B` 提前报 `MODULE_ERR UTF8` 限制，统一先检查 `paged_len(src) > 67108864 || paged_len(src) > 524288`（返回 `MODULE_ERR RESOURCE <name>`，对应语义入口 `-3`），再执行流式 `paged_utf8_valid(src)`（坏编码返回 `MODULE_ERR UTF8 <name>`，对应语义入口 `-4`）。
  - `catalog_file` 解析预算与语义入口统一为 `1073741824`，并将解析器资源拒绝码 `-2/-3/-4/-5` 统一归为 `MODULE_ERR RESOURCE <name>`。
  - `byte_text` 对超过 `32768 B` 的区间按 UTF-8 字符边界分块解码，避免平面列表溢出。
  - 任一文件失败立即返回 `MODULE_ERR ...`，不输出部分 `CATALOG` 结果。
- **格式插值投影与标志分离**：`catalog_file` 切换为 `parse_cst_for_semantics`，在 `assert_lossless` 通过后调用 `project_format_text` 再执行 `project_ast`，与语义入口共享同一原始片段范围和标志约定：
  - 合成 `__fstr` 调用节点保持 `flag_generated()`（`8`）。
  - 插值文本片段 `str-lit` 映射回原始正文半开字节范围并置位 `format_text_flag()`（`16`），不覆盖位 `8`。
  - 手写 `__fstr` 调用保留作者身份（`flags == 0`），语义层继续按普通用户函数绑定与降级。
- **诊断坐标与边界守卫**：`aac/source/source_position.at` 的 `diagnostic_positions` 增加 `length < 0 || length > paged_len(bytes) || paged_len(diagnostics) % 4 != 0` 失败即拒（返回 `POSITION_ERR`）；跨 `32768 B` 分页边界的中文、表情与 CRLF 坐标及 UTF-16 代理对中点向下取整规则与 Rust `LineIndex` 一致。
- **跨平台验证边界**：日常组 `ace-aac-frontend` 中 `m4::source_map::*` 在 AV 上验证流式 UTF-8、坐标守卫、插值捕获与标志交换负控（5 例均 `<= 1.0s`）；`59999..524289 B` 实文件 `catalog_directory`、`semantic_driver`（含 Checked HIR 与文本值）、跨页坐标及错配分隔符增量修复在 Spark Linux ARM64 上由 `prepare-native`（已按 `cfg!(windows)` 兼容 Linux 目标与链接参数）制备的原生 ELF 实跑通过。Windows/Aunix 复验交 `M4-W`/`M4-A`。

## PLAN-1427 增量（SD-01，仅 `aace-dev` 研发线生效）

本节仅记录 `auto-lang/aace-dev` 研发线上 M4 多配置生成前端的装配、校验与语法观察约定；`master` 与 M3/M3.5 候选入口保持不变。

- **冻结的多配置生成包**（`tests/aac-syntax/fixtures/aace-frontend/`，`auto-parser@2f7175cc5a991e90c59af199207451ae7d5a09db`，`grammars/auto-source.at` SHA-256 `f5d5b424…a988`）：除既有 `scalar` 外固定六组必需配置与一组普通 Auto 对照，各自五文件未改生成物、逐文件字节数与 SHA-256 记录在 `profiles.locked.json`：
  - `auto`：`auto-source/auto+auto-file-mode`，`GrammarId f4c22ff5…`，`source_hash f8d2f63a…`，domain `bcaa8104…`
  - `auto-plain`：`auto-source/auto`（无 Overlay 对照），`GrammarId edab9c30…`，`source_hash e4d16f72…`
  - `aac`：`auto-source/aac`，`GrammarId 63e783c0…`，`source_hash b27454d0…`
  - `config-document`：`auto-source/config-document+auto-config`，`GrammarId 130f7519…`，`source_hash 7153d50b…`
  - `age-h0`：`auto-source/age-h0+auto-age`，`GrammarId 15b9c30e…`，`source_hash 4780a8d1…`
  - `age-component`：`auto-source/age-component+auto-ui-component`，`GrammarId e7c37b71…`，`source_hash 73643a5e…`
  - `age-package`：`auto-source/age-package+auto-ui-component`，`GrammarId 1a2e1a2b…`，`source_hash a42d2c5f…`
- **装配端预校验**（`tests/aac-syntax/src/m4_profiles.rs`）：以调用方锁定的生成器 banner、语法源摘要、profile、有序 Overlay、角色映射（domain）摘要、`GrammarId`、contract（`aace-frontend/v2`）、codec（`v6`）、页宽（`256`/`32768`）、`max_source_bytes 524288` 及五文件清单为独立预期；对实际装入的模块字节与名称逐项校验。缺件、多余/重复、单字节漂移、错代、错 profile/Overlay/domain 摘要、错包整包替换、模块互换（`self-declared file` 检查）与自带清单替换在编译前具名拒绝。五模块始终走真实 `use app.aace_*` 包导入，不展平、不拼装 Rust AST、不手调生成文件、不加载手写语法表。
- **可重放装配命令**：`cargo run --offline -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile -- <config> <new-absolute-out-dir>`（`config ∈ scalar|auto|auto-plain|aac|config-document|age-h0|age-component|age-package`）。输出五模块副本、装配写入的 `profile_identity.at`（实际校验后的身份：config/profile/generator/grammar 摘要/GrammarId/source_hash/domain_hash/overlays/modules_digest/版本/页宽/计数）、`semantic_frontend.at`、`semantic_tree.at`、`paged.at` 及 `manifest.json`（`schema=m4-aace-frontend-assembled/1`）。
- **Auto 可读身份与查询接口**（`tests/aac-syntax/aace_generated_frontend.at` 与 `app.profile_identity`）：
  - 身份：`app.semantic_frontend` 暴露 `frontend_id()`、`frontend_contract_version()`、`frontend_page_elems()`、`frontend_host_page_elems()`、`frontend_max_source_bytes()`、`frontend_grammar_name()`、`frontend_domain_map_hash()`、`frontend_codec_version()`、`frontend_overlay_count()`、`frontend_n_domain_roles()` 与 AST/字段访问器；`app.profile_identity` 暴露 `config_name/profile_name/generator_commit/grammar_source_sha256/grammar_id/source_hash/domain_map_hash/overlay_list/modules_digest/contract_version/codec_version/internal_page_elems/host_page_elems/max_source_bytes`。
  - 规则与种类查询：`frontend_n_rules(pg)`、`frontend_rule_kind(r)`、`frontend_rule_kind_base()`、`frontend_rule_name(pg,r)`、`frontend_rule_name_len(pg,r)`、`frontend_rule_name_is(pg,r,s)`、`frontend_find_rule_kind(pg,name)`、`frontend_n_tokens(pg)`、`frontend_token_kind(t)`、`frontend_token_kind_base()`、`frontend_token_name(pg,t)`、`frontend_token_name_len(pg,t)`、`frontend_token_name_is(pg,t,s)`、`frontend_find_token_kind(pg,name)`、`frontend_n_fields(pg)`，覆盖 `aac/semantics/domains/domains.at` 对 `n_rules/rule_kind/rule_name` 的使用形态，避免下游另造语法表。
- **严格检查与容错语法观察共用同一解析结果**：`frontend_parse_core` 统一执行 mode/契约/页布局/512 KiB/UTF-8 校验与 `parse_cst_for_semantics`，两条入口只分叉发布策略：
  - 严格 `frontend_parse_semantic_source(pg, mode, src, id, origin, rows, diagnostic, firsts, nullable)`：保持 `-10`（无效 mode/契约）、`-9`（布局/非空输出）、`-3`/`-4`/`-8`，诊断非空或存在错误节点返回 `-7` 且 `rows` 保持空（无 Checked HIR 发布）。
  - 容错观察 `frontend_observe_semantic_source(pg, mode, src, id, origin, root_out, trees, edges, decls, rows, diagnostic, captures)`：同源同解析，保留错误节点和原位置，返回 AST 行数并交付 CST/10 列 AST/原始诊断/捕获/来源。
  - 读取与渲染接口：`frontend_cst_canonical/frontend_cst_*`（8 列 CST 访问器）、`frontend_ast_canonical`（10 列 AST）、`frontend_render_diagnostics`（4 列原始诊断）、`frontend_extract_domain_role_rows` + `frontend_domain_roles_canonical`（5 列领域角色行）。
- **1426 身份对齐**：装配检验并随 `profile_identity` 输出的 `overlay_list/generator_commit/modules_digest/source_hash/domain_map_hash/profile` 字段供下游按 1426 `aac/store/store.at::frontend_identity_key` 与 `overlay_order_digest` 的六轴约定组装/复用身份；本计划不修改 1426 的 store/query 代码与语义，二者的组合消费由下游消费者验收。
- **实测范围与边界**：Spark Linux ARM64 上 `m4::generated_profiles::*` 14 例（`v01_profile_*` 8 例逐配置真实装配与独立 Rust 参考的 CST/10 列 AST/诊断/位置 0-Diff、`v01_scalar_abc_execution_14_preserved`、`v01_scalar_comparator_three_way_parity`、`v02_profile_switch_and_switchback_reproduces_identical_result`、`v02_wrong_selection_tamper_and_missing_import_rejected_before_compile`、`v03_strict_and_tolerant_separation_and_repair`、`v03_invalid_mode_keeps_minus_10_and_observation_rejects_nonempty_buffers`），单例均 `<= 10s`；原 `prepare-m4-generated` scalar 全链复放一致（`module_count=35`、`abc_bytes=280`、`abc_blake3=110ecfaf…6ebb`、`exec_result=14`、`bad=ERROR source.syntax 0 0..32`）。Windows/Aunix、真实 GUI 宿主及下游目录/角色/事件消费分别归 `M4-W`/`M4-A` 与 1428～1432。

## PLAN-1428 增量（SD-01，仅 `aace-dev` 研发线生效）

本节仅记录 `auto-lang/aace-dev` 研发线上 M4 生成式工程目录、插值与跨模块编译约定；`master` 与 M3/M3.5 候选入口保持不变。

- **同一生成配置驱动工程目录与下游检查**（本节锁定值 `auto-parser@8125b5c` 取代 PLAN-1423/1427 各节记载的历史锁定值）：`aac/source/source_catalog.at` 改为 lane-neutral，经 `app.semantic_frontend` 的 `frontend_catalog_program`/`frontend_parse_profile_source`/`frontend_ast_report`/`frontend_ast_stride` 访问前端，不再直接导入 `app.syntax_*` 或 `app.source_ast`；手写与生成两条前端分别实现同一适配契约（`frontend_format_mode`、`frontend_catalog_program`、`frontend_program_ok`、`frontend_ast_report`、`frontend_parse_profile_source` 及规则/类型查询）。
  - `catalog_directory` 按调用方 inventory 顺序分配 sourceId，以 `paged_read_file_capped` 流式读入（>524288 B 或读取超限返回 `MODULE_ERR RESOURCE <name>`，坏编码返回 `MODULE_ERR UTF8 <name>`），缺失与环分别报 `MODULE_ERR MISSING`/`MODULE_ERR IMPORT_CYCLE`。
  - 新增工程级入口 `catalog_project(profile, package, directory, inventory, out_src, out_ast, out_bases, out_roots, out_modules, out_files, out_imports, out_import_text) Str`：按同一 profile、同一未改源码与同版生成包一次读入全部模块，保留模块名、文件 ID、导入边、声明、字节基址与 AST 行基址；`out_files` 为 6 列行 `[source_id, kind, byte_base, byte_len, row_base, row_count]`，`out_imports` 为 8 列行含 `path`/`target_module` 文本偏移。任一模块失败时所有输出缓冲保持不变并返回 `MODULE_ERR ...`（不发布部分工程）。
  - 文件身份与位置接口（交 1431）：`catalog_file_identity(files, inventory, package) Str` 逐行输出 `FILE id name provider package.module byte_base..byte_end row_base..row_end`；`catalog_locate(files, inventory, ast, row) Str` 将工程行号还原为原文件相对位置 `id name start..end`（行号越界或未知文件返回 `LOCATE_ERR`）。
- **生成路径的真实格式捕获、原文投影与标志**：生成适配器 `aace_generated_frontend.at` 的 `frontend_parse_core` 只做校验与 `parse_cst_for_semantics`；严格入口先 `assert_lossless` 再在捕获非空时 `project_format_text`（顺序与手写版一致），容错观察同源保留错误节点与位置。生成包（锁定于 `auto-parser@8125b5c` T-04b，见 `tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json`）提供真实片段捕获：插值文本片段 `str-lit` 半开范围映回原始正文并置位 `format_text_flag=16`，合成 `__fstr` ident 为 `flag_generated=8`，手写 `__fstr` 保持 `flags=0`；诊断（含错配分隔符）保留原字节切片。
- **512 KiB 上限与贴 EOF 分块解码**：`semantic_tree.at::span_text` 与 `source_catalog.at::byte_text_range` 的分块 UTF-8 解码在 `chunk_end >= end` 时钳制到 `end`（不再越界一字节）；`paged.at::paged_utf8_valid` 对 `b0 < 0` 直接拒绝；`source_position.at` 的 `position_report`/`diagnostic_positions` 对越界长度返回 `POSITION_ERR`。`syntax_fstr.at` 移除 `65536` 扁平上限，仅按调用方 `slots` 与分页预算准入。
- **两文件跨模块编译（AV 实测）**：两文件工程（`main.at` `use ws.util.hello` + `util.at` `pub fn hello() int`）经生成 catalog/适配器、`build_child_index`、`bind_source`、`infer_source` 与 `checked_core_atom(control=4)` 产出 base MIR/ABC；改被调返回值 1→9 时执行值随之变为 9；坏被调（`nosuch`）在 `util.at` 原文精确位置拒绝（`ERROR bind.unresolved 1 util.at 28..34`）且不发布 ABC；修复后恢复绑定 1。手写前端对照同值。
- **原生 ARM64 验证**：`tests/aac-syntax/src/bin/prepare-m4-project.rs`（feature `m4-generated-driver`）构建只含生成五模块 + 适配器 + 目录/位置的最小原生驱动，覆盖 59999/60000/60001/204800/524288 B 完整解析与位置、524289 B `RESOURCE`、页边坏 UTF-8 `UTF8`、32768/65536 B 贴 EOF 分块解码（EOF 处中文 `tail=20013`）跨页（33,091 B，捕获落于 32,768 B 页界之后）、>64 KiB（66,040 B，捕获 `66004..66010`/`66017..66023`）与 512 KiB（524,288 B）含 `f"..."` 的完整解析（生成原生驱动 `rc=66 caps=2 diags=0`，无扁平上限）。

## PLAN-1438 增量（SD-01，仅 `aace-dev` 研发线生效）

本节记录 `auto-lang/aace-dev` 研发线上 `prepare-m4-profile` 的外部受检五模块目录装配与落盘重开契约；保留原两参数夹具模式与 PLAN-1439 的 `aac-grammar-table` 手写表重建路径，`master` 与 M3/M3.5 候选不变。

- **显式外部目录入口**：`prepare-m4-profile <config> <new-absolute-output-dir> [--bundle <absolute-bundle-dir>]`。
  - 省略 `--bundle` 时保留旧两参数行为（读取仓内锁定夹具）。
  - 指定 `--bundle <absolute-bundle-dir>` 时经 `read_external_bundle_dir` / `external_profile_files` 读取：要求绝对路径、真实目录（拒绝符号链接），目录成员必须且仅包含五个常规文件（`aace_frontend_rt.at`、`aace_gen_kinds.at`、`aace_gen_lexer.at`、`aace_gen_parser.at`、`aace_gen_ast.at`），拒绝子目录、符号链接、缺失模块及任何多余条目（含自带 `manifest.json`）。
  - `validate_profile_files` 在字节长度与 SHA-256 核验前显式拒绝含 `\r`（CRLF）的模块（具名报错含 `CRLF` 与 `byte drift`），对照独立锁验证 40 个文件、横幅、`GrammarId`、领域映射摘要、有序 Overlay、页宽与合同版本。外部模式失败绝不静默回落至仓内夹具。
- **原子发布与拒覆旧产物**：`publish_assembled_profile` / `publish_assembled_profile_with_hook` 在创建暂存目录前先核验输出目录不存在并完成全部输入校验；写入同级隐藏暂存目录（`create_new` + `sync_all`），通过发布前检查后再一次性 `rename` 至目标目录；任一阶段失败均清理暂存目录，不覆盖既有产物，也不留可被当作成功的新目录。
- **纯磁盘重开校验**：`reopen_assembled_profile(expected_config, assembled_dir)` 要求精确 10 个常规文件（9 个闭包模块 + `manifest.json`），全部从磁盘重读（不调用夹具读取器），对照独立锁复验 5 个生成模块并逐字节/SHA-256 复验 `paged.at`、`profile_identity.at`、`semantic_frontend.at`、`semantic_tree.at` 与 `manifest.json`；任何缺件、篡改或多余成员均在 AV 执行前具名拒绝。
- **实跑消费与区别**：`tests/aac-syntax/tests/m4/generated_profiles.rs` 的 8 个 `v01_external_reopen_*` 与 `v01_external_reopen_auto_plain_distinguishes_script_from_auto` 均通过 `reopen_assembled_profile`（支持 `M4_EXTERNAL_ASSEMBLED_ROOT` 直接消费 CLI 输出）实跑 AV 并对照独立 Rust 参考 0-Diff；确认 `auto`（`auto-file-mode`，266 规则）与 `auto-plain`（无 Overlay，263 规则）严格区分。

## PLAN-1440 增量（SD-01，仅 `aace-dev` 研发线生效）

本节把 [1431](aac-incremental-driver.md) 的工程诊断由测试内投影改为生成版的独立检查请求、响应和失败边界；`master` 与 M3/M3.5 候选入口不变，编辑器接入由 UI 仓另案验收。运行说明见[工程只检查入口](../../guides/m4-project-check.md)。

- **独立命令**（`tests/aac-syntax/examples/m4-project-check.rs`，一进程一请求，可独立于长寿命会话使用）：
  - `prepare --out <新目录>` 把生成版闭包（1431 工程闭包 + `check_response.at` + 驱动入口）编译为 ABC 单元并落盘 `units.bin`、`MANIFEST`、`IDENTITY`。生成包身份为 blake3(`m4pc/frontend/1|` + 清单)，清单绑定闭包源码身份（逐模块名称、长度、内容的 blake3）与全部单元字节；逐单元记录 owner schema 与模块，不假定所有单元同 schema（当前生成包的 4505 个单元均为 `auto.mir.av-closures/1`）。
  - `check --frontend <目录> [--snap-root <目录>]` 先核对目录身份与清单（`frontend-missing`、`frontend-corrupt`），读入并按名称拒绝请求，再加载单元、核对工具内嵌源码与清单一致（`frontend-stale`），按请求物化私有快照目录、运行、无论成败都删除。被检查的用户程序不执行。
- **请求**（标准输入）：`M4PC/1 request <n>` + 恰好 n 字节的转义记录（`\\`、`\t`、`\n`、`\r`）。固定请求版本、请求号、包、入口、配置标识、生成包身份、文档数与每个文档的名字、内容版本、打开代和原文字节。校验重复的文档与字段、越界版本与打开代、非纯文件名、未知字段、坏转义、缺件、入口不在清单、未知生成包与限额（文档 ≤ 64、单文件 ≤ 512 KiB、总量 ≤ 4 MiB、请求体 ≤ 8 MiB）。可选 `probe` 对真实诊断行做故障探针，供接收方验证拒绝分支。
- **Auto 投影**（`aac/source/check_response.at`）：从 `project_check` 的实际文件表、源码、AST 与原始行提取稳定字段——阶段、代码名、来源类、文件内半开字节区间（合法 EOF 空区间）、原文切片、所在顶层声明的种类与区间。校验文件边界与字符边界；不能定位的行保留阶段与代码并给出原因（`UNKNOWN-FILE`、`UNKNOWN-ROW`、`OWNER-MISMATCH`、`BAD-BOUNDARY`）。不解析 `diagnostic_report`，不据错误字符串猜位置。`unlocated_record` 为只交字符串的生产者提供显式的无位置记录；本入口的驱动未调用它，留待后续生产者接入。`documents_key` 或 `snapshot_key` 任一为空时整份响应为具名失败。
- **共享分类器**（`aac/source/project_diagnostics.at`）：新增公开的 `row_refusal`、`refusal_name`、`refuse_*` 与 `related_row`，`project_row` 与 `related_declaration` 改用同一实现；报告文本与 1431 一致。
- **驱动**（`aac/driver/project_check.at`）：只接生成 `aac` 包，经环境接收快照目录与请求身份，调用 `project_check` 后把载荷写入独立文件，由宿主成帧；载荷不与日志混合。
- **响应**（标准输出只有一帧）：`M4PC/1 <ok|failed|rejected> <代码> <n> <blake3>` + n 字节载荷 + `M4PC/1 end <摘要前 16 位>`。退出码 0 / 2 / 3。三类结果可区分：
  - 传输错误：没有帧、帧头损坏、长度不足、摘要不符、缺尾行、尾行后还有字节、退出码与帧不一致。
  - 检查失败：`failed` 帧——工具自身出错（`check-error`）、生成版硬失败（如关闭被导入文档，`check-failed`）、Auto 载荷与请求对不上（`payload-*`）。
  - 空结果：`ok publish`，零诊断，用于清空；有诊断为 `ok diagnostics`。
- **接收规则**：已取消则不发布也不清空；帧必须完整且退出码一致；响应的受影响文档集须等于当前打开的文档集并逐个核对版本与打开代（入口不符 `StaleEntry`，其余 `DocumentsChanged`）；配置与生成包须与当前一致（`ConfigChanged`、`FrontendChanged`）；每条诊断须落在受影响文档上。通过后受影响的每个文档写入新计数，0 即清空；任一步不通过，已发布内容原样保留。
- **不提供**：声明索引、测试发现、事件检查、通用编译。既有 `check_ace_project` 等入口保持原职责。
- **实测范围**（Spark Linux ARM64，2026-12-24）：独立进程消费真实未保存输入，坏依赖在 `util.at` 的 `28..34` 给出 `bind.unresolved`，中文、表情与 CRLF 之后为 `44..50`；修复版为 `ok publish`；反序、依赖单独变更、关闭重开、换配置、换生成包、取消、工具非零退出均不发布也不清空。单次 `check` 约 4.2 s（加载约 0.5 s，其余为生成版在 AV 上的真实检查）。未验 Windows、Aunix 与真实编辑器宿主。

## PLAN-1442 增量（SD-01，仅 `aace-dev` 研发线生效）

本节把 PLAN-1438 的仓内落盘重开约定扩展为最小离线 SDK 交付与独立消费/回退契约；仅 Spark Linux ARM64 研发范围生效，`master` 与产品线（Windows、Aunix）不变，跨端重建交 M8.5。

- **打包与运行工具**（`tests/aac-syntax/examples/m5-frontend-sdk.rs`）：`package` 复用 1438 `publish_assembled_profile` 校验并落盘原始十文件闭包，再把工具、`template/` 消费模板、运行说明与 `manifest.m5sdk` 写入独立交付目录；`verify`、`parse`、`reference` 分别负责接收校验、运行时源码解析与 Rust 语法运行时独立对照，`deps`/`version` 报告工具运行库与版本。打包暂存后原子发布，绝不改写闭包、夹具或原始生成包；交付工具在打包阶段去除调试符号，清单绑定实际交付字节。
- **外层清单与独立传递**：`manifest.m5sdk` 为固定行格式，声明 SDK/工具版本、配置/profile/Overlay、生成器与来源提交、独立锁摘要（`tool_lock_sha256`、`generator_lock_sha256`）、构建机/运行宿主/目标、所需系统库、工具摘要、闭包十文件清单与树摘要、模板树摘要及说明摘要。生产侧把同一清单另行写到交付目录之外的 `--trusted-out`；接收端必须使用外部受信清单，禁止仅凭包内自报身份通过，且外部清单位于 SDK 目录内时拒绝。
- **接收预检（消费端与工具双侧）**：标准库 Rust 消费模板 `tests/aac-syntax/fixtures/m5-sdk-consumer/` 不依赖任何外部 crate，复制到空白目录后可在空 `CARGO_HOME`、独立 `CARGO_TARGET_DIR` 下离线锁定构建。消费端在启动已安装工具前核对宿主/目标、声明的系统运行库文件、包清单与外部可信清单逐字节一致、工具 SHA-256/字节数及闭包精确文件集与逐文件摘要；默认按 `installed/<active>` 选择版本，`--version <candidate>` 仅对当前进程选择旁路版本预检而不改 `active`，随后按相对路径调用工具。工具端再次核对宿主/目标、实际运行库与清单一致、工具版本/摘要、运行中可执行文件摘要、包清单、模板树、说明、闭包经 `reopen_assembled_profile` 对内部 PLAN-1438 锁复验并比对身份字段；配置、profile、Overlay、host、目标、工具版本、清单或模块不符均在使用前拒绝（消费端具名代码或工具侧具名细节）。
- **运行时源码与结果**：`parse` 在预检后读取消费方运行时提供的绝对于文本文件（拒绝符号链接、非 UTF-8 与超过 512 KiB），以真实生成闭包装配 AV 驱动，输出 `IDENTITY|`/`LOCKED|`/`STRICT|`/`OBSERVE|`、规范化 `CST`/`DIAGS`/`AST` 及 `ROLES|`/`QUERY|`，并记录 `LOADED|` 工具、清单、受信清单、闭包及逐模块实际路径与摘要；`reference` 输出同版式 CST/DIAGS/AST 供独立对照。坏输入保留错误节点与实际诊断位置，严格路径返回拒绝码；`auto`（含 `auto-file-mode`）与 `auto-plain` 对同一 `#[script]` 源显示 `file-mode-item` 差异。
- **更新、回退与保留**：接收端用 `--version <candidate>` 在旁路版本目录预检候选 SDK，`active` 保持旧版不变；只有通过后才切换 `active`，坏候选不得影响当前可用版本。切换成功后回退旧 `active` 必须复现初次结构与诊断（含合法与坏输入的诊断）；原始十文件闭包目录和已安装旧版本保持不改写。`verify.sh` 以独立命名 case 覆盖 V-01/V-02/V-03（含被禁止路径访问检查、同名异实现工具、篡改模块并重写内层清单、错宿主、缺运行依赖、移除安装工具但原路径存在），各 case 以独立消费进程运行。
- **交付与范围**：交付布局分离 `tool/`、`closure/`、`template/`、`README.md` 与 `manifest.m5sdk`；说明记录最小配方、实际字节数、失败分类及 Windows/Aunix 缺少的本机工具与 M8.5 重建步骤。失败分类包括 `manifest-mismatch`、`host-mismatch`、`unsupported-tool-version`、`missing-runtime-dependency`、`tool-missing`、`tool-sha-mismatch`、`closure-missing`、`closure-entry-mismatch`、`closure-module-missing`、`closure-sha-mismatch`、`trusted-not-absolute`、`trusted-inside-sdk`、`trusted-missing`、`active-missing`、`active-invalid`、`sdk-root-missing`、`sdk-root-invalid`、`closure-invalid`、`closure-module-invalid`、`tool-failed`、`tool-output-invalid`、`usage`；工具侧配置/profile/Overlay/模板/README 拒绝以 `tool-failed` 具名细节回传。仅 Spark Linux ARM64 实测；不声明 Windows、Aunix 或产品线装载结论。

## PLAN-1451 增量（SD-01，仅 `aace-dev` 研发线生效）

本节把八配置锁与独立角色样本的当前生成器锁定扩展到可核对的同版准入、纯磁盘重开、失败保旧与整包回退契约，取代 PLAN-1423/1427/1428/1429/1438/1442/1444 各历史节记载的当前锁定值；历史节保留原交付时的提交。运行说明见[生成器同版重锁与回退](../../guides/m4-generator-relock.md)。仅 Spark Linux ARM64 研发线生效，`master` 与产品线（Windows、Aunix）不变。

- **采用版本与来源**：当前锁定生成器为 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`（`main`，含 Parser-027 候选 `64219b2` 及其实现 `2d96747`；范围内 `64219b2` 与 `c72274c` 生成器文件同对象 `2888a2ab5207…`，Python 重放与离线构建均确认八配置与六角色样本逐字节相同）。生成器修订 `v3-inc-diags-host-output`，生成横幅仍为 `auto-parser 0.1.0 --target aace-frontend`，契约 v2、codec 6、内部页宽 256、宿主页宽 32768、源上限 524288 B。文法源 `grammars/auto-source.at` SHA-256 `f5d5b424d6fb9820…a988`，四个 Overlay 与各配置 GrammarId/领域映射摘要不变。
- **历史来源更正**：原锁八配置由 `8125b5c`（生成器对象 `4cc6b0b8…`，`v2-fstr-capture-t04b`）生成并逐字节复现 40/40；PLAN-1429 报告的 `2f7175c` 实际生成 `v2-fstr-capture` 之前且缺 `format_mode`，不能复现六份角色样本；实测以 `dfbe052`（生成器对象 `f5957ac2…`，`v2-fstr-capture`；与 `288c0bc` 同对象，后者未单独构建）重建六样本，30/30 文件（6 包×5）逐字节一致。`6ca4374` 与原锁生成器对象相同但 core 有变化；`2f7175c` 的 CRLF `--check` 负控不拒绝，不纳入采用。所有对照提交、二进制摘要与命令保留在归档计划 §9。
- **同版重建范围**：八个配置（`scalar`、`auto`、`auto-plain`、`aac`、`config-document`、`age-h0`、`age-component`、`age-package`）按原 profile、有序 Overlay 与文法生成，各做两次独立目录并逐字节一致；`tests/aac-syntax/fixtures/aace-frontend/` 40 份生成物、`profiles.locked.json`、`scalar/manifest.json` 与 `tests/aac-syntax/src/m4_profiles.rs` 同步重锁为 `c72274c` 的结果（GrammarId 与领域映射摘要不变，`source_hash` 与文件字节摘要更新；无手改生成源码）。六个独立角色样本（`conf-a`/`conf-b` 用 `--domain-map cfg-roles-a/b.json` + `auto-config`，`cus-a`/`cus-b` 用自定义文法 `custom-ui2.at` + `custom-ui2-a/b.json`，`ui-component` 用 `--domain-map ui-component-roles.json` + `auto-ui-component`，`mini-age` 用 `--dialect`）同版重建并重锁于 `tests/aac-syntax/fixtures/aace-domain-rows/` 与 `tests/aac-syntax/tests/m4/domain_rows.rs`；原旧包仅作具名历史对照，不计入当前验收。
- **同版准入与拒绝**：八配置 `validate_profile_files` 在编译前按独立锁核对五文件集合、字节数、SHA-256、横幅 `file`/`generator`/契约/codec/文法/GrammarId/Overlay 顺序/domain 摘要/`source_hash` 与 kinds 计数；角色样本 `validate_custom_bundle` 按逐文件字节/SHA 锁核对并检查横幅 `file`/契约/codec/文法/GrammarId/domain 摘要/`source_hash`、Overlay 跨模块一致与 kinds 计数（不校验横幅 `generator` 字段，也未把 Overlay 顺序与独立锁对照；角色包由逐文件字节/SHA 锁保护）。两者对缺件、多件、重复、CRLF（八配置 profile 校验显式具名拒绝，角色锁按字节差拒绝）、单字节漂移、换模块或自报清单均具名拒绝；旧锁整包在新锁下以 `SHA-256 drift` 拒绝，绝不按同 GrammarId 或旧样本通过推定等价。
- **发布、重开与回退**：`prepare-m4-profile` 只向新绝对目录发布，`publish_assembled_profile` 原子暂存后一次 rename，失败清理且不覆盖既有完整包；`reopen_assembled_profile` 纯磁盘核对十文件闭包与身份后重开。迁移时先保留上一完整包并在该包自己的树/锁下重开确认结果身份，再采用新包；新锁拒收旧包、旧包文件不被改写。同时保留本地生成器/夹具，不在采用前改写任何公共默认入口。
- **增量诊断与宿主输出**：同源 V-04 实测原锁在新增词法错误编辑上 `MATCH 0`（增量报告不含词法诊断）且头字段 `2147483648` 触发 AV `trap:Overflow`；采用版本在保留前缀错误、删除错误、新增错误与后缀偏移四类编辑上 `MATCH 1` 且 `aace_incremental_diag_report` 的 FRESH/INC 诊断逐行一致，越界编辑头返回 `BAD_BOUNDS`，`aace_host_semantic_dump` 宿主输出与内部入口元素一致（`same=111`、布局 `0,0,0`），坏页/预填输出发布返回 `-1` 且无半包。
- **验证与范围**：Spark Linux ARM64 上 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`（`gate_passed=true`）、`--bundle` 外部装配与磁盘重开（8 配置 + 2 负控 11/11）、`m4-project-check`（15/15 与外部独立进程请求）、`m5-frontend-sdk`（10/10 与 20 个独立消费 case）、`m5-frontend-cache`（15/15）均通过；新增 V-04 用例单测 0.030 s。Windows/Aunix、真实 UI/LSP 宿主与 M8.5 未验，交 1452、1453、1454。

## PLAN-1454 增量（SD-01，仅 `aace-dev` 研发线生效）

本节修订上方 PLAN-1440 / 1431 契约中 `m4-project-check` 写死 `aac` profile 且不做事件实参检查的行为；`rules-v1` 的帧格式、退出码、接收规则与既有用例不变。运行说明见[工程只检查入口](../../guides/m4-project-check.md)。

- **配置表与绑定**（`tests/aac-syntax/examples/m4-project-check.rs`、`aac/driver/project_check.at`）：`prepare --out <新目录> [--config <标识>]`（默认 `rules-v1`）按 1429 锁定 profile 建包：`rules-v1` → `aac`、`rules-age-component-v1` → `age-component`、`rules-age-package-v1` → `age-package`。`MANIFEST` 新增 `config\t<标识>` 行（缺行兼容视为 `rules-v1`），宿主经 `AAC1440_PROFILE` 将对应 profile 传给 `project_check`。
- **物化前具名拒绝**：请求 `config` 不在上表时返回 `rejected config-unknown`（退出码 2），与生成包 `MANIFEST` 的 `config` 不符时返回 `rejected config-mismatch`（退出码 2）；两者均在加载单元和物化快照之前拒绝，不运行检查。`prepare` 遇未知配置同样以 `config-unknown` 失败且不创建输出目录。
- **事件程序门与逐条发送实参类型检查**（`aac/source/project_diagnostics.at`、`aac/semantics/domains/domains.at`、`aac/hir/checked_event.at`、`aac/source/check_response.at`）：
  - 在绑定前对全部组件节点运行共享声明审计（`domain_event_refusal_rows`）和处理器派发门（`checked_event_handler_rows`），结果行在绑定或类型推断失败时仍保留。对于 `age-on-widget-handler`，`checked_event_handler_rows` 仅补发声明审计未覆盖的不可用载荷（`-2`）与预算耗尽（`-3`），避免同一处理器消息被重复拒绝。
  - 类型推断通过后，对全部组件节点的每条作者发送运行 `checked_event_send_rows`（共享 `domain_check_dispatch` 与 `checked_event_dispatch_type`），拒绝对定位到出错实参自身（未知消息定位在消息 token）的字节区间。
  - 结果行新增 `CHECK event <n>`（映射为 `diagnostics` 状态，不可发布）；整型码范围 `101..107` 与绑定/类型检查码互不重叠，对应 `source.age.msg-unknown`、`source.age.component-event`、`source.age.handler-parameter-type`、`source.age.msg-duplicate`、`source.age.component-unsupported`、`source.type-mismatch`、`domain.budget`。类型不符与处理器形参类型不符归 `ordinary` 阶段，其余结构拒绝归 `domain` 阶段。
- **范围边界（r3 裁定）**：组件配置的事件检查覆盖 1429/1451 锁定 `age-component`、`age-package` profile 可接受的 AGE 组件写法。仅 Gen1 手写 `aac` 文法接受的写法（如组件旁 `type` 记录声明、`child { onclick: … }`、`if` 表达式作发送实参）继续由 1450 `m4-checked-events` 验收，差异见 `D-M4-1454-LOCKED-PROFILE-SUBSET`。
- **兼容与重制备**：因 `project_diagnostics.at` 引入 `domains.at` 与 `checked_event.at`，且两者同属 `semantic_modules()`，源码闭包改变；旧 `m4-project-check` 前端目录须重新 `prepare`，Gen1 `debug`/`release` 亦须在合入前按新指纹重建并复验。

## PLAN-1459 增量（SD-01，Spark Linux ARM64；经 PLAN-1455 合流后随 `master` 生效，产品默认 RACE 不变）

本节把 PLAN-1442 离线 SDK 契约中的“独立安装与独立缓存”扩展为版本更新、恢复与跨进程缓存的联合准入：消费者不仅要知道安装的是哪一代，还要知道实际解析结果来自哪一代的缓存记录。离线升级、恢复与 1461 交接的步骤见交付包内 `template/README.md`。

- **“版本”的含义**：一代交付即受信 `.m5sdk` 清单钉住的一套生成前端——`config`、`profile`、`overlays`、`generator_commit`、`source_hash`、`modules_digest`、`tool_sha256`、宿主与目标。SDK 框架版本 `m5-sdk/1` 与工具版本 `m5-sdk-tool/1` 不随代变化。A、B 两代的可核准差异必须来自各自独立打包、独立受信的交付；只改版本字符串或手改清单不构成升级。同配置更换生成器需要第二个获准生成器来源，PLAN-1459 未验，交 PLAN-1461。
- **缓存入口**：交付工具 `parse --sdk … --trusted … --source … --cache <绝对目录>` 先完成与无缓存时相同的校验（宿主、目标、运行库、运行中工具摘要、包清单与外部受信清单逐字节一致、闭包内层锁），再调用只读内嵌的 PLAN-1444 入口（`aac/store/frontend_cache.at` 准入、`store/query/digest` 支持模块与 1444 驱动；这些源码由受信清单中的工具 SHA-256 绑定）。缓存前端在进程内按已验闭包编译一次。物理层为独立命名空间 `ac1459-sdk-cst/v1`，每个运行时源输入一个槽位（`project=m5sdk/1459/<input_digest>`），记录格式、键域与准入码沿用 PLAN-1444；工具轴附交付工具摘要。
- **命中判据**：槽内记录交给真实准入，仅当 `admit_code=0` 且生产者未被调用（`producer_calls=0`）才算命中。另一代发布的记录被拒绝（前端不符为码 8 并给出原始轴；构建、工具、目标轴为 9，过期为 10），绝不当成本代结果使用。完整性校验先于身份校验：被改动的记录按损坏拒用。带诊断的输入永不入缓存，工具报 `action=direct` 并给出直接解析结果。
- **发布与恢复序列**：记录写入受管库 → 当前根比较交换 → 原子切换 `visible` 指针，且仅当指针仍是本进程开始时所见的那一个。库打不开或内容损坏、记录被拒、无可见指针时，一律不读坏条目，重建到下一个空闲的隔离代 `genN`；残缺或被中断的代目录不复用，损坏的旧代原样保留。两个具名中断点（记录已入库、根未切；根已切、指针未切）对应真实断电残留，重启后落在新的隔离代。受管库绑定自身路径，不可搬动；恢复不需要工具，删除缓存目录即可从头开始，安装根不依赖缓存。
- **消费端**：`m5-sdk-consumer … --cache <绝对真实目录>`（相对路径、普通文件、符号链接以 `cache-not-absolute` 拒绝）；`--interrupt after-record|after-root` 仅作验证钩子，未知阶段名以 `usage` 拒绝。消费者核对工具的 `CACHE|status=ok` 行、`hit` 与 `producer_calls`/`admit_code` 一致、节点行数等于 `node_count`；脚本层把节点行与独立期望（工具 `reference-nodes` 由 Rust 语法运行时生成，模板内 `expected/<config>__<sample>.nodes`）逐行比对，不以生产者自身输出为判据。
- **验证**：`verify.sh` 共 42 例（PLAN-1442 原 20 例保持，新增 22 个 `v05-*`：冷建与跨进程命中、A→B→A、错代注入、损坏可见库、六种被改坏候选的拒绝与拒绝后不变性、两个中断点及重启），逐例不超过 10 s；模板复制到空白工程、以空 Cargo 主目录和独立 target 离线构建后执行，命中进程的系统调用跟踪不得出现仓库或交付原路径。工具自带测试 19 例。
- **范围边界**：记录按真实时间 30 天有效，过期路径未在真实时间下观测；并发写同一缓存目录未验；隔离重建只带走本次输入的记录；命中仍需在进程内编译缓存前端，节省的是生产者调用；能写入缓存并重算摘要与键的攻击者可伪造通过准入的记录（本契约针对断电、错代、损坏与陈旧）；Windows 与 Aunix 归 M8.5。

<a id="plan-1461-dialect-plugin-rebuild"></a>
## PLAN-1461 增量（SD-01，Spark Linux ARM64；随 `master` 生效，产品默认 RACE 不变）

本节把 PLAN-1459 的离线 SDK 与缓存回退契约扩展至方言插件（APG1/APG2）、真实 Overlay（OVM1）与外部干净目录声明式复建；保留 1451 锁（`auto-parser@c72274ca`）与既有生成器接口，不构成第二个获准生成器。

- **独立声明式复建入口（`tests/aac-syntax/examples/m5-dialect-rebuild.rs` 与 `tests/aac-syntax/fixtures/m5-dialect-rebuild/`）**：从声明式版本清单（`manifests/*.json`，绑定源文法、Schema、域映射、插件容器 APG1/APG2、Overlay OVM1、五生成模块与目标身份）在空白目标目录离线复建（非空目录以 `ERR_NONEMPTY_OUT` 拒绝），并记录 `rebuild-receipt.json`、`plugin.apg` 与完整十文件闭包；两个独立干净目录（清除环境变量 `env -i`）的离线复建产物逐字节相同。
- **纯 Auto 直读真实 Overlay（采用 Parser-028 `auto-parser@9413f74` / 实现 `939d0eb2`）**：内置字节一致的 `overlay_reader.at`（SHA-256 `c1535521…8d34`，0 `use std.*`，AV `analysis_bytes=8,576,880 B`），在 AV 上直接读取 `auto-age.at` 与 `auto-ui-component.at` 原文，与独立 Rust 参考及手写预期三路对照；超出首版子集的合法 Overlay（`auto-file-mode.at`、`auto-config.at`）显式报 `ERR_UNSUPPORTED`，悬空引用与错误基文法分别报 `ERR_DANGLING_REF` 与 `ERR_WRONG_BASE` 且失败后无污染恢复。不以 021 的简化行式原型代签。
- **插件升级可观察语法效果与 Rust 对照**：
  - `auto-plain`（APG1，263 规则）→ `auto`（APG2 + `auto-file-mode`，266 规则）：同源 `samples/script.at` 的 AST 由 `attributed-item`/`declaration-attribute`（29 行）变为 `file-mode-slot`→`file-mode-item 0..9`（28 行），与独立 Rust `ace-syntax-runtime` 0-Diff。
  - `age-h0`（APG2 + `auto-age`，62 规则）vs `age-component`（APG2 + `auto-ui-component`，235 规则）：`age-h0` 严格拒绝 `samples/age-component.at`（`STRICT|rc=-7`，区间 `19..22`），`age-component` 干净接受（78 行、0 诊断），CST/AST 与 Rust 0-Diff（`c72274ca` 生成器在 `age-h0` 拒绝处少 1 条内层 contextual-slot 诊断的既有差额已透明登记并交 M7 追踪）。
- **坏包保旧、跨进程缓存隔离与回退**：拒绝坏容器版本（`ERR_BAD_CONTAINER_VERSION`）、坏 APG 尾部 BLAKE3 校验（`ERR_BAD_APG_CHECKSUM`）、域映射/目标/Overlay/闭包漂移（`ERR_MAPPING_MISMATCH`/`ERR_TARGET_MISMATCH`/`ERR_OVERLAY_MISMATCH`/`ERR_CLOSURE_DRIFT`），活动旧代保持未改且解析结果逐字节不变。合法 APG1→APG2 升级经 `aac/store/frontend_cache.at` 拒绝旧代（`admit_code=8`）并隔离新代，显式回退至 APG1 拒绝新代并恢复原键与原节点行，跨进程重开命中 `admit_code=0` 且 `producer_calls=0`，外部受信清单不符以 `ERR_MANIFEST_MISMATCH` 拒绝，并与 PLAN-1459 `.m5sdk` 打包验证贯通。
- **范围与交接 M7/Parser-022**：同配置更换生成器仍缺第二个获准生成器来源，保留为未验项；完整文法源与五文件纯 Auto 发射归 M7/Parser-022；Windows、Aunix 与默认 RACE 切换归 M8.5。
