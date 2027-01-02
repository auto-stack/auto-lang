# Auto Plugin Engine 首期宿主契约

PLAN-1183 交付 `editor.syntax/v1` 的 Windows 原生 AutoEdit 路径。运行示例和管理命令随 AutoEdit 的 TOML 包维护。

## 本地包与版本

- `auto-ape pack` 读取静态 Auto 对象字段 `schema`、`id`、`version`、`point`、`language`、`suffix` 和 `payload`。首期 schema 为 `ape.plugin/v1`，扩展点为 `editor.syntax/v1`，载荷类型为 `resource`、`source`、`abc` 或 `treesitter_query`。分发清单 `plugin.atom` 绑定声明、SHA-256 和该类型规定的固定载荷文件名。
- `treesitter_query` 载荷固定文件名为 `highlights.scm`（≤ 64 KiB、S-expr 括号深度 ≤ 64、UTF-8 且无 NUL），声明须同时提供 `parser` 与正整数 `parser_abi` 并由宿主通过 `PackageStore::apply_with` 校验内置 parser 身份与 ABI 精确匹配，编译查询失败不推进目录修订号。
- `Category` 支持 `keyword`、`constant`、`number`、`string`、`comment`、`function`、`type`、`variable` 和 `punctuation`。
- 启动和后缀选择读取已提交目录。未匹配的包无需读取、编译或执行载荷。后缀比较忽略 ASCII 大小写。多个包匹配时返回冲突。
- 安装、更新和回滚先校验内容并试运行，再用比较修订号与原子替换发布目录。更新失败保留当前版本。回滚选择上一个可用载荷，分配新代次。删除先持久撤路由，再回收未引用载荷。Windows 文件共享暂阻回收时上报诊断，重复卸载重试回收且保持目录修订号。
- 资源型载荷为 UTF-8 全词字面量规则，最多 8 KiB / 64 项。单次文档最多 128 KiB，结果最多 4096 项。返回正长度、升序且互不重叠的半开 UTF-8 字节区间和 token 类别。

## Auto 和 ABC

源码经 ACE 普通单模块包前门生成 closures ABC。启用 `av` 的 `auto-ape` 能打包两种独立分发件。ABC 载入只做解码、签名和准入检查。入口为 `main(input str) []int`，每三个整数依次为起点、终点、类别码。类别码 1 到 5 分别为 keyword、constant、number、string 和 comment。AV 要求显式 `ac.runtime.text.v1` 和 `av.text-entry.i32-list/1`，将整数列表脱离 guest arena 后交给宿主验证。

此扩展点拒绝 Host 导入、外部导入、模块全局和初始化。源码限 32 KiB、ABC 限 256 KiB，AV 单次最多 250000 步、32 帧、1 MiB slot 和 50 ms。准入、资源拒绝与坏结果均有错误分类。插件分发信任范围为显式安装的本地包。

## 扩展点登记、第二扩展点（`editor.outline/v1`）与分宿主目录隔离（PLAN-1198, SD-01）

- **扩展点描述符与登记表**：`ExtensionPointDescriptor` 与 `ExtensionRegistry`（`ExtensionRegistry::autoedit_default()`、`ExtensionRegistry::autodown_default()`）声明各宿主允许的扩展点 ID（含主版本）、载荷白名单与单宿主归属。`verify_package(host_id, package)` 拒绝未登记扩展点、未知主版本、非允许载荷及 `package.host()` 与当前 `host_id` 不匹配的贡献（返回 `Error::Compatibility`）。
- **第二扩展点 `editor.outline/v1`**：支持 `resource` 载荷（`OutlineRules` JSON 规则，≤ 8 KiB、≤ 32 条、`prefix` 1..=32 B、`level` 1..=6）。单次输入 ≤ 128 KiB，输出 `OutlineItem { title, level, start, end }`（≤ 256 项、标题 ≤ 256 B、`start < end` 且为严格升序 UTF-8 字符边界），经 `validate_outline` 校验；越界、空标题或过期修订结果不提交/不绘制。
- **分宿主目录与独立授权**：`PackageStore::for_host(root, host_id)` 将状态持久化至 `<root>/hosts/<host_id>/catalog.json`；`Command::Authorize` / `Command::Revoke`（CLI：`auto-ape --host <HOST> authorize|revoke <ROOT> <ID>`）独立维护各宿主激活态，卸载或撤销一侧不影响另一宿主。
- **VM 原生只读查询**：`auto-lang-core` 注册原生端点 `auto.code_editor.ape_outline`（ID `9924`，内建 `code_editor_ape_outline(key) -> String`），经 `CodeEditorHostProvider::ape_outline` 返回当前编辑器活跃大纲 JSON（无大纲或未启用时返回 `"[]"`）。

## 发布者信任、权限升级与第三方 ABC 隔离（PLAN-1199, SD-01）

- **Ed25519 签名与信任根（`trust.rs`）**：使用 `ring 0.17.14` RFC 8032 Ed25519。规范化签名原象 `ape.sig/v1` 绑定 `schema`、`id`、`version`、`publisher`、`key_id`、`point`、`host`、`language`、`suffix`、`payload`、升序去重 `permissions` 与载荷 SHA-256 `digest`。信任根与撤销集合持久化于 `<root>/trust.json`（含 `policy_version`、`require_signed`、`publishers`、`revoked_publishers`、`revoked_keys`、`revoked_packages`）。
- **第三方支持边界**：带 `publisher` 的第三方包支持 `abc`（须声明 `code.abc` 权限并经 AV verifier 与预算约束）及 `resource`/`treesitter_query`；第三方 `source` 载荷与原生 parser 动态加载均被显式拒绝（`ape.permission`）。未开启 `require_signed` 时保持首期无签名本地包兼容。
- **权限升级与撤销**：`Command::Update` 若新增未授予 `granted_permissions` 的权限，载荷暂存且新包驻留 `Versions.pending`（旧 `active` 与原代次继续服务）直至显式 `Command::ApproveUpdate`。策略变更（`revoke-publisher` / `revoke-key` / `revoke-version`）推进 `policy_version` 与 `catalog.revision`，将违规 `active` 标记为未授权、清除违规 `pending` 并持久化；`Command::Rollback` 与 `Command::Authorize` 均在当前策略下复核，拒绝回滚或恢复已撤销版本。
- **AV 取消边界**：`Provider::highlight_with_cancel` 将宿主 `CancelFlag`（`AtomicBool`）透传至 `execute_entry_text`，被撤销时返回 `Error::Cancelled`，超预算返回 `Error::Budget("AV execution")`。

## 远端分发、有界 HTTP 下载与内容寻址缓存（PLAN-1200, SD-01）

- **单一受信远端源（`remote.rs`）**：配置持久于 `<root>/remote.json`（`RemoteConfig`：`schema = "ape.remote/v1"`、`base_url`）。仅允许 `http://<host>[:port][/prefix]`（不支持 TLS/自定义头，拒绝凭据/query/fragment），纯 `std::net::TcpStream` 有界 HTTP/1.1 客户端（5s 连接/读取超时，拒绝 3xx 重定向，强制 `Content-Length` 截断检查与上限：目录 ≤ 128 KiB、清单 `plugin.atom` ≤ 2 KiB、载荷 ≤ 256 KiB）。相对路径拒绝前导 `/`、`..`、`:` 与 `\`。
- **目录发现权与缓存**：远端目录 `ape.remote-catalog/v1`（`RemoteCatalog` / `RemoteEntry`）仅提供发现信息，不授予信任。`remote_stage` 下载至 `tempfile::tempdir_in(&root)` 临时目录后校验：① 载荷精确 SHA-256 与声明 `digest` 一致；② 清单与目录项 `(id, version, publisher, digest, point, payload)` 一致；③ `TrustConfig::verify_package`（Ed25519 签名、撤销集合与载荷边界）通过。验证通过后原子落入 `<root>/cache/<digest>/` 内容寻址缓存；后续同摘要重装命中本地缓存跳过下载，任一步失败清理临时目录且不推进目录或写入缓存。
- **同事务发布与离线运行**：`remote_install_with` / `remote_update_with` 与 CLI `remote-set` / `remote-list` / `remote-install` / `remote-update` 复用 `PackageStore::apply_with` 事务提交。本地已提交目录与缓存独立于远端连通性，断网重启继续使用最后授权版本；已撤销版本或发布者在离线状态下仍保持拒绝。

## 浏览器资源宿主与 `source`/`abc` 实测边界（PLAN-1201, SD-01）

- **浏览器 `editor.syntax/v1` 资源宿主**：Vue/CodeMirror 宿主通过 `editorBridge.ts`（`globalThis.__a2xEditorHost.ape`）消费同源 `ape.remote-catalog/v1` 与 `resource` 载荷。默认关闭网络；空文本或未命中后缀零载荷请求；同摘要并发准备去重（`prepareCount` 仅计 1 次）；经 `crypto.subtle.digest('SHA-256', ...)` 与规则上限（8 KiB / 64 规则 / 128 KiB 文档 / 4096 token）校验后生成 UTF-8 半开区间并映射为 CodeMirror `DecorationSet`。跨域、坏摘要、坏 JSON 及过期代次（`generation` / `docRevision`）均被拒绝且不回退或破坏现行高亮；更新、回滚与卸载通过 `StateEffect`/`StateField` 执行，保留编辑缓冲、选区与撤销栈。
- **`source` 与 `abc` 浏览器执行结论**：浏览器宿主对 `payload: "source"` 与 `payload: "abc"` 均显式返回 `ape.compatibility` 拒绝（0 次浏览器端编译与调用，不影响活动资源）。原因：`source` 缺浏览器端 ACE 编译器且 PLAN-1199 禁止第三方 `source`；`abc` 虽 `ace-av-core` 可通过 `cargo check --target wasm32-unknown-unknown`，但 `compact_abc.rs`/`abc_verify.rs`/`mir_verify/mod.rs`/`av.rs` 无条件调用 `std::time::Instant::now()`、缺 `wasm32` cdylib/Web Worker 执行桥，且 `ring` Ed25519 不支持 `wasm32-unknown-unknown`。

## 多贡献包（`ape.plugin/v2`）、激活事件、`settings` Schema 与 `.apepkg` 单文件归档（PLAN-1207, SD-01）

- **双版本兼容声明（`v1` + `v2`）**：`Declaration` 同步支持 `ape.plugin/v1`（单贡献原语义零修改保持）与 `ape.plugin/v2`。`v2` 清单支持多贡献 `contributes[]`（`id`、`point`、`language`、`suffixes[]`、`payload`、`file`、`digest` 及可选 `entry`/`parser`/`parser_abi`）、激活事件 `activation_events[]`（`on_language:<k>`、`on_suffix:<.ext>`、`on_command:<k>`、`on_view:<k>`、`on_workspace_contains:<rel>`、`on_startup`）、宿主 API 约束 `host_api`（SemVer 范围，当前宿主 `1.0.0`）、包间依赖 `dependencies[]`（SemVer 范围 + 安装/更新时 DFS 环检测与缺失拒绝）及静态 `settings` Atom Schema（`bool`/`int`/`str`/`enum` 与默认值/边界校验，拒绝未求值表达式）。
- **激活索引与多贡献原子发布**：`Catalog` 维护按包贡献列表及激活事件匹配方法 `matching_activation`、`select_contribution` 与 `select_for_point`；未命中激活事件时不读取或加载任何载荷。同包多贡献同事务原子发布与回滚，卸载时原子回收该包全部关联 blob。`auto-ui-runtime` 以 `(generation, point)` 键缓存 `ActiveProvider`，支持同一 `.apepkg` 代次同时服务 `editor.syntax/v1` 与 `editor.outline/v1`。
- **`.apepkg` 确定性归档与 `ape.sig/v2`**：`pkg.rs` 定义受限定长二进制头（Magic `APEPKG\0\x02` + LE `u32` header_len + `ape.pkg/v2` JSON 头 + 按规范序拼接原始条目字节）。安全边界：总包 ≤ 2 MiB、头 ≤ 64 KiB、条目数 ≤ 64、单条目 ≤ 256 KiB，拒绝 `..`/前导 `/`/`:`/`\`/NUL、重复路径与尾随字节，逐条目校验 SHA-256。`ape.sig/v2` 覆盖整包元数据、依赖、`settings` Schema 与全部贡献摘要（`ape.sig/v1` 保持原象兼容）。CLI 新增 `pack-pkg`、`sign-pkg`、`inspect-pkg`，`install`/`update` 直接支持 `.apepkg` 文件输入。

## 双向宿主 ABI v2、命令/诊断/原子编辑与细粒度能力门控（PLAN-1208, SD-01）

- **新增扩展点与契约（`abi.rs`）**：`ExtensionRegistry::autoedit_default()` 新增登记 `editor.command/v1`、`editor.diagnostics/v1` 与 `editor.action/v1`（允许载荷 `resource`/`source`/`abc`）。数据校验：`CommandDescriptor`（`id`/`title`/`keybinding?`/`when?`，≤ 64 项且 `id` 唯一）、`DiagnosticItem`（≤ 256 项，UTF-8 字符边界 `start <= end <= text.len()`，非空 `message` ≤ 512 B，严重度 `error|warning|info|hint`）、`ActionEditBatch`（`base_revision` + 升序不重叠 UTF-8 字符边界 `TextEdit[]` ≤ 256 项）。
- **细粒度能力门控与隔离存储**：支持 `editor.read`、`editor.edit`、`storage.plugin`、`fs.workspace.read`（严格工作区根规范化，拒绝 `..`、盘符及符号链接逃逸，单文件 ≤ 256 KiB）与 `net.http:<origin-prefix>`（显式 `http://`/`https://` 源前缀白名单，同步有界单次请求，异步挂起留待 PLAN-1209）。未授权能力由 `require_capability`/`require_http_capability`/`resolve_workspace_read` 拒绝（`ape.permission`）；更新新增能力进入 `Versions.pending` 待 `ApproveUpdate`。`PackageStore::plugin_storage` 为已授权插件提供 `<root>/hosts/<host_id>/storage/<plugin_id>.json` 有界 KV（≤ 64 KiB，原子写替换）。

## 常驻有状态插件会话与安全点在线热替换（PLAN-1209, SD-01）

- **声明生命周期与权限门控**：`ape.plugin/v2` 新增可选 `lifecycle: "stateless" | "resident"`（默认 `"stateless"`），声明 `"resident"` 须同时声明 `code.abc` 权限（缺权返回 `ape.permission`）；`ape.sig/v2` 在存在 `lifecycle` 时将其纳入签名原象绑定。
- **常驻会话与安全点热替换（`resident.rs`）**：`ResidentPluginSession` 驱动 `ace-av-core` `ProgramSnapshot` + `execute_program_steps` + `resume_program_at_call_boundary` + `resume_program_with_resolution`（默认 `RESIDENT_SLICE_STEPS = 4_096`，旧代上限 `MAX_RESIDENT_OLD_GENERATIONS = 32`）。`compile_resident_units` 将插件拆分为 `is_unit` 单函数单元并经 `verify_abc` 与 `ProgramSnapshot::link` 链接。兼容热更新在调用边界安全点零重启切代（保留运行链累加器/局部变量），旧 `ProgramSnapshot` 在排空释放后 `Weak::strong_count() == 0`。
- **单插件故障隔离与可观测指标**：死循环超配额（`ExecLimits`）或外部取消（`CancelFlag`）仅使目标会话进入 `Faulted`/`Stopped` 并记录 `last_fault`，同宿主其他常驻会话与编辑器缓冲/撤销栈完全不受影响。暴露 `ResidentMetrics { plugin_id, generation, slice_count, total_fuel, state, last_fault }` 供宿主监控。

## AutoUI 零 iframe 原生 UI 贡献（PLAN-1210, SD-01）

- **声明式 UI 扩展点与 `ui.render` 权限（`ui.rs`）**：`ExtensionRegistry::autoedit_default()` 新增登记 `ui.panel/v1`、`ui.status/v1` 与 `ui.settings/v1`（允许载荷 `resource`/`source`/`abc`）。挂载 `ui.panel/v1` 或 `ui.status/v1` 须持有 `ui.render` 权限，缺权由 `validate_panel_descriptor` / `validate_status_item` 返回 `ape.permission`。
- **受检视图树原语与预算**：`UiNode` 仅允许 `column`、`row`、`text`、`button`、`badge`、`input`、`toggle`、`select`、`divider`、`list` 十类原语；深度上限 `MAX_UI_DEPTH = 16`、节点上限 `MAX_UI_NODES = 256`、载荷上限 `MAX_UI_BYTES = 32 KiB`，拒绝 `<script`、`javascript:` 等未授权原语。
- **自动设置页派生与持久化**：`derive_settings_form` 直接从 `plugin.atom` 的 `settings` Atom Schema 派生 `SettingsFormField[]` 并合并 `PluginStorage` 已存值；`validate_and_persist_setting` 在写回 `PluginStorage`（键 `settings.<key>`）前强制校验类型、整型 `min`/`max` 与 `enum` `values` 选项，越界输入返回 `ape.resource`。

## 语言智能（`language.intelligence/v1`）与受控外部 LSP 托管（`language.lsp/v1`）（PLAN-1211, SD-01）

- **纯 ABC 语言智能（`lsp.rs`）**：`ExtensionRegistry::autoedit_default()` 登记 `language.intelligence/v1`（允许 `resource`/`source`/`abc`）。`IntelligenceResponse` 返回 `base_revision`、`completions[]`（≤ 256 项）、`hover?` 与 `edits[]`；`validate_intelligence_response` 强制校验 `base_revision == current_revision` 及全部范围的 UTF-8 字符边界。
- **受控外部 LSP 托管（`language.lsp/v1`）**：仅允许 `resource` 载荷，声明 `LspServerSpec { id, language, command, args, binary_sha256?, initialization_options? }`。启动必须持有 `process.lsp` 权限且通过宿主命令白名单与可选可执行文件 SHA-256 校验；`validate_lsp_server_spec` 显式拒绝 shell 元字符与 `..` 路径逃逸。`ManagedLspProcess` 通过 `Stdio::piped()` 直接拉起子进程并绑定规范化工作区 `rootUri`，使用有界 `Content-Length` JSON-RPC 2.0 帧（`MAX_LSP_FRAME_BYTES = 2 MiB`），在 `stop()`/`Drop`/卸载时强杀并回收子进程。

## 浏览器端 ABC WASM／Web Worker 同构执行器（PLAN-1212, SD-01）

- **`ace-av-core` `wasm32` 时钟抽象（`clock.rs`）**：引入 `MonotonicInstant`（原生目标零开销别名为 `std::time::Instant`，`wasm32` 目标为零 panic 单调桩），消除 `abc_verify.rs`、`compact_abc.rs`、`mir_verify/mod.rs`、`av.rs` 在 `wasm32-unknown-unknown` 下的 `Instant::now()` 运行期 panic；桌面墙钟与预算语义零变更。
- **`auto-ape-wasm`（`crates/auto-ape-wasm`）**：导出 `ape_alloc`、`ape_free`、`ape_run_abc_syntax` 及 `run_abc_syntax_json`，对齐桌面 `250,000` 步、`32` 帧、`1 MiB` slot、`128 KiB` 文档、`4096` token 与 UTF-8 半开升序区间校验，由浏览器 `Web Worker` + `WebCrypto Ed25519` 同构驱动，`source` 载荷继续拒绝。

## 生产级多源市场、HTTPS／TUF-lite 防降级与 .apepkg 侧载（PLAN-1213, SD-01）

- **多源索引与 URL 约束（`crates/auto-ape/src/marketplace.rs`）**：`SourceRegistry` 持久化 `<root>/remote_sources.json`，支持多源注册/启停/优先级与 `file://` 本地镜像及 `https://` 远程源（明文 `http://` 拒绝）；`validate_marketplace_url` 阻断不安全协议。
- **TUF-lite 防降级签名索引**：`SignedRemoteCatalog`（`schema_version: "ape.tuf-catalog/v1"`）通过 `sign_tuf_catalog` 生成 Ed25519 签名载荷，由 `verify_and_advance_tuf_catalog` 校验公钥、签名与单调递增 `catalog_version`／`expires_at_ms`（防回滚与过期），并推进本地 `<root>/tuf_state.json` 状态。
- **`.apepkg` 本地侧载**：`sideload_apepkg` 直接校验归档哈希与 Ed25519 签名清单并安装入本地 `PackageStore`，无需在线市场即可完成离线分发与审计。

## APE 开发者工具链（auto ape init/dev/test/publish）与多宿主通用 SDK（PLAN-1214, SD-01）

- **通用宿主 SDK（`crates/auto-ape/src/host_sdk.rs`）**：抽离零 UI 耦合的 `ApeHostSdk`，封装宿主标识绑定、扩展点准入（`ExtensionRegistry`）、安装/更新/增权审批/撤权/卸载/侧载与运行指标快照（`HostMetricsSnapshot`）；新增第三宿主 `automan` 缺省注册表（`ExtensionRegistry::automan_default()`，`tool.command/v1`）。
- **开发者工具链（`crates/auto-ape/src/dev.rs` & `auto-man` `auto ape`）**：提供 `init_plugin_project`（`syntax`/`outline`/`command`/`ui-panel`/`lsp` 五类脚手架）、`test_plugin_project`（声明/越权负控/UTF-8 预算/`.apepkg` 往返契约测试）、`dev_reload_once`（隔离于 `<sandbox_root>/dev-sandbox/` 且带 `[DEV]` 标识，错码保留旧版并输出诊断、修复后恢复且不污染 `trust.json`）及 `publish_plugin_to_tuf_catalog`（打包签名并产出 `ape.tuf-catalog/v1` 索引），并统一接入 `auto ape <subcmd>` CLI。

## 真实 HTTPS/TLS、浏览器实包 WASM 与 `dev --watch` 后台监听（PLAN-1227, SD-01）

- **真实 HTTPS/TLS 传输（`crates/auto-ape/src/remote.rs`, `marketplace.rs`）**：复用 `ureq` + `rustls`（`ring` + `webpki-roots`，支持注入测试/企业根证书）实现 `https_get_bounded`，保持 `redirects(0)`、5s 超时、`Content-Length` 截断检查与 256 KiB 下载上限；`fetch_and_verify_tuf_catalog_with_roots` 与 `install_from_tuf_source_with_roots` 将 HTTPS 拉取、TUF-lite 防降级验签、SHA-256 校验与 `.apepkg` 事务安装打通。
- **浏览器实包 WASM 执行（`auto-ui-tools` `editorBridge.ts`）**：支持 `wasmUrl` 与 `entry.signature`/`entry.pubkey`；当 `wasmUrl` 非空时预编译并缓存 `WebAssembly.Module`，经 `WebCrypto Ed25519` 验签后在独立 `Web Worker` 实例化 `auto_ape_wasm.wasm` 执行 `.abc` 并支持死循环超时强杀；`wasmUrl` 为空时保持 `PLAN-1201` 兼容拒绝。
- **`auto ape dev --watch`（`auto-man` `cmd_ape.rs`）**：通过 `notify::recommended_watcher` 递归监听 `pac.at` / `plugin.at` / `payload/`（默认 150ms 防抖），实时刷新 `<sandbox>/dev-sandbox/state.json`，错码保留旧代并输出诊断。


## Diff 扩展点（`diff.filter/v1`、`diff.provider/v1`）与原生桥接 `9927`/`9928`（PLAN-1239, Wave VI-A1, SD-01）

- **`auto-text-core` 扩展构建器（供①）**：保留 `diff_files_envelope`（9915）与 `diff_files_envelope_window`（9921）及 `build_rows`/`build_rows_windowed` 逐字节不变（`frozen ③`）。新增 `FilterRuleSet`（`ignore_leading_trailing_ws`、`ignore_all_ws`、`line_comment_prefixes`、`unimportant_regex`；最多 64 条、正则 ≤ 256 B、`size_limit`/`dfa_size_limit` 256 KiB 防 ReDoS、50 MiB 大文件自动跳过）与 `DiffExtOptions` / `diff_lines_envelope_ext` / `diff_files_envelope_ext`，输出 `rows[].imp`（`important` | `unimportant`）、`rows[].orig_lo`/`orig_ro`、`hunks[].important`、`important_adds`、`important_dels`、`unimportant_hunks`，支持 `hide_unimportant` 过滤。
- **`diff.filter/v1`（供②）**：在 `ExtensionRegistry::autoedit_default()` 登记，允许 `resource`（`ape.diff-filter/v1` JSON ≤ 16 KiB、≤ 64 条、单正则 ≤ 256 B）、`abc`（须 `code.abc`）与首方 `source`（≤ 256 KiB 小文件门控；第三方 `source` 继续按 PLAN-1199 拒绝）；禁止任何 `fs.*` / `net.*` 权限。
- **`diff.provider/v1` 与 `av.text-entry.str/1`（供③）**：在 `ExtensionRegistry::autoedit_default()` 登记，仅允许 `abc`（须 `code.abc`）与首方 `source`，禁止 `Resource` 与任何 `fs.*` / `net.*` 权限。`ace-av-core` 新增 `TEXT_STR_ENTRY_CAPABILITY = "av.text-entry.str/1"` 支持 `main(input str) str` 返回值脱离 guest `StrArena` 并保持 `arena.live() == 0`。`DiffProviderRunner` 强制单侧默认 ≤ 512 KiB（可配上限 ≤ 1 MiB）、500,000 steps / 32 frames / 2 MiB slot / 150 ms 墙钟 + `CancelFlag`、`canonical_lines` 完整性校验（`lines` 与 `orig_line` 长度对齐、行数 ≤ 32,768、单行 ≤ 16 KiB、诊断 ≤ 64 条），超限/诊断错/trap/取消/坏输出一律结构化降级回原生文本 Diff（`DiffFallbackNotice`），绝不静默。
- **Step 1 原生桥接端点（供⑤）**：`auto-lang-core` 注册原生 `9927`（`auto.code_editor.ape_diff_catalog` / `code_editor_ape_diff_catalog() -> str`）与 `9928`（`auto.code_editor.ape_diff` / `code_editor_ape_diff(path_a, path_b, ctx, provider_id, filter_id, hide_unimportant) -> str`），同步打通 `CodeEditorHostProvider`、`a2r_std::diff`、`auto-ui-runtime` 与 `auto-ui-compiler`（兼容 merged / split / a2r）。

## 主区插件页签（`ui.editor_tab/v1`）、`UiNode::Table` 与原生桥接 `9943..=9946`（PLAN-1241, Wave VI-A2, SD-01）

- **受检表格原语 `UiNode::Table`（`ui.rs`）**：新增 `TableColumn`、`TableCell`、`TableRow` 与 `UiNode::Table { id, columns, rows, total_rows, offset, row_action }`（整体计为 1 个 `UiNode`），独立上限 `MAX_TABLE_COLUMNS = 32`、`MAX_TABLE_ROWS = 200`、`MAX_TABLE_CELL_BYTES = 512`、`MAX_EDITOR_TAB_VIEW_BYTES = 512 KiB`，强制 `offset + rows.len() <= total_rows`、单元格列数对齐与 `contains_unsafe_markup` 拒绝 `<script`/`javascript:`。同步升级 `DiffProviderOutput::StructuredTable` 为类型化结构并增加 `structured_table_to_ui_node` 视口分页投影辅助。
- **`ui.editor_tab/v1` 三层对象模型（`editor_tab.rs`）**：在 `ExtensionRegistry::autoedit_default()` 与新增 `ExtensionRegistry::autoscape_default()` 登记，强制 `ui.render` 权限（`Abc` 另须 `code.abc`，第三方 `source` 维持拒绝）。Package 层 `TabDescriptor`（`tab_type`、`title`、`icon?`、`activation[]`、`supports_multiple_instances`、`view?`）→ Session 层复用 `TextStrCodeProvider`（`av.text-entry.str/1`；500,000 steps / 32 frames / 2 MiB slot / 150 ms + `CancelFlag`）→ ViewInstance 层 `EditorTabManager` / `EditorTabInstance`（上限 `MAX_OPEN_EDITOR_TABS = 32`，每实例独立 `tab_id` 与 `state`，单调 `request_gen` 经 `commit_async_result` 丢弃过期/已关闭回调，单页故障仅标记 `Faulted` 并保留 `last_good_view`，`reconcile_catalog` 在热更/撤权时取消在途请求并退场）。
- **Step 2 原生桥接端点（`9943..=9946`）与脚手架（`dev.rs`）**：`auto-lang-core` 注册原生 `9943`（`code_editor_ape_tab_open`）、`9944`（`code_editor_ape_tab_event`）、`9945`（`code_editor_ape_tab_close`）、`9946`（`code_editor_ape_tab_view`），经 `CodeEditorHostProvider`、`a2r_std::ape`、`auto-ui-runtime` 与 `auto-ui-compiler` 端到端打通（标量 JSON 返回，错误走 `err` 字段不 raise）。`DevTemplate` 新增 `DiffFilter`、`DiffProvider`、`EditorTab` 三套 `auto ape init` 模板。

## 受控任务执行原语（`process.task/v1`）与原生桥接 `9947..=9950`（PLAN-1244, Wave VI 底座 B, SD-01）

- **`process.task/v1` 声明与安全边界（`task.rs`）**：在 `ExtensionRegistry::autoedit_default()` 与 `ExtensionRegistry::automan_default()` 登记，仅允许 `Payload::Resource`（`tasks.json` ≤ 16 KiB、≤ 32 条 `TaskSpec`），强制 `CAP_PROCESS_TASK = "process.task"` 权限。`validate_task_spec` 与 `validate_extra_task_args` 强制命令白名单、禁 shell 元字符（`| & ; > < $ \` \n \r \0`）、工作区相对目录 `cwd_rel` 防符号链接逃逸、高危环境变量黑名单（`PATH`/`LD_PRELOAD`/`DYLD_*`/`RUSTC_WRAPPER`/`PYTHONPATH`/`NODE_OPTIONS` 等）、可选可执行文件 SHA-256 校验、超时上限 `300s`（默认 `30s`）与输出上限 `4 MiB`（默认 `1 MiB`）。
- **双流增量读取与强制回收（`ManagedTaskProcess` / `TaskManager`）**：`Command::new` 无 shell `Stdio::piped()` 拉起子进程，双后台读线程按单调 `seq` 增量写入有界缓冲；超输出上限时置 `output_truncated = true` 并继续排空管道防子进程死锁；超时、`cancel_task`、`reconcile_catalog`（热更/撤权）与 `Drop` 均执行 `kill()` + `wait()` 强制回收，并发上限 `MAX_CONCURRENT_TASKS = 8`。内置 `parse_task_problems` 支持 `auto` / `rustc` / `gcc` 诊断解析（含 Windows 盘符路径，上限 256 条）。
- **原生桥接端点（`9947..=9950`）与脚手架（`dev.rs`）**：`auto-lang-core` 注册原生 `9947`（`code_editor_ape_task_catalog`）、`9948`（`code_editor_ape_task_run`）、`9949`（`code_editor_ape_task_poll`）、`9950`（`code_editor_ape_task_cancel`），贯通 `CodeEditorHostProvider`、`a2r_std::ape`、`auto-ui-runtime` 与 `auto-ui-compiler`（标量 JSON 返回，错误走 `err` 不 raise）。`DevTemplate::ProcessTask`（`process-task`）加入 `auto ape init`。

## 视口增量高亮（`editor.syntax/v2`）、折叠（`editor.folding/v1`）与装饰（`editor.decoration/v1`）（PLAN-1295, Wave VI 底座 C, SD-01）

- **`editor.syntax/v2` 视口切片协议（`editor_view.rs`）**：在 `ExtensionRegistry::autoedit_default()` 登记，允许 `Payload::Resource`（`ViewportSyntaxRules` ≤ 16 KiB，关键词 + 行注释 + 跨行块注释 + 字符串字面量 + 数字，O(N) 零回溯）、`Payload::Abc`（须 `code.abc`）与首方 `Payload::Source`（经 `av.text-entry.str/1`；`250_000` steps / `32` frames / `1 MiB` slot / `50 ms` + `CancelFlag`，第三方 `source` 维持拒绝）。单次视口上限 `128 KiB` / `512` 行、`carry_state`/`next_state` ≤ `1 KiB`、输出严格升序不重叠 UTF-8 字节区间（≤ `4096` token），`document_revision` 过期返回 `Error::Conflict`。
- **`editor.folding/v1`（`editor_view.rs`）**：登记至 `autoedit_default()`，支持 `MarkerPair` / `DelimiterPair` / `IndentBlock` 三类声明式策略及 `Abc`/首方 `Source`。`validate_folding_response` 强制 `start_line < end_line`、落在切片与 `total_lines` 边界内、严格升序去重（≤ `2048` 项）与 `collapsed_text` ≤ `64 B` 安全校验。在 `auto-ui-runtime` `CodeEditorCore` 上以 `(generation, revision)` 优先覆盖默认 `{}` 折叠，撤权或无插件时自动回退原折叠启发式。
- **`editor.decoration/v1`（`editor_view.rs`）**：登记至 `autoedit_default()`，支持 `inlay_hint` / `line_end` / `gutter_badge` / `line_highlight` 四类只读装饰（`DecorationTone` 8 语义色），声明式规则采用零 ReDoS 字面量匹配；`validate_decoration_response` 强制视口行边界、`col_byte` UTF-8 字符边界、≤ `512` 项、文本 ≤ `128 B`、hover ≤ `512 B`，拒绝控制字符与 `<script`/`javascript:` 等不安全标记。通过 `DecorationDraw` 投影至 `EditorDrawList.decorations`，撤权或失败立即清空。
- **原生桥接端点（`9951..=9953`）与脚手架（`dev.rs`）**：`auto-lang-core` 注册原生 `9951`（`code_editor_ape_syntax_viewport`）、`9952`（`code_editor_ape_folding`）、`9953`（`code_editor_ape_decorations`），贯通 `CodeEditorHostProvider`、`a2r_std::ape`、`auto-ui-runtime` 与 `auto-ui-compiler`。`DevTemplate` 新增 `SyntaxV2`（`syntax-v2`）、`Folding`（`folding`）、`Decoration`（`decoration`）。

## LSP 深度符号桥接与文档事件钩子（`9954..=9957`）（PLAN-1296, Wave VI 底座 D, SD-01）

- **类型化 LSP 协议与会话管理（`lsp.rs`）**：`ManagedLspProcess::request` 跳过服务端异步推送通知（`MAX_LSP_SKIPPED_NOTIFICATIONS = 64`）直至匹配 `id` 并映射 JSON-RPC `error`；新增 `initialize`、`did_open`/`did_change`/`did_save`/`did_close`、`document_symbols`（兼容树状 `DocumentSymbol[]` 与扁平 `SymbolInformation[]`，限深 `16`、限总数 `1024`）、`definition`/`references`（兼容 `Location` / `Location[]` / `LocationLink[]`，限 `512`）与 `formatting`（UTF-16 ↔ UTF-8 字节偏移转换含代理对/CRLF 校验，经 `lsp_text_edits_to_action_batch` 排序并通过 `validate_action_edits` 校验）。`LspSessionManager` 按 `plugin_id::language::workspace_root` 复用/隔离受控会话（上限 `8`），并在热更/撤权时由 `reconcile_catalog` 强杀回收子进程。
- **文档生命周期钩子（`pkg.rs` / `store.rs` / `abi.rs`）**：`validate_activation_event` 与 `Catalog::matching_document_event` 支持 `on_did_open:` / `on_did_change:` / `on_did_save:` / `on_did_close:`（支持语言、`*.ext` 与 `*`）。`DocumentEventDispatcher` 对 `did_change` 强制修订号单调栅栏与默认 `150 ms` 防抖，`did_open`/`did_save`/`did_close` 直通并在 `did_close` 清理按 URI 状态。
- **双轨 Outline 与原生桥接 `9954..=9957`**：`auto-lang-core` 注册 `9954`（`code_editor_ape_lsp_symbols`，LSP 活跃走 `documentSymbol` + `project_lsp_symbols_to_outline`，不可用/撤权自动回退 `editor.outline/v1` `syntax_fallback`）、`9955`（`code_editor_ape_lsp_navigate`）、`9956`（`code_editor_ape_lsp_format`）与 `9957`（`code_editor_ape_doc_event`），贯通 `CodeEditorHostProvider`、`a2r_std::ape`、`auto-ui-runtime` 与 `auto-ui-compiler`。

## 宿主工具扩展点（`harness.tool/v1`）（PLAN-1333, SD-01）

- **点常量与再导出（`crates/auto-ape/src/host_sdk.rs`）**：新增 `pub const HARNESS_TOOL_POINT: &str = "harness.tool/v1"`，与 `tool.command/v1` 并列并随库根再导出，宿主引用该点不必手写字面量。声明白名单（`pkg.rs` `Contribution::verify_decl`）与候选准入（`store.rs` `admit_candidate_for_point`）各并入该点；`CURRENT_HOST_API` 保持 `(1,0,0)`。
- **载荷与入口契约**：`ape.plugin/v2` 声明该点、`payload: "abc"` 的贡献可经 `pack_apepkg` 与 `sideload_apepkg` 打包安装；入口为 `main(input str) str`（closures ABC，`av.text-entry.str/1`）。
- **准入不透明、执行归宿主**：候选准入把该点并入命令类分支，ABC 按不透明代码候选直接放行，准入不做入口签名校验（更严格的 `TextStrCodeProvider::load` 校验显式延后）；有界执行、预算与权限检查全部归属宿主，auto-ape 不解释该点载荷。未列出的点继续返回 `Error::Compatibility`；撤销/授权等既有安装生命周期行为对该点不变。

## 零权限增量 CST 解析器扩展点（`editor.parser/v1`）（PLAN-1433, Wave VII-A, SD-01）

- **契约与零权限边界（`crates/auto-ape/src/parser_point.rs`）**：新增 `EDITOR_PARSER_POINT = "editor.parser/v1"` 与 `EDITOR_PARSER_SCHEMA = "editor.parser.manifest/v1"`，在 `autoedit_default()` / `autodown_default()` / `autoscape_default()` / `automan_default()` 白名单注册为仅允许 `Payload::Resource`；`CURRENT_HOST_API` 维持 `(1, 0, 0)`。`EditorParserManifest`（`#[serde(deny_unknown_fields)]`，`parser_manifest.json` ≤ 64 KiB）绑定 `grammar_entry`（`grammar.apg`，`APG1`/`APG2`，`container_version ∈ 1..=2`）、`grammar_sha256`、`grammar_blake3`、`scanner_abi >= 1`、`parser_abi >= 1` 及可选 `symbols_entry`/`symbols_sha256`/`symbols_blake3`（单资产上限 `MAX_EDITOR_PARSER_ASSET_BYTES = 512 KiB`）。`validate_editor_parser_permissions` 强制拒绝任何宿主权限；路径穿越、未知字段、坏摘要或超限均 fail-closed。
- **包生命周期与存储（`pkg.rs` / `store.rs`）**：新增 `PackageStore::read_editor_parser_bundle` 校验并读取 `manifest` + `grammar_apg`（及可选 `symbols`）；打包、侧载、缓存与 GC 完整纳入资产 blob 摘要校验与引用追踪。
- **`auto-parser` 双轨发射与 Layer A 纯净边界**：`auto-parser pack`（`embed_apg: true`）在保留 `syntax_v2.json` / `folding.json` / `outline.json` 旧版静态 JSON 投影的同时发射 `editor.parser/v1`（`parser_manifest.json` + `grammar.apg`）；`inspect-pkg` 校验清单绑定、ABI 与篡改拒收。`auto-ape`（默认特征）、`auto-parser-core` 与 `auto-parser-cli --no-default-features` 均零 `ace-core` / `ace-lowering` / `auto-parser-dialect` 依赖。
- **宿主增量会话与回收（`auto-ui-runtime` `ui::code_editor::core::ape_parser`）**：因 `ParserSession`/`InjectionSession` 内部含 `Rc`，活跃会话按编辑器 key 托管于 `thread_local!` 映射（零 `unsafe`），`CodeEditorCore` 仅镜像 `Send + Sync` 的 `ParserMeta`。文档 ≤ `MAX_APG_INCREMENTAL_BYTES`（512 KiB）时优先走 `editor.parser/v1`（`source: "apg_cst"`）驱动 `HLQ1` 视口高亮、`INJ1` 混合注入（按活跃 `editor.parser/v1` 包构造 `LanguageRegistry`，目录修订变化自动重建）、`FLD1` 折叠、`OUT1` 嵌套树状大纲及 `ERROR`/`MISSING` 诊断；超阈值或无 `editor.parser/v1` 时自动回退静态 JSON 投影。`publish_catalog_update` / `evict_retired_artifacts` 清理已退役代次的缓存 `CachedApgBundle`、`BufferParserState`、`ParserMeta` 与关联诊断。

## Tier A 轻量符号与跨文件导航主轨（`SYM1` / `WorkspaceSymbolIndex`）（PLAN-1434, Wave VII-B, SD-01）

- **`symbols.at` → `SYM1` v1 扩展段（`auto-parser-core/src/symbols.rs`、`apg.rs`、`pack.rs`）**：在 `APG1`/`APG2` 引入 `FLAG_HAS_SYMBOLS = 1 << 5`（旧包无该位保持 100% 兼容）；`auto-parser pack` 在存在 `symbols.at` 时编译并嵌入 `symbols.sym1`，并在 `parser_manifest.json` 写入 `symbols_entry` / `symbols_sha256` / `symbols_blake3` 由 `auto-ape` 与 `inspect-pkg` 双校验。提取规则遵循冷函数体跳过策略，仅基于 `(kind, name, scope_path, params, ret_hint, doc_summary)` 与导入项计算 `interface_hash`（排除函数体文本与字节/行偏移）；全程纯 Layer A，零 `ace-core` / `ace-lowering` / `auto-parser-dialect` 依赖。
- **有界进程内 `WorkspaceSymbolIndex`（`workspace_index.rs`、`ape_parser.rs`）**：`Send + Sync` 无 `Rc`，按 `(workspace_root, plugin_id, generation)` 隔离；默认预算 `512` 文件 / `512 KiB` 单文件 / `16 MiB` 总量，支持 `CancelFlag` 中止与目录懒扫描。仅修改冷函数体时保持 `interface_hash` 不变、不递增 `cross_file_rebuilds`；修改声明/签名/导入时精准刷新并联动 `DocumentEventDispatcher`（`did_open`/`did_change`/`did_save`/`did_close`）。卸载/退役时随 `evict_retired_artifacts` 回收归零。
- **统一双轨符号与导航优先级**：`code_editor_ape_lsp_symbols` 按 **`"lsp"`（显式启用且就绪）→ `"tier_a"` → `"apg_cst"` → `"syntax_fallback"` → `"none"`** 解析；`code_editor_ape_lsp_navigate` 支持 `definition`/`references`/`hover`（外部 LSP 未启用、崩溃或撤权后自动无缝退回 `"tier_a"` 并返回 `locations` 与签名/文档 `hover`）。

## 承载形态声明、`native_cdylib`、`UiNode::Image` 与 `explorer.preview/v1`（PLAN-1587, SD-01）

- **承载形态模型与防误配裁决（`crates/auto-ape/src/preview.rs`）**：`ape.plugin/v2` 新增可选 `state_model`（`stateless` | `shared_state` | `scheduled`）与 `hosting`（`supported[]`、`default`、`abi?`），`ape.plugin/v1` 显式拒绝；`ape.sig/v2` 仅在字段存在时追加 `state_model=`/`hosting=` 行，保证既有 v2 包原象逐字节不变。`HostingSpec::verify` 与 `resolve_effective_hosting_mode` 强制执行：`shared_state`/`scheduled` 仅允许 `supported == ["service"]` 且拒绝运行期覆写为其他形态；`trust_allows_inproc_cdylib == false` 时拒绝覆写为 `cdylib`。
- **`Payload::NativeCdylib` 与强制签名信任门控（`store.rs` / `pkg.rs` / `trust.rs`）**：新增 `Payload::NativeCdylib`（默认清单 `native_manifest.json`，`schema = "ape.native-cdylib/v1"` ≤ 64 KiB），按 target triple（首期内置参考 `x86_64-pc-windows-msvc` / `aarch64-unknown-linux-gnu` / `x86_64-unknown-linux-gnu`）绑定 `native/*.{dll,so,dylib}` 与 SHA-256。`.apepkg` 实行分级体积预算：仅符合 `native/*.{dll,so,dylib}` 的受声明原生二进制条目享 `16 MiB` 单项 / `32 MiB` 整包上限，**非原生条目总量仍恒锁 `≤ 2 MiB`、单项恒锁 `≤ 256 KiB`**，且解包拒绝任何未被 `NativeCdylibManifest` 引用的 `native/` 条目。`TrustConfig::verify_package` 对含 `Payload::NativeCdylib` 的包强制要求已登记信任发布者 Ed25519 签名（即使 `require_signed == false`）与 `code.native_cdylib` 权限。`PackageStore::read_native_cdylib_artifact` 负责按目标架构读取并校验二进制，打包、解包、缓存与卸载 GC 均完整纳入二进制 blob 引用追踪。
- **`UiNode::Image` 与 `explorer.preview/v1`（`ui.rs` / `host_sdk.rs`）**：`UiNode` 新增 `Image { asset_handle, width?, height?, fit, alt? }`（`ImageFit`: `contain` | `cover` | `scale_down`），`asset_handle` 仅允许不透明句柄或 `/api/preview/asset/<opaque-token>`，显式拒绝 `http://`、`https://`、`file://`、`data:`、`blob:`、`vbscript:`、`..` 与危险标记。新增 `EXPLORER_PREVIEW_POINT = "explorer.preview/v1"`、`CAP_PREVIEW_FILE_READ = "preview.file.read"`、`ExtensionRegistry::autoexplorer_default()`（允许 `Resource`/`Abc`/`NativeCdylib`）及 `ApeHostSdk::for_autoexplorer(root)`；`CURRENT_HOST_API` 维持 `(1, 0, 0)`。

## 原生预览双模执行层（`NativePreviewCdylib`、`ape-service-host` 与 `PreviewDispatcher`）（PLAN-1604, SD-01）

- **`ape.preview.cabi/v1` 进程内加载器（`crates/auto-ape/src/preview_host.rs`，`#[cfg(not(target_arch = "wasm32"))]`）**：新增 `NativePreviewCdylib`，经 `libloading 0.8` 懒加载并按路径缓存于进程级 `OnceLock<Mutex<BTreeMap>>`（永不调用 `FreeLibrary`）。每次调用 `ape_preview_render` 均经 RAII `ResponseGuard` 调 `ape_preview_response_free` 释放 C 侧缓冲；返回的 `UiNode` 经 `validate_ui_node` 校验；`PreviewStatusCode` 冻结 `ok`/`cancelled`/`unsupported`/`corrupt`/`budget_exceeded`/`io_error`/`internal_error`。
- **通用进程外宿主 `ape-service-host` 与 `ServicePreviewClient`**：新增 `crates/auto-ape/src/bin/ape-service-host.rs` 加载同一 `cdylib` 在独立进程执行预览，使用无 shell `Stdio::piped()`、4 字节 LE 长度帧与 `MAX_SERVICE_REQUEST_BYTES = 256 KiB` / `MAX_SERVICE_FRAME_BYTES = 20 MiB` 硬上限；超时或取消路径执行 `kill()` + `wait()` 且不阻塞于孙进程占用的管道 `reader.join()`。
- **统一双模调度器 `PreviewDispatcher`**：复用 `resolve_effective_hosting_mode` 强制执行 `trust_allows_inproc_cdylib` 信任门控（拒绝不受信 `cdylib` 覆写，允许 `service`），将已验证二进制按 `<store_root>/cache/<sha256>/<filename>` 内容寻址落盘缓存，实现 `HostingMode::Cdylib` 与 `HostingMode::Service` 零代码切换。`auto-ape-wasm` 通过目标门控保持零 `libloading` 依赖。

## `explorer.preview/v1` 原生桥接端点 `9958..=9960`（PLAN-1605, SD-01）

- **能力归属与签名（`widget.host/1`）**：在 `auto-host-runtime`（`host_capabilities.rs`、`native_intrinsics.rs`、`native_std.rs`）、`ace-core`（`widget_host_ops.rs`）、`ace-av-core`（`widget_host.rs`）与 `a2x-ts`（`widget_scope.js`）统一注册 3 个标量 JSON / 布尔原生操作（不强依赖 `code-editor` / `widget.editor/1`）：
  - `9958`: `explorer_ape_preview_catalog() -> str` / `auto.widget.explorer.ape-preview-catalog.v1`
  - `9959`: `explorer_ape_preview_render(path: str, surface: str, max_w: i32, max_h: i32, seq: i32) -> str` / `auto.widget.explorer.ape-preview-render.v1`
  - `9960`: `explorer_ape_preview_cancel(seq: i32) -> bool` / `auto.widget.explorer.ape-preview-cancel.v1`
- **非抛错缺席语义与宿主注入**：新增 `ExplorerPreviewHostProvider` trait 及进程级默认安装/获取/清除入口（`set_process_default_explorer_preview_host_provider[_if_absent]` / `process_default_explorer_preview_host_provider` / `clear_process_default_explorer_preview_host_provider`）。未挂载宿主 provider 时一律返回 `Ok(...)` / `{"ok":false,"status":"unavailable",...}` 与 `false`，永不 trap 或抛错。`ac.host.table/10` 保持不变。
