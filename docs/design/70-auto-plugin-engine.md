# 70 · Auto Plugin Engine（APE）架构设计

**状态**　r4，2026-12-22。首期（[PLAN-1183](../plans/archive/1183-ape-autoedit-syntax.md)）、Wave I（[PLAN-1197](../plans/archive/1197-ape-desktop-language-packs.md) ～ [PLAN-1201](../plans/archive/1201-ape-browser-resource-host.md)）、Wave II ～ Wave VI（[PLAN-1207](../plans/archive/1207-ape-v2-multi-contribution-and-apepkg.md) ～ [PLAN-1214](../plans/archive/1214-ape-developer-toolchain-and-third-host-sdk.md)、[PLAN-1227](../plans/archive/1227-ape-product-last-mile-e2e.md)、[PLAN-1239](../plans/archive/1239-ape-diff-extensions.md)、[PLAN-1241](../plans/archive/1241-ape-editor-tab-ui.md)、[PLAN-1244](../plans/archive/1244-ape-process-task.md)、[PLAN-1295](../plans/archive/1295-ape-editor-viewport-fold-decor.md)、[PLAN-1296](../plans/archive/1296-ape-lsp-bridge-and-doc-hooks.md)）及 [PLAN-1333](../plans/archive/1333-ape-harness-tool-point.md)（`harness.tool/v1`）均已交付归档；r4 增补 §13 定义面向“零外部重型进程”的 **Wave VII：ParserGen 增量 CST、进程内 Tier A 轻量符号引擎与三层语言智能架构**。

阶段依赖、后续计划与交付状态见 [APE 交付路线](strategy/ape-delivery-roadmap.md)。

## 1. 设计动机与已有能力

AutoEdit 应能在用户打开文件时才装入匹配的语言包，更新时保留正在编辑的缓冲区。插件作者可以先发布一份声明式语法，再为同一个扩展点编写 Auto 函数。宿主只依赖扩展点的输入、输出和生命周期约定。

ACE 的[模块包](../specs/ace-migration/m2-modules.md)已有版本与内容身份、包图绑定和按代初始化。[ABC 准入](../../experimental/ace/crates/av-core/src/abc_verify.rs)区分已校验单元与可执行闭包。[AV](../../experimental/ace/crates/av-core/src/av.rs)提供执行预算和取消，[常驻执行器](../../experimental/ace/crates/av/src/resident.rs)有安全点和在途旧代引用。APE 在其上增加宿主贡献表、插件级授权、安装状态和事务发布。ABC 是 AV 消费的可移植字节码。预编译能省去源码前端，装载时仍须校验和链接。

独立 AutoEdit 的 `SyncByteMeta` 目前将普通标签页设为 `auto`、大文件设为 `plain`。AutoUI 的原生高亮包含 syntect 默认集合、静态 Tree-sitter 路由和进程期配置缓存。首次按需加载需要沿编辑控件实际使用的着色路径取证。产品另有远程语法下载与发行包体积目标（auto-edit 供⑭），首期用本地包独立验证生命周期。

## 2. 组件与所有权

| 所有者 | 输入与责任 | 交给下一层 |
|---|---|---|
| Host（AutoEdit） | 发布扩展点版本、输入输出类型、调度时机、冲突策略和权限上限。持有文档、撤销栈、选择、主题和绘制状态 | 只读请求，接收经检验的结果 |
| APE（AutoLang） | 读取声明，维护已安装索引、当前路由、版本存储、激活任务、授权与代次。按内容身份选取对应载入器 | 经宿主策略准入的实例或资源句柄 |
| 资源适配器（AutoUI） | 在有界解析环境中读取声明式语法，管理可回收的已编译规则；将引擎结果投影为统一 token | 批量 token 结果 |
| ACE / AV（AutoLang） | 开发态编译包源码，发行态解码 ABC 闭包；校验导入、导出及 profile，绑定当代许可，带预算执行 | 同一扩展点结果或有分类的失败 |

APE 识别宿主登记的扩展点描述符。每个描述符包含带命名空间的 ID、主版本、输入输出 schema、激活条件类型、单选或聚合策略和适配器。未来其它 Host 可按同样的合同登记自己的扩展点；编辑器的文件名和 token 类型归 AutoEdit 契约。

## 3. 作者声明与包身份

作者在 Auto 声明中填写元数据。打包工具将允许的静态字段投影为 Atom 清单，并计算载荷摘要。发现阶段只解析数据，任何顶层求值都不能成为枚举已装插件的前提。下例为提议的作者表面，字段语义为本设计合同，实际拼写在首期用前门样本固定。

```auto
plugin {
    id: "autoedit.toml"
    version: "1.0.0"
    contributes {
        point: "editor.syntax/v1"
        language: "toml"
        suffixes: [".toml"]
        resource: "syntax/toml.rules"
    }
}
```

清单另含 schema 版本、载荷种类、包内相对路径到 SHA-256 的映射、所需能力；代码载荷还须指定导出入口、ABI 和 ACE profile。每项贡献选择一种载荷。源码与 ABC 验证使用同一实现的两个独立包构建。安装器拒绝重复身份歧义、未知必需字段、越界路径及不支持的主版本。发布内容不可变，以摘要区别构建。宿主索引记录提供者、匹配键、可用版本与当前选择。显式语言选择优先于后缀；同后缀存在多个候选时采用已保存的提供者选择，否则报告冲突并保留基础显示。大文件的 plain 策略优先于匹配。

## 4. editor.syntax/v1

输入为文档实例及修订号、语言 ID、UTF-8 文本快照和请求区间。v1 允许普通文件整篇着色，接口支持按批返回。跨行规则须取得所需上下文。输出为按起点升序、互不重叠的半开字节区间和宿主认识的 token 类别；空白或未匹配处使用默认样式。宿主验证正长度、边界、UTF-8 字符边界、类别和结果数量，再映射当前主题。源码或 ABC 插件只接收文本数据，无编辑缓冲区指针。

每次派发捕获插件代次、文档实例及修订号；收取结果时三项仍匹配才可绘制。换包或回滚时使关联标签页的着色缓存失效并重着色。删除、未知语言、加载失败均回到宿主基础显示。编辑、保存、光标和撤销状态始终由编辑器持有。

## 5. 安装、按需激活和事务

| 操作 | 可见变化 | 失败、并发及回收 |
|---|---|---|
| 安装 / 启动 | 显式安装时校验本地包并登记元数据。重启只读索引；未命中时不读取载荷、不实例化 AV | 索引引用不可变内容。未完成的暂存版本不可发现 |
| 首次命中 | 后台加载匹配包；并发请求按摘要和代次共享一次准备。编辑器可先显示正文 | 失败释放候选并给出原因；新包安装或显式重试可重新准备 |
| 热更新 | 旁路校验候选及固定探测输入，原子替换当前版本，发出一次重着色通知 | 发布以预期旧代为条件，与删除或另一次更新竞争失败即丢弃候选；准备失败旧包继续服务 |
| 主动回滚 | 保留一个前一可用版本的磁盘内容，重新准入并以**新代次**切回；已打开文档重着色 | 权限按当前政策重算；旧版不可用或校验失败则保持当前版。重启恢复最后一次成功选择 |
| 禁用 / 卸载 | 先撤路由与授权、取消在途工作，发布基础显示；卸载还移除持久安装记录 | 在途旧结果丢弃，最后持有者退出后回收实例、缓存与未被引用的包内容；重复卸载幂等 |

持久索引通过完整写入临时文件和原子替换发布；内存路由按同一事务串行切换。启动根据最后提交的索引恢复。旧代引用的作用限于安全排空，磁盘上的回滚版本无需占用活动实例。失败诊断分别标明清单、兼容、资源解析、代码准入、授权、预算和执行阶段。

## 6. 信任与资源边界

首期信任入口为明确安装的本地包。摘要绑定所选内容；发布者认证和远端下载属于另一个交付面。高亮实例只获得本次文本和返回 token 的能力。源码编译和 ABC 入站共同限制导入，禁止通过平台服务、FFI 或编译期求值取得额外宿主权限。取消与资源回收覆盖候选、活动实例及退休代。

宿主分别限制包及解码体积、解析/前端工作量、AV fuel、内存、结果数量与挂起任务。原生正则执行不受 AV fuel 约束，首期资源格式须选择复杂度有界的规则子集或可终止的执行环境。预算拒绝可诊断，UI 线程不等待耗尽的插件。开放第三方分发前另行验证发布者信任、编译与执行隔离、撤销和升级权限。本设计不作跨引擎性能排名。

## 7. 首期路线与评估

先在独立 AutoEdit 的 Windows 原生编辑窗口接一份本地 TOML 规则包，观测匹配前后的载荷读取、激活、内存持有和最终着色。再以同一扩展点接入 Auto 实现及其独立 ABC 发行件，删除源码后复测，检查导出真实执行和逐项 token 金样。分别记录冷启动、首次命中、重复命中、更新生效用时和排空后的存活计数。后续 Host 和 Web 可复用清单与 token 合同；浏览器执行后端、全量语法迁移、插件市场与远程原生语法分发各需独立验证。

## 8. 渐进式载荷光谱与 `ape.plugin/v2` 多贡献模型

APE 与 VS Code / Chrome / Zed 的核心架构差异在于**静态零求值包描述 + 渐进式载荷光谱**：同一扩展包可通过静态 `plugin.at` → `plugin.atom` 声明多个贡献点，作者可按需从“零代码声明式规则/查询”平滑演进到“纯函数 ABC”、“安全点常驻有状态 ABC”以及“AutoUI 原生声明式面板”，无需跨越工具链断层。

- **多贡献与激活事件（`ape.plugin/v2`）**：向下兼容 `ape.plugin/v1`。`v2` 允许单包声明 `contributes: [...]` 列表（每项独立绑定 `point`、`language`/`suffixes`、`payload` 及可选入口），并显式声明 `activation_events`（`on_language`、`on_command`、`on_view`、`on_workspace_contains`、`on_startup` 受限门控）、`host_api` 最低兼容版本、插件间 `dependencies` 及 `settings` Atom Schema。
- **单文件归档（`.apepkg`）**：以确定性单文件归档承载清单、声明、载荷与 Ed25519 签名（`ape.sig/v2` 覆盖整包规范化树），支持本地安装、离线侧载与远端分发统一校验。

## 9. 双向宿主 ABI v2、能力门控与安全点在线热替换

为支持完整 IDE 与浏览器扩展语义，APE 从首期的单向纯文本函数扩展为受能力门控的双向结构化宿主 ABI 与常驻会话：

- **双向编辑器扩展点**：新增 `editor.command/v1`（接入 `command-palette` 与快捷键）、`editor.diagnostics/v1`（问题列表与行内诊断标注）与 `editor.action/v1`（返回结构化 `TextEdit[]`，经宿主编辑缓冲区与撤销栈原子提交，始终不暴露裸缓冲区指针）。
- **细粒度能力门控**：在既有 `code.abc` 与权限增权挂起（`Versions.pending` / `approve-update`）机制上扩展 `editor.read`、`editor.edit`、`storage.plugin`（每插件隔离 KV）、`net.http`（允许源白名单）与 `fs.workspace.read`（只读工作区范围）。
- **常驻会话与安全点热更（Auto 差异化核心）**：复用 ACE [resident.rs](../../experimental/ace/crates/av/src/resident.rs) 的 fuel 切片调度与调用边界安全点换代机制，使有状态插件可在不重启宿主或丢失会话状态的前提下完成热更新与开发态重载；同时保持 `CancelFlag` 硬取消、步数/内存配额与跨插件故障隔离。

## 10. AutoUI 零 iframe 原生 UI 贡献与受控 LSP 托管

- **AutoUI 受检 UI 贡献**：插件直接使用 AutoUI 编写 `ui.panel/v1`（挂载至宿主 `dock-layout`）、`ui.status/v1` 与 `ui.settings/v1`（由 `settings` Atom Schema 自动派生表单，复用 `property-inspector` / `form-field`）。桌面端经 AV 投影到 Iced 原生控件，浏览器端经 A2Vue 投影到 Vue/DOM，**无 Webview iframe 割裂、无裸 DOM 越权、自动继承宿主 `themes`**。
- **语言智能双轨（`language.intelligence/v1` + `language.lsp/v1`）**：轻量补全、悬停与格式化可直接用纯 Auto ABC 实现以获秒启与跨端同构；既有重型语言服务器（如 `auto-lsp`、`rust-analyzer`、`pyright`）通过声明式 `language.lsp/v1` 受控 stdio JSON-RPC 桥托管（强制 `process.lsp` 权限、可执行文件白名单/校验和、工作区边界与退出强回收）。

## 11. 跨端 WASM/Worker 同构、TUF-lite 市场与开发者闭环

- **浏览器 ABC 执行器**：基于 [PLAN-1201](../plans/archive/1201-ape-browser-resource-host.md) 实证结果，在 `ace-av-core` 抽离单调时钟依赖以消除 `wasm32-unknown-unknown` 运行期 `Instant::now()` 阻塞，构建 `auto-ape-wasm` 并接入 Web Worker（`Worker.terminate()` 硬超时兜底）与 WebCrypto Ed25519 验签，使同一份 `.apepkg` 在桌面与浏览器同构执行。
- **生产级市场与宿主内管理 UI**：将 PLAN-1200 的单源 HTTP 升级为 HTTPS/TLS、多源优先级与防重放/防降级签名目录（TUF-lite），并在 AutoEdit 内以 AutoUI 提供可发现/安装/更新/回滚/权限审批与资源监控面板。
- **开发者闭环与多宿主 SDK**：提供 `auto ape init`、`auto ape dev`（监听改动增量编译并触发安全点热更）、`auto ape test`（契约/权限负控/预算测试）与 `auto ape publish`，并将宿主契约抽象为通用 SDK 在第三宿主完成独立复用验证。

## 12. 面向轻量 IDE（AutoEdit）与多宿主的演进（Wave VI 底座拼图）

在 Wave I–V 交付的 10 类扩展点与通用宿主 SDK 之上，为支撑 [AutoEdit 轻量工作台扩展蓝图](../../../auto-edit/docs/designs/003-ape-lightweight-ide-extensions.md)（`parsergen` 语言包、双轨 LSP Outline、`auto-lang-dev` 自举开发包、Beyond Compare 级结构化/规则 Diff 插件族）以及 [AutoScape 扩展与 DevTools 设计](../../../auto-scape/docs/design/autoscape/extensions-and-devtools.md)，APE 后续按 4 项跨宿主通用底座能力演进：

1. **主内容区插件页签与 Diff 扩展点**：`ui.editor_tab/v1`（同一插件可创建并管理多个主区原生页签，包设置共享、页签实例状态独立，与 AutoScape 原生工具页签同构复用），叠加面向文本/结构/二进制比对的 `diff.provider/v1` 与 `diff.filter/v1`。
2. **受控任务执行原语（`process.task`）**：将 `language.lsp/v1` 已验证的可执行文件白名单、SHA-256 校验、`Stdio::piped()` 流式输出与强杀回收机制泛化为通用受控任务通道，服务 `auto-man` 构建/测试、`git` CLI 与外部 formatter/linter。
3. **编辑器装饰、折叠与视口增量高亮**：`editor.syntax/v2`（视口切片/增量着色以适配 1GB 大文件模式）、`editor.folding/v1` 与 `editor.decoration/v1`（行内 Blame/Inlay Hints 与 Gutter 标记）。
4. **LSP 深度符号桥接与文档事件钩子**：将 `ManagedLspProcess` 的 `documentSymbol`、`definition`、`references`、`formatting` 接到双轨大纲与跳转导航，并补齐 `on_did_save` / `on_did_change` 激活与增量派发钩子。

## 13. Wave VII：ParserGen 增量 CST、Tier A 轻量符号引擎与三层语言智能架构（APE + AutoEdit + 可选 LSP）

Wave VI 交付了 `editor.syntax/v2`、`editor.folding/v1`、`editor.decoration/v1` 以及外部 LSP 桥接（`9954..=9957`）。但在真实工程体验中，**外部 LSP（如 `rust-analyzer`、`clangd`、`pyright`）为了维护全工程类型图与跨模块求解，常驻内存可达数百 MB～数 GB 且易打满 CPU**，直接违背轻量原生编辑器（如 AutoEdit）“毫秒级启动、低内存、大文件流畅”的核心目标。

同时，`auto-parser` 已完成 `APG1`/`APG2` 无损增量 CST、四类声明式查询（`HLQ1` / `FLD1` / `OUT1` / `INJ1`）与 Tier A 浅层骨架复用能力（`99.90%` 单元复用）。因此自 r4 起，APE 语言智能体系正式确立为 **“ParserGen `.apg` + 进程内 Tier A 为默认主轨，外部 LSP 降为显式按需重轨”** 的三层架构（对应 `auto-parser` Phase 9，详设见 [07-ape-editor-cst-and-lightweight-language-intelligence.md](../../../auto-parser/docs/design/07-ape-editor-cst-and-lightweight-language-intelligence.md)）：

| 层级 | 扩展点 / 载体 | 进程与内存模型 | 覆盖能力与退化策略 |
|---|---|---|---|
| **Tier 0 · 增量 CST 基座**（默认开启） | 新增 **`editor.parser/v1`**（`parser_manifest.json` 绑定 `grammar.apg` `APG1`/`APG2`、SHA-256 + BLAKE3；零宿主权限） | 进程内纯 Rust `ace-syntax-runtime::ParserSession`；零外部进程、零 C ABI、按字节表按需加载 | 视口增量高亮、混合语言注入（`INJ1`）、真语法折叠（`FLD1`）、CST 嵌套层级大纲（`OUT1`）与 `ERROR`/`MISSING` 实时语法错误标红；旧版静态 JSON（`syntax_v2.json`/`folding.json`/`outline.json`）保留为向后兼容回退。 |
| **Tier 1 · Tier A 轻量符号与导航**（默认主轨） | 声明式 `symbols.at`（`SYM1` 扩展段）+ 进程内有界 `WorkspaceSymbolIndex` | 进程内惰性增量抽取顶层/类/函数/结构体/导入声明与 `referenced_names`，**不做冷函数体投影与全工程类型求解**，目标 MB 级内存 | 直接复用 AutoEdit 既有 `code_editor_ape_lsp_symbols`（新增 `source: "tier_a" \| "apg_cst"`）与 `code_editor_ape_lsp_navigate`（`definition`/`references`）、工作区符号跳转及轻量签名 Hover。 |
| **Tier 2 · 外部重型 LSP**（显式按需启用） | 既有 `language.lsp/v1`（`process.lsp` 白名单） | 外部受控子进程（用户显式开启时才拉起） | 仅服务深度静态类型检查、宏展开/trait 求解、跨 crate 精确引用与外部 `formatting`；未开启、冷启中、崩溃或撤权时自动无感退回 Tier 0 / Tier 1。 |

### 执行顺序与边界铁律

1. **先底座、再语言包（VII-A → VII-B → VII-C）**：
   - **Wave VII-A**：在 `auto-ape` 与 `auto-ui-runtime` 打通 `editor.parser/v1` 声明与每缓冲区增量 `ParserSession` 生命周期（热更新、撤权回收、大文件阈值与 `ERROR`/`MISSING` 诊断）；
   - **Wave VII-B**：在 Layer A 泛化纯 CST 声明骨架抽取（**严禁把 `ace-core` HIR 依赖带入 `auto-parser-core` 或 `auto-ui-runtime`**），落地进程内 `WorkspaceSymbolIndex` 并接入 AutoEdit 符号/跳转/保存钩子主轨；
   - **Wave VII-C**：基于 `grammar-schema/2` 补齐主流语言生产级 `.apepkg` 矩阵（**P0**：Python 3、C99/C11、Shell/Bash；**P1**：JS/TS、Lua、Go、Rust 轻量符号版），完成实窗内存/延迟对拍门禁。
2. **明确非目标**：Tier 1 轻量索引刻意不复刻 C++ 模板实例化或 Rust 宏展开后的精确类型推导，该类重型语义能力继续交由显式开启的 Tier 2 LSP 处理。
