# auto-ac AAC 增量查询、持久缓存与编译发布驱动（PLAN-1052）

> **Status**: experimental（PLAN-1052 冻结；实现 = `aac/store/` +
> `aac/driver/`，经 packages-aggregates-ct 车道 Gen0 编译、AV
> 执行；conformance = `tests/incremental/`）。
> 现行规则以本文为准；既有 Rust 事实页/查询会话（SQ-A 934、实例 935、CT 936）
> 与 978 工程身份不因本文改写。

## 定位与边界

- 本层是 AAC **策略主体**：Auto 拥有模块编译、正负语义依赖、cache/恢复/事务发布
  与对象链接驱动的**决策**；Rust 保留 Gen0 前端编译、AV/机器执行、消费侧安全
  复验与显式 runtime/工具（1051 服务与 host linker）。
- 服务不得接源码代做 parse/bind/infer/实例或 HIR lowering；序列化 Checked 标志
  不具权威——恢复准入必须重验身份/校验/覆盖/诊断，缓存不带活工作状态。
- 有限面：本包声明的支持 profile（1044 冻结）；完整 CL/代际入口归 1053/1054，
  本包不因子集完成宣称完整 AAC。

## 六轴 BUILD 身份键

| 轴 | 内容 | 不入键 |
|---|---|---|
| schema | 构建/装配 schema 版本 | — |
| target | 目标平台/backend | — |
| stdlib | stdlib 闭包内容版本 | — |
| grammar | 语法/grammar 内容版本 | — |
| pass | pass/阶段链版本 | — |
| bridge | 桥/ABI/服务身份 | — |

- 键 = 域分离长度前缀 hash（`identity_hex2` 两两嵌套，
  `ac1052/axis2/v1` → `ac1052/pair/v1` → `ac1052/build/v1`）；任一轴变化即换键，
  键不含文件系统路径或绝对 span。
- 页键（`ac1052/page/v1`）：owner logical + 签名轴 + body 轴 + 调用方 capability
  摘要；body-only 编辑只换 body 轴，签名读者保持 warm。
- ref 键（`ac1052/ref/<domain>/v1`）：根记录把页身份绑定到其 required 产物集；
  同 payload 不同 domain 绝不共享键。

## 查询 host 与正负依赖

- 完整查询键：query kind + logical + 签名轴 + body 轴 + capability 集；capability
  排序去重，调用顺序不入键；body-only 编辑保持签名轴 → 只读签名调用方零重算。
- **正依赖** = 求解实际读到的 callee 签名版本；**负依赖** = 求解期"该名字不存在"
  的候选集；另持 fn 候选集指纹。任一正依赖版本变化或负候选翻转 ⇒ 该 owner 必须
  重算（V-04 添加缺失名 N 后曾记录 negative read 的 A 重算并成功）。
- 邻域判定：签名变/负翻转 ⇒ caller-recompute(2)；仅 body 变 ⇒ callee-recompute(1)；
  全不变 ⇒ caller-reuse(0)。生产计数（solver_runs/body_hits/body_misses/
  rejections）为真实生产者数字，禁止以总 cache hit 冒语义正确。

## store 与恢复准入

- 恢复准入六条件全通过才可用：信封（producer/schema/algo/profile）→ 页校验和 →
  页键与当前源轴匹配 → 引用完整 → 节点覆盖 → 无诊断；任一失败为**受控
  miss/拒绝**（unknown-envelope/corrupt-page/stale-page/dangling-ref/
  missing-coverage/with-diagnostics），**不得**"查不到就推导"。
- 发布三态：prepare（候选校验，不安装）→ commit（单次切换 current；失败保旧）→
  rollback（native 更新失败保持旧可运行闭包字节不变）；修复后真产新根。
- 错误分类独立：language / resource / os / tool / admission 各自成类，资源拒绝
  与语言诊断互不冒充。

## 可移植增量与恢复验证（PLAN-1395）

用 `cargo t ace-aac ace-aac-incremental --prepare-only --out "$P/inc-prep"` 准备，
再以 `cargo t ace-aac ace-aac-incremental --run-prepared "$P/inc-prep/prepared.json" --out "$P/inc"`
执行。材料目录按[指南](../../guides/m35-spark-execution.md#d-work)初始化。两组已在 Linux ARM64 验证。

- Auto 支撑包和 `aac/store/store.at` 经 Gen0 装配、AV 执行。
  Rust 参考核对摘要、分段、分帧、六轴身份、页校验和及准入/发布码。
- [查询计数](../../../tests/incremental/tests/real_flow.rs)以 `main → a → b` 为例。
  冷编译求解三个函数，同一会话重编命中三个函数。仅把 `b` 的返回值从 3 改为 4，
  新增一次求解、两次命中。另起冷会话仍求解三个函数。
- [消费端验证](../../../tests/incremental/tests/session_restore.rs)用 AV 持久会话执行。
  非法编辑保留可执行快照和返回值 3，修复只安装 `d_b`，调用方代码复用，
  热运行、独立冷构建和重开都返回 4。旧身份副本拒绝旧清单后走冷路径，
  下一次重开必须命中。篡改另一副本的 A09 块会触发 `ChunkAddressMismatch`，
  恢复时纳入零个旧单元。原库重开仍纳入三个单元并返回 3。

AV 缓存失效后的冷构建由消费端显式处理。Auto 准入策略的拒绝结果单独验证。
此处不改变页格式、六轴键、原生发布协议或 Gen1 认证条件。

## 生成式前端依赖身份与恢复约定（PLAN-1426，研发线 `aace-dev`）

本节仅记录 `aace-dev` 研发线已验证的生成式前端增量身份扩展，不改变 M3/M3.5 候选或生产入口行为。

- **六轴生成前端身份**（`aac/store/store.at`）：
  - `overlay_order_digest(overlays)` 使用域分离长度前缀 hash（`ac1426/overlay-step/v1` → `ac1426/overlay-order/v1`）绑定 Overlay **顺序**、数量与内容摘要。
  - `frontend_identity_key(schema, profile, overlay_order, dialect_map, generator, artifact_digest)` 在独立域 `ac1426/frontend-id/v1` 下绑定 **Schema、profile、Overlay 顺序、方言/角色映射、生成器身份与产物摘要**；任一轴变化即换键，切回原值恢复原键。
  - `bound_build_identity(build_key, frontend_key)` 将原六轴 BUILD 身份与生成前端身份绑定（`ac1426/build-frontend/v1`）。
- **查询失效与词法门禁**（`aac/driver/query.at`、`aac/syntax/syntax_incremental.at`）：
  - `frontend_fact_key(...)` 在 `ac1426/query-frontend/v1` 域把完整查询键绑定到生成前端身份；`frontend_reuse_decision(...)` 仅在身份等价且未取消时允许复用（`5 = frontend-changed`，`6 = cancelled-no-reuse`）。
  - `incremental_lex_bound(...)` 在身份缺失、不匹配或已取消时 fail-closed 返回空 `toks_out`（`fb_frontend_mismatch = 5`，`fb_cancelled = 6`），不复用旧 token 流。
- **恢复准入与受保护发布**（`aac/store/store.at`）：
  - `restore_frontend_admit(...)` 扩展 `admit_code`，新增 `7 = cancelled`、`8 = frontend-mismatch`；损坏、取消或身份漂移均不得复用旧缓存。
  - `publish_guarded_code(...)` 扩展 `publish_code`，新增 `4 = cancelled-kept-old`、`5 = stale-version-kept-old`、`6 = restore-failed-kept-old`，确保取消、旧版本及恢复失败不覆盖最后有效发布。
- **持久 AV 会话绑定**（`tests/incremental/tests/session_restore.rs`）：
  - `mir::verify` 拒绝未知自定义能力名（`mir.capability-unknown`），不能把任意 `aace-frontend:<id>` 字符串直接塞入 `caps`；且 `FunctionIncrementalSession` 的 `restore` 在仅更换 `project` 且遇 `manifest_absent` 时仍会按内容键查 unit。因此消费端必须在调用 `restore` **前**经独立 store 信封（`frontend-identity.env` + `restore_frontend_admit` 码 `0/1/2/7/8`）完成生成前端身份与完整性准入，不匹配/损坏/取消时 fail-closed 走冷构建，不误命中旧缓存。
  - PLAN-1431 起该准入不再依赖消费端自备的测试私有函数：记录的写入、解析与拒绝由 `crates/av/src/session.rs` 的真实入口承担（见下节）。

## 编辑诊断、接收门禁与版本隔离（PLAN-1431，研发线 `aace-dev`）

本节仅记录 `aace-dev` 研发线已验证的编辑诊断投影与 1426 身份接线收口，不新增公共 SDK，不改 `auto-ui` 的 LSP 服务，不改变 M3/M3.5 候选或生产入口行为。对照面为 `auto-ui/crates/auto-lsp/src/diagnostics.rs::{check_project, span_range, GenerationSnapshot}` 与其 Windows 夹具 `lsp_ace_diagnostics_971.rs` 的两文件输入。

### 快照身份与接收门禁（`aac/source/project_diagnostics.at`）

- **文档集合身份** `documents_key(inventory, versions, epochs)`：每个打开文档的名字、内容版本与打开纪元（`0 = 已关闭`，每次（重）打开递增）。名字为空或列表长度不一致时返回空键。绑定**全部**文档而非仅入口文件，依赖修改、关闭与同名重开都会改变身份。
- **入口状态** `entry_state(version, epoch)`；**整体快照** `snapshot_key(documents, config, frontend_id)`，任一分量为空即空键。
- **接收门禁** `admit_result(...)` 一码一例：`0 publish`、`1 stale-version`（被诊断的入口文档自身已前进）、`2 documents-changed`（入口未变而依赖、关闭或重开移动了文档集合——只比较入口版本不能通过）、`3 config-changed`、`4 frontend-changed`、`5 cancelled`、`6 unknown-identity`（任一侧分量为空；`"" == ""` 永不匹配）。分类报告 `admit_codes() == "012223456"`。
- **按文档落地** `receive_publication(admit, doc, diag_count, doc_epoch, published)`：`0` 已应用（计数为 0 即**清空**该文档旧诊断）、`7 closed-document`（纪元为 0 的迟到结果不得复活已关闭文档）、其余为门禁拒绝码且状态不变。

### 工程检查与文件级投影

- **容错工程读取** `aac/source/source_catalog.at::catalog_observe_project(...)`：与 `catalog_project` 同一套 inventory/包规则与共享竞技场，但每个模块走前端**容错观察**，带语法错误的模块仍贡献错误节点与全部原始诊断（`out_diags` 5 列 `[source_id, kind, raw_start, raw_end, param]`，文件相对字节）与格式捕获（`out_caps` 4 列）；硬失败（不可读、超限、坏 UTF-8、身份、缺公开模块、导入环）返回 `MODULE_ERR ...` 且不写任何输出。带语法错误的模块不贡献导入边。
- **工程检查** `project_check(...)`：`PUBLISH <n>`（严格读取、绑定与类型检查均干净，可发布）、`CHECK syntax <n>`（可读、不可执行）、`CHECK bind|typecheck <code> <n>`、`CHECK ast`、`CHECK MODULE_ERR ...`。绑定器与类型检查器把每个被拒站点的 AST **行**记入 `errors`，码为阶段返回值；每一行都成为其所属文件的一条诊断，不做首条截断。
- **投影** `diagnostic_report(files, inventory, src, ast, rows)`（9 列行 `[stage, code, source_id, raw_start, raw_end, ast_row, flags, 0, 0]`）：
  - 行型诊断（`ast_row >= 0`）用它指名的 AST 行的 `source` 核对所属文件；记录声称另一文件即 `OWNER-MISMATCH`，绝不迁移。无行的原始解析诊断要求范围落在所声称文件的字节界内，否则 `OWNER-MISMATCH`。
  - 范围端点必须是 UTF-8 标量起点（非续字节）或文件末尾，否则 `BAD-BOUNDARY`；偏移一字节即不同的原文切片，绝不静默对齐。
  - 先按模块基址还原该文件自己的字节区间并回读原文切片，最后一层才转 `(行, UTF-16 列)`。
  - 来源类别：`ordinary`（语法/绑定/类型检查）、`synthetic`（格式串归一化，原始诊断 kind 10 或带 generated 标志的 AST 行）、`domain`。只交出字符串的领域生产者经 `unlocated_report(code, detail)` 报为 `UNLOCATED domain <code> [<detail>]`，不得从消息文本猜文件或偏移。
- **测试驱动**（`tests/aac-syntax/semantic_driver.at`、`m4_generated_driver.at`）：语法错误行在首条诊断后以 ` | <kind> <start>..<end>` 列出**每一条**原始诊断（原前缀不变）；首条截断会丢掉位于后续记录里的格式串主位置。

### 持久会话的前端身份记录（`crates/av/src/session.rs`）

- `FrontendIdentity::current(caps, wire)` 由真实会话输入派生：scalar profile 共享语法包身份（grammar id 与包名）、ABC wire schema、能力指纹。配置或生成包切换即换身份。
- `warmup_persisted*` 在 store 根写入 `frontend-identity.env`（临时文件 + rename），内容恰为 `<identity>\n<blake3(identity) 十六进制>\n`。
- `restore*` 在读取任何清单或单元行**之前**执行 `admit_frontend_record`：恰两行、各以一个 LF 结束、其后无任何字节；身份行为可打印 ASCII，校验行为 64 位小写十六进制且等于身份的 blake3。拒绝均具名：`empty-identity`（双空串或空身份）、`trailing-bytes`（第二条终止符之后的任何字节，含追加/换行注入的记录）、`malformed-record`、`checksum-mismatch`、`frontend-mismatch`、`unreadable`。被拒时返回冷持久会话：`restore_frontend_rejected:<name> == 1`、`restore_units_admitted == 0`，store 重新绑定到当前前端，下一次真实 `restore` 可再次热读。
- **无记录**的 store 是旧/部分 store（PLAN-828 T-07 契约）：`restore` / `restore_with_codec`（`FrontendRestorePolicy::Compat`）计 `restore_frontend_record_absent`，沿用逐单元 fail-closed 路径，绝不静默视作匹配。残余（既有契约，非本案引入）：单元键不含语法/前端轴，旧二进制写入的无记录 store 在语法变更而 owner、能力与内容版本均不变时仍可能热读旧前端单元；1431 之后 `warmup_persisted*` 一律写记录，新 store 不受影响。
- **严格恢复入口（PLAN-1437，研发线 `aace-dev`）**：`FrontendRestorePolicy::{Compat, Strict}` 与 `restore_strict` / `restore_strict_with_codec` / `restore_with_policy` 共享同一套记录校验、清单与逐单元检查，仅在 `FrontendRecord::Absent` 处分流：
  - `Strict` 遇缺失记录时在读取任何清单或单元之前拒绝（`restore_frontend_record_absent == 1`、`restore_frontend_rejected:absent == 1`、`restore_frontend_admitted == 0`、`restore_units_admitted == 0`、`restore_manifest_* == 0`），调用持久冷建。
  - 严格冷建顺序保持为：内存编译校验 → 打开 store → 写单元（若同 `abc_unit_key` 下已存在不同字节则报 `conflicting cached unit` 失败退出，不静默沿用旧单元也不写清单/身份）→ 写清单 → 原子写入 `frontend-identity.env`。冷建失败不发布有效身份记录，下一次严格恢复仍按缺失拒绝；冷建成功后下一次严格恢复可热命中（`restore_frontend_admitted == 1`、`restore_manifest_matched == 1`、`restore_units_admitted == N`）。
  - 仅缺清单而前端记录匹配时保持逐单元路径；双缺时严格入口先拒缺身份。损坏或异身份记录在两种策略下都保留原有具名拒绝（`checksum-mismatch`、`frontend-mismatch` 等），不降级为缺失。
  - **尚未切换到严格策略的调用方**：`crates/av/tests/cases/{av_wire_incremental,function_incremental,function_incremental_b1,function_incremental_mig,function_incremental_r1,function_reclamation}.rs`（含兼容 F-11）、`tests/incremental/tests/session_restore.rs` 既有兼容用例，以及外仓 AGE/LSP/UI 持久会话（留待宿主接入批统一切换）。

### 1426 助手收口

- `overlay_order_digest(overlays Str)` 接收不可变的换行分隔文本并在函数内切分工作列表：调用者不再交出可被 `remove(0)` 清空的列表（该车道上拥有型列表元素只能经投影读取或 `remove` 移出）。
- `frontend_identity_key`、`bound_build_identity`、`frontend_fact_key` 对任一空轴 fail-closed 返回空键（`frontend_fact_key` 的六个入参任一为空即空键）；`bound_frontend_same(stored, build, frontend)` 仅三者非空且重新派生的绑定身份等于记录时为 `1`。Auto 车道上的策略入口为 `restore_bound_admit`（store 恢复分类）与 `frontend_reuse_bound`（查询复用分类），分类报告分别为 `00010208070801` 与 `0001050506`；两者目前只被各自的分类码函数与测试支持模块调用，**不是**生产恢复/复用流的调用点。真实的持久恢复门禁是 `crates/av/src/session.rs` 的前端身份记录准入（见上节），真实的生产复用路径是 `reparse_edit → incremental_lex_bound`（见下条）。固件身份报告移出生产模块，位于 `tests/incremental/support/frontend_identity_report.at`。
- `aac/syntax/syntax_incremental.at::incremental_lex_bound` 是手写语法机重析路径的生产词法入口（`syntax_smoke.at::reparse_edit`）：旧 token 流的生产者身份与当前前端身份由 `frontend_identity(pg)` 给出；身份匹配时真实复用（`rc=1` 且 `toks_out` 非空并等于冷词法），失配/空身份 `fb_frontend_mismatch = 5`、取消 `fb_cancelled = 6` 均不产出 token。

## 生成前端解析缓存与恢复身份（PLAN-1444，研发线 `aace-dev`）

本节仅记录 `aace-dev` 研发线已验证的生成式前端解析缓存身体（`aac/store/frontend_cache.at`）与两套真实锁闭包（`auto`、`auto-plain`）上的冷建/恢复验证；不改产品默认缓存、不安装 SDK、不改旧 AV 持久会话格式或兼容策略（1437 严格入口与既有 `session_restore.rs` 兼容用例保持）。

### 记录来源、键与准入（`aac/store/frontend_cache.at`）

- **记录形状**（`ac1444-cst/1`）：按固定顺序记录六轴生成前端来源 `schema/profile/overlay_order/dialect_map/generator/artifact_digest`，含实现身份的构建键及原始构建轴 `build_schema/target/build_stdlib/build_grammar/impl/build_bridge`，`tool`，输入摘要与长度 `input_digest/source_len`，`query_kind`，适用依赖 `deps`，派生键 `frontend_key/build_key/bound_key/fact_key`，`node_count/valid_until/diag_count`，载荷摘要/长度 `payload_digest/payload_len`，`--payload--` 与 `--end--` 间的规范化 CST，以及外层 `integrity`（对之前所有行以 LF 连接的 blake3 十六进制）。值不含 LF；任一行缺失、顺序不符或数字/十六进制非法即 `unknown-envelope`（1），外层完整性/载荷摘要/长度/解码失败即 `corrupt`（2）。外层完整性只是损坏校验，不是签名——V-02 的合法身份漂移对照在更新完整性后仍由身份比对拒绝。
- **复用既有身份/准入函数**：`frontend_cache_build_key` 调用现有 `six_axis_key(schema, target, stdlib, grammar, impl, bridge)`，`frontend_cache_deps(bound, tool)` 在 `ac1444/deps/v1` 域绑定构建/前端身份与工具，`frontend_cache_key` 通过 `bound_build_identity` 与 `frontend_fact_key(query_kind, "cst", build_key, input_digest, deps, frontend_key)` 在独立域 `ac1444/cache-key/v1` 生成记录键；恢复准入调用 `restore_bound_admit` 与 `frontend_reuse_bound`，写回决策调用 `publish_guarded_code`。任一必需身份为空都 fail-closed（记录构造返回 `""`，准入返回 `11`）。
- **规范化 CST 与解码**（`frontend_cache_decode` / `frontend_cache_decode_checked`）：载荷为前序节点行 `parent kind start end flags field`（根 `parent=-1`，绝对字节区间与 `frontend_cst_abs_*` 一致）；解码验证每行六列、父索引合法且小于当前前序下标、区间与字段合法；覆盖校验核对节点数、根起点 0、所有区间在 `source_len` 内且最大终点等于 `source_len`（尾部根级 trivia 允许超出根节点自身区间）。解码失败返回受控拒绝，不向消费者交付半棵树。
- **准入分类**（`frontend_cache_admit_report`/`frontend_cache_admit_auto*`）：`0 admit`、`1 unknown-envelope`、`2 corrupt`（外层/载荷校验或解码）、`3 stale input/query`、`4 dangling dependency reference`、`5 missing coverage`、`6 diagnostics recorded`、`7 cancelled`、`8 generated-frontend mismatch`、`9 build/implementation/tool/target mismatch`、`10 expired`、`11 missing required identity`。原始来源比较在任何密钥派生之前定位单一差异轴：六轴 `1..6`（代码 8）；构建轴/实现/工具/目标 `7..13`（代码 9）；输入/查询 `14..15`（代码 3）；依赖 `16`（代码 4）；存储/当前缺身份 `17/18`（代码 11）。通过原始比较后按当前验证来源派生键并与记录 `frontend_key/build_key/bound_key/fact_key/deps` 核对，再走 `restore_bound_admit`、`frontend_reuse_bound` 与过期检查；`now > valid_until` 为 `10`。测试支持模块 `frontend_cache_cases.at` 对合法记录逐字段独立修改并重算外层完整性，覆盖六轴与实现/工具/目标/输入/依赖/缺身份、取消、过期及写回分类；其中“构建键不变、去掉前端比较”的反例证明旧入口会错误准入而实装返回 `8`。
- **写回守卫**（`frontend_cache_prepare_ok`/`frontend_cache_publish_code`/`frontend_cache_publish_guarded`）：`prepare` 检查信封、完整性、载荷摘要/长度与解码覆盖后交 `publish_guarded_code`；代码 `0 commit-ok / 1 prepare-failed / 2 commit-failed / 3 rollback-kept-old / 4 cancelled-kept-old / 5 stale-version-kept-old / 6 restore-failed-kept-old`。驱动冷建在同一 Auto 执行内完成准备校验后使用守卫，宿主仅在 `0` 时进行受管库物理提交。

### 真实锁闭包冷建、独立进程恢复与故障隔离（`tests/aac-syntax/examples/m5-frontend-cache.rs`）

- **真实包与准备阶段**：两套锁闭包从 `fixtures/aace-frontend/{auto,auto-plain}` 经 `publish_assembled_profile` 原子装配到计划暂存目录，并由 `reopen_assembled_profile` 纯磁盘重开；准备阶段以 `m5-frontend-cache prepare --config <auto|auto-plain>` 编译“九模块装配闭包 + store/query/digest + frontend_cache + 独立驱动”为源绑定 `units.bin/MANIFEST/IDENTITY`（`$P/prepared/<config>/<sources-id-prefix>`），测试只加载：缺失时具名 `PREPARATION MISSING`，过期/损坏时具名 `PREPARATION STALE`，不在用例内编译。来源取自重开后的真实 `ValidatedBundle`（schema/profile/overlay 序列/方言摘要/生成器/模块摘要）与装配后的 stdlib 摘要；宿主只负责物理读写受管库和调用生成版。
- **独立进程与零生产者命中**：V-01 的冷建/重开、跨包隔离、`#[script]` 区分与 V-03 的受管库取消/提交失败/损坏读取/修复/下一进程热用步骤以 `m5-frontend-cache worker <job>` 独立进程执行，进程装载预编译前端并执行 Auto 驱动；V-02 的身份漂移记录与 V-03 的部分记录级损坏/取消/过期检查在测试进程内直接调用同一 Auto 驱动（不启动 worker），恢复路径同样从不调用解析生产者。冷建调用生成版 `frontend_observe_semantic_source`（`producer_calls=1`），产出记录并经 `ace_artifacts::store::ManagedStore` 提交到新命名空间层 `ac1444-cst/v1`、根种类 `cst-record`（根项目按宿主物理身份 `m5fc/<config>/<input_digest>` 索引；记录键仍由 Auto 派生）；`prepare` 准备阶段另以一次真实 Auto 冷建生成 `$P/template/<config>/store` 模板有效代供 V-03 损坏可见代→隔离新代修复链路复制初始代（测试不在用例内编译）。恢复只读根指针对应记录、不调用解析生产者（`producer_calls=0`），经 Auto 准入后才解码并把节点/区间行交给消费者；宿主用独立 Rust 参考语法（锁定仓库的 `auto-source.at` + Overlay）逐节点核对 parent/kind/start/end/flags/field 并由区间回读源码切片，`#[script]` 样本分别证明 `auto` 含 `file-mode-item` 而 `auto-plain` 不含。
- **V-01**：同一普通样本上以独立 worker 进程并发冷建 A（`auto`）与 B（`auto-plain`），二者记录字节/键与准备阶段模板冷建一致并各自匹配独立 Rust 节点/区间参考；A/B 重开独立进程零生产者命中并与模板/参考一致；B 在仅含 A 的库副本上首次查找为 `miss`（`producer_calls=0`、零节点）且记录/前端/绑定键与 A 不同；同一受管库复制模板有效代并植入另一包有效记录后回到 A 仍命中且记录字节等于模板冷建；`#[script]` 样本区分两包 `file-mode-item` 有无。
- **V-02**：对有效记录独立改六个身份轴、仅实现身份、工具、目标、输入、依赖或缺失身份（每次重算外层完整性），恢复均拒热并定位对应代码/轴；损坏/改写装配包在 `reopen_assembled_profile` 装配处具名拒绝，不计作缓存拒绝；保留构建键去掉前端比较的反例见增量 store 测试。
- **V-03**：原始损坏载荷、重算校验后的截断载荷、非法节点引用与覆盖不足分别以 `2`/`2`/`2`/`5` 拒绝且零节点；取消恢复为 `7`、过期记录为 `10`；写入取消（`publish_code=4`）与宿主的真实提交失败（同键异载荷触发 `ManagedStore::put_artifact` `Conflict`，映射 `commit-failed=2`）前后可见集/可见指针不变，其他有效版本保持；损坏的受管库副本读取触发 `ChunkAddressMismatch` 并记为 `2`（原库与旧副本隔离，原库仍可热读）；内容寻址库不能在原键覆盖损坏块时，链路测试先篡改可见代 `gen0` 并独立进程读取坏件（`store_corrupt`/`2`、零节点、可见指针仍指 `gen0`），再按实际原文在隔离新代 `gen1` 冷建并仅在提交成功后以原子可见指针切换（修复代 payload/记录摘要与模板冷建代一致）；另一独立进程从等价已发布代恢复命中并读回节点/区间，损坏副本不被静默视为有效版本。

### 适用范围、已验证调用者与后续接入

- **可见性指针规则（PLAN-1453 接入边界）**：示例宿主切换可见性指针的条件见下文 PLAN-1453 节“跨进程恢复、错代与中断”；上文 V-03 的 `gen0`→`gen1` 切换是该规则下“交予指针且提交时指针未变”的情形。
- **研发线范围**：仅 `auto-lang` 研发线 `aace-dev` 的 Auto 新模块、增量 `store.rs` 测试增量和上述专用示例；不修改产品默认缓存、安装 SDK、切换查询主路径或目标机装载。已验证调用者为增量 store 测试与示例；其余 SDK、查询与目标切换接入留给后续 M5/M8.5（`auto-ui`/AGE/LSP 等外仓未接入本案缓存）。
- **平台适用项**：本案只在 Spark Linux ARM64（`aarch64-linux/av`）制备/执行/复审/签收；Windows、Aunix、独立目标机装载与交叉制备、其他 ACE 实现组合按计划 §4 交 M8.5 平台批次。若受管库无法在原键修复损坏，本案已验证隔离新代与可见性切换（`gen0`→`gen1`），未验证原键原地修复，也未迁移旧 AV 存储或降低既有校验。

## 同版生成前端的连续增量、复用见证与跨进程恢复（PLAN-1453，研发线 `aace-dev`）

本节记录 `aace-dev` 研发线在重锁生成包（PLAN-1451，`auto-parser@c72274c`）上验证的连续增量状态、复用分类和跨进程恢复；不改产品默认缓存、不切换查询主路径。对照面是独立 Rust 运行时 `ace_syntax_runtime::edit::incremental_reparse` 与各层的新进程重开。

### 连续增量状态与独立冷预期（`tests/aac-syntax/tests/m4/incremental.rs`）

- **跨步链**：驱动只组合重锁生成包的公开入口（带诊断的 `incremental_lex_diags`、`parse_tokens_with_reuse`、树访问器、CST/AST 规范形），每一步把上一步**实际**的增量 token、词法诊断记录和树带入下一步；冷解析只作同一步的独立预期，比较 token（种类/区间/错误/Trivia）、规范化 CST、诊断（种类/区间/次序）和无诊断步的投影 AST，并做无损校验。同一份新结果不作两次比较；强制冷建的对照只差路径记录（`fb`、候选数、复用数），内容相同。
- **路径分类**：每步记录 `fb`（0 = 增量词法路径，非 0 = 带原因的冷建，与 Rust `FallbackReason` 同类）、候选声明数、实际嫁接数、重扫字节数。编辑范围不在 `[0, len]` 内或落在 UTF-8 标量中间时，驱动在解析该步之前拒绝（`BAD_BOUNDS`），Rust 侧同样拒绝。
- **诊断位置**：在旧错误前插入中文与 CRLF，前缀诊断保持原字节、其后诊断平移插入字节数；删除重扫区错误同时去掉其词法诊断与该游离 token 的解析诊断；新错误在重扫区报出并可修复。生成报告先列解析诊断、后列词法诊断，各自按字节升序。跨 256/512 字节页界的编辑结论相同。
- **反控**：把带入下一步的后缀 token 坐标整体加一，或删掉上一步词法记录的最后一条，比较器必须报差异（前者 token/CST/诊断三处，后者诊断一处）；两者的未篡改基线均与冷解析一致。
- **零复用的原因**：1096 样本以 `}` 结尾，删除与补回都发生在文末，重扫找不到可对齐的后缀，两步都是**明确冷建**（`fb = 2`，Rust `NoConvergence`），不是文法限制也不是静默复用。Config 文档只有一个顶层声明 `cfg-document-item`，重锁的八个配置 `rule_is_reuse` 均为 `false`，任何编辑都与唯一声明相交：走增量词法路径（`fb = 0`）、候选 0、复用 0，属于文法适用性。
- **工作预算**：驱动每步做两次完整解析与规范形/无损/AST 投影，a2x 默认工作预算 2^24 在约 25 步耗尽（`trap:Budget`）；100 步用例对原生闭包显式设 `A2X_RT_BUDGET=2²⁷`（能完成的最小二次幂），不改变被测策略。

### 生成版声明嫁接亏损（F-01，交 auto-parser）

- 重锁生成包的 `parse_tokens_with_reuse` 每次解析**至多嫁接一个**声明，且只来自编辑点之前的未改前缀；尾部对齐的候选从不嫁接。1451 单步入口 `aace_incremental_report` 独立复现：3 函数改中间复用 1（候选 2），4 函数改首个复用 0（候选 3），6/8 函数改第四个均复用 1。同一编辑上 Rust 运行时复用除一个邻接声明外的全部（1/2/2/2/4/6）。
- 内容始终与冷解析一致（`MATCH 1`），这是复用计量亏损而非诊断或树偏差。测试冻结实测值并具名，不以冷建顶替增量验收；修复归生成器（Parser），修复后 `v03_generated_graft_deficit_frozen_against_rust_runtime` 的冻结表需要同步更新。

### 跨进程恢复、错代与中断

- **受管库宿主**（`tests/aac-syntax/examples/m5-frontend-cache.rs`）：冷建任务把可见性指针切到自己的库，须同时满足（a）任务被交予指针，即它是自己启动时所读代的修复，（b）提交时指针仍等于启动时读到的值。启动于旧代、晚于新代提交的任务报 `stale_generation`、发布码 `5`，指针不动；未交予指针的旧库写入报 `published_unswitched`，记录入库但不可见。目标目录由调用方选择，宿主不按路径判断新旧。去掉（b）后晚到任务报 `published` 并把指针拉回旧代（已做变异核对）。
- **中断分类**：记录写入受管库之后、当前根与指针切换之前中断（工作进程退出码 70），新代没有当前根、指针与旧代不变，下一进程经指针仍热读最近良品。
- **身份比较变异**：`aac/store/frontend_cache.at` 去掉六轴原始比较并信任记录中的前端键的变异体，在准备阶段按同一输入单独编译；同一组六轴变异记录上真实闭包拒绝（`8,轴`），变异体准入（`0`）并热读，拒绝判据能识别该变异。
- **持久 AV 会话**（`tests/incremental/tests/session_restore.rs`）：测试二进制以子进程执行严格恢复。删除、异前端、校验和损坏、尾随字节的身份记录在**新进程**分别以 `absent`、`frontend-mismatch`、`checksum-mismatch`、`trailing-bytes` 拒绝，准入单元 0，程序仍按冷路径运行；被拒进程的严格冷建落盘后下一进程热读。被拒编辑、过期候选（`stale candidate refused`）和取消候选都不替换最近良品，新进程观察到最近良品且三个单元全热；在新进程恢复后再编辑的结果等于独立重建。
- **策略次序**（`tests/incremental/tests/store.rs`）：经真实守卫发布码的代际次序中，只有全成功的发布推进可见代；中断（`6`）、取消（`4`）、过期（`5`）、提交失败（`2`）保持旧代，新代可见后旧代以过期或恢复失败再发布不能取代它。

## 包闭包与生成 FFI 装配

- 锁闭包身份 =（lock 内容摘要, 包集摘要, provider, target, capability 集）；
  **cwd/工作区根不入身份**——同锁闭包换 cwd 身份不变（V-05）。
- 声明闭包 vs 物化集逐项核对：物化但未声明的依赖拒绝（不静默吞入）；声明缺失
  拒绝；provider/target ABI 变化使受影响 artifact 失效；缺外部库报 tool/link
  错误并保旧闭包。
- 消费面：auto-man `auto-package-lock {model,codec,verify}` 锁合同形状、978 SDK
  与 967 binding/shim 身份；不另建联网包管理器。

## 与既有面接缝

- 934 事实页/查询会话、935 实例、936 CT、978 工程身份保持其 owner 与合同；本文
  只定义 AAC 主体在其上的**策略所有权**（身份键/读集/提交/恢复准入/闭包绑定）。
- SD-02：`docs/specs/auto-semantics/source-query-session.md` 在 review 验证后补
  本包已交事实与本文件指针，不把目标态提前写成 current。

## 实例读集、签名/值分离缓存与发布守卫（SD-02，PLAN-1539，2027-01-01）

- **签名与值双层复用键（`aac/driver/query.at`）**：新增 `instance_sig_key`、`instance_value_key` 与 `instance_reuse_decision`（接入 `cte.at::admit_checked_cte_eval` 与 `semantic_driver.at::run_cte_store_guard`，任一空轴 fail-closed），将位置无关的签名身份与完整值身份（声明、有序实参与 `args_hash`、被调与实参传递依赖 `dep_hash`、`body_hash`、前端、目标、执行器与预期类型）分离：`shift` 仅重绑调用跨度并热复用值（`exec_delta == 0`），`body` 保持签名键不变、仅重算受影响值（`43/44/43`），`signature` 重读签名，`missing` 仅冲突第二处且零新发布，`restore` 恢复与独立冷建一致。
- **14 字段全校验和与保旧发布守卫（`aac/store/store.at`）**：新增 `cte_entry_checksum`、`cte_store_admit` 与 `cte_publish_guard`（经 `semantic_driver.at::run_cte_store_guard` / `AAC1047_HIR=cte-store-guard` 在每次持久化缓存准入与发布前由真实 Auto 代码执行），v2 域分离校验和覆盖全部 14 项字段（`sig_key`、`val_key`、`result_tag`、`result_val`、`result_int_s`、`abc_sha256`、`sdk_digest`、`dep_hash`、`body_hash`、`args_hash`、`expected_type`、`target`、`executor_id`、`frontend`），同步校验 `result_int` 与 `(result_tag, result_val)` 一致性、跨键文件互换（`ADMIT_CODE 4` / `cte.cache-key-mismatch`）及冷暖严整型类型边界（拒绝 `false`/`true`/`0.0`/`1.0`/`478.0`）。缓存严禁持久化执行许可；任何损坏、篡改、阻断提交、撤权、取消或错代均原样保留上一良品页，下次真实读取与新进程重开仍可恢复。

## L1 文件级持久化解析/AST 缓存接线（SD-01，PLAN-1584，2027-01-02）

- **生产多模块入口与分层边界**：在生产语义驱动入口 `tests/aac-syntax/semantic_driver.at::load_source` 与独立模块 `aac/store/parse_page_cache.at`、`aac/store/frontend_cache.at` 正式接通文件级持久化 L1 相对 AST 缓存（`AC1584P1` 紧凑 delta+varint 载荷），同时保持 `aac/source/source_catalog.at` 最小依赖闭包不被 `store.at`/`query.at` 污染。宿主 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 将持久化 L1 目录挂载到与 RACE 物理隔离的 `<cache_ns.cache_dir>/store/l1-parse/`，仅负责物理目录与并发分片调度，全部身份键派生、完整性核验、准入与写回决策归 Auto 侧。
- **零偏移污染与六轴身份**：每文件独立缓存经 `frontend_l1_page_key(frontend_id, profile, sys_target, meta_mode, build_key, input_blake3)` 派生 64 位十六进制键；AST 行省略全局 `byte_base`/`row_base` 并将 `source_id` 归一化为 `0`（仅当 `#in sys` 或目标属性投影改写源码字节时携带 `proj_src`，否则 `proj_same=1` 零重复存盘），加载时按当次 `byte_base`/`row_base`/`target_id` 直接重定位追加至 `project_src`/`project_ast`（守卫 `len < 32768` 精确页边界），切换工程文件顺序或编辑其他文件不失效未改模块。
- **Fail-closed 准入、`--no-cache` 与负控**：每页头部携带 256 位完整性校验和（8 路 ARX/乘法混洗 + BLAKE3 终结块）与 `frontend_l1_admit_meta` 规范拒绝码（`0/1/2/3/5/7/8/11`），磁盘篡改/截断自动删除坏页并冷析重建，下轮恢复热命中；语法错误零缓存写入且诊断位置与 `--no-cache` 逐字节一致；`--no-cache` 强制零读零写；`--parse-cache-forbid-parse` 在任一模块未命中时 fail-closed 拒绝解析；`--parse-jobs <1..=8>` 支持有界并行冷析（`AAC1047_HIR=parse-cache-warm`）且最终 ABC 与串行冷建 100% 逐字节一致。
- **已知跟进边界**：磁盘高/低水位过期回收（`ManagedStore` GC）随 PLAN-1586 常驻会话统一落地。

## L2 模块导出接口（A-06）、正负依赖查询与分片 ABC 合成（SD-01，PLAN-1585，2027-01-02）

- **分层边界与自举体积守卫**：受冻结种子与 `crates/av-core` 的 `8,388,608 B`（`8 MiB`）单包 ABC 硬上限约束（81 模块自举 `s.abc = 8,362,203 B`，余量 `26,405 B`），生产 L2 接线采取 **Auto 侧最小增量 + 纯 AACE Rust 宿主侧驱动（零 RACE 依赖）**：
  - Auto 侧仅保留 `tests/aac-syntax/semantic_driver.at` 的 `+37` 行 `AAC1585_SYM_OUT` 符号表导出（`wire_name\towner_mod\tfn_name\towned`）与 `aac/store/parse_page_cache.at` 的校验和/写盘导出，不将 L2 调度体塞入 `s-project`。
  - 纯 AACE 宿主侧由 `crates/auto-lang-ace-host/src/l2_cache.rs` 实现 `A-06` 模块导出摘要提取（支持 `#in sys is current` 激活分支、限定调用 `pkg.mod.sym` 与多行 `type`/`enum`/`spec`/`ext` 原始声明保真）以及与 `aac/support/digest.at::identity_hex2`、`aac/store/frontend_cache.at::frontend_l1_page_key`、`aac/driver/query.at::{fact_key, frontend_fact_key, pos_read_key, neg_read_key, reuse_decision, frontend_reuse_bound, neighbour_decision, counter_report}` 100% 逐字节对齐的身份键与邻域决策镜像；`crates/auto-lang-ace-host/src/abc_link.rs` 实现确定性 AVAD 分片切分与合并链接（含 `main` 可达性 BFS 裁剪、模块内函数补丁叠加与合成后 `ace_av_core::verify_abc` / `verify_mir` 校验）；`crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 将持久化 L2 库挂载于 `<cache_ns.cache_dir>/store/l2-query/`（与 RACE 物理隔离）并暴露 `--l2-forbid-solve`、`--emit-abc-only` 与 `l2_query_cache` 真实生产者计数收据（`solver_runs,body_hits,body_misses,rejections`）。
- **两轴防漏失效与精确缓存域**：
  - Pass 1 导出摘要 `.if1` 使用域绑定键 `l2-iface/2|{fid}|{mod_logical}`（绑定 `mod_logical` 防止同源码多模块覆盖，装载时强校验 `parsed.mod_logical == expect_mod_logical`）；`sig_axis` 仅覆盖公开导出面，函数体改动保持 `sig_axis` 不变使下游零重算；`body_axis`（`ac1585/body-axis/v2`）完整绑定模块内全部公/私有函数签名与函数体哈希、本模块 `type_sig_axis`（含私有 `type`/`enum`/`spec`/`ext`/嵌套方法/`const`/`var`/`let`）及全部 `uses`（含 `local_alias`），保证零静默假命中。
  - 模块内单函数补丁（`l2_try_build_intra_module_patch`）仅在 `type_sig_axis` 与完整 `uses`（含 `local_alias`）全相等且脏函数数小于模块总函数数时启用，保留多行声明原始语法并对 `kept_dep_mods` 做传递类型闭包展开；补丁编译报 `ERROR` 时回退整模块未裁切编译，若未裁切编译成功则直接消费整模块产物，仅当双路皆错时回滚并透传与 `--no-cache` 一致的源跨度诊断。
- **负控、事务发布与 L3 协同**：绑定/类型/验证错误零写入 `store/l2-query/`；磁盘 `.if1`/`.meta`/`.abc` 篡改经 BLAKE3 与信封校验具名隔离并重建；`build_key`/target/caps 漂移在 `--l2-forbid-solve` 下 fail-closed 拒收（`cache.forbid-solve`）；`--no-cache` 零存储 I/O；分片合成按确定性 `(module_order, local_fn_order)` 赋予规范逻辑符号名，保持 PLAN-1486 L3 `fn_cache` 函数级键稳定（单函数体改动仅 1 单元重发射）。
- **已知跟进边界**：方法符号名当前依赖全局 AST 行号（`method__<row>__<name>`，跨模块方法增量编辑待后续收口）；公开函数改为私有后 L2 桩路径报 `bind.unresolved`（`--no-cache` 报 `source.module-private`），均正确失效且零写入；磁盘高/低水位回收随 PLAN-1586 统一落地。
