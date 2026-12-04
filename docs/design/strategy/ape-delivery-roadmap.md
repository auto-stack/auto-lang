# Auto Plugin Engine（APE）交付路线

2026-12-03 · r3。架构与职责见 [Design 70](../70-auto-plugin-engine.md)。本页维护阶段顺序、进入条件及立项状态。[PLAN-1183](../../plans/archive/1183-ape-autoedit-syntax.md) 与 Wave I 五份计划（PLAN-1197 ～ PLAN-1201）均已通过验收并合入归档；Wave II ～ Wave V（PLAN-1207 ～ PLAN-1214）对应对标 VS Code / Chrome / Zed 的完整 Auto 原生插件生态路线。

## 首期：在一个真实扩展点完成闭环

| 阶段 | 状态 | 交付与退出条件 |
|---|---|---|
| A · AutoEdit 本地语言包 | 已交付 | 在 Windows 原生编辑窗口按需装入 TOML 资源包。覆盖并发首载、热更新、坏更新保旧、成功更新后主动回滚、卸载与旧代回收。重启读回选中版本，编辑和撤销保持可用。 |
| B · 同一扩展点的代码载荷 | 已交付（A 验收后执行） | 同一 Auto 实现分别以仅源码包和仅 ABC 包提供 `editor.syntax/v1`。在真实文档上核对 UTF-8 区间和类别；ABC 在没有源码和编译缓存时运行。验证拒绝、取消和预算，保留首载与重复命中的测量基线。 |

## 首期之后：已立项草案

| 方向与计划 | 开工依赖 | 首批交付证据 |
|---|---|---|
| 多语言与 Tree-sitter 迁移 [PLAN-1197](../../plans/archive/1197-ape-desktop-language-packs.md) | **已交付**（2026-12-03）。`auto-lang` `8293e0734a`、`auto-ui` `869f038c`、`auto-edit` `418b8a4`。 | JSON（540 B，ABI 14，编译 415 µs）与 Python（2329 B，ABI 15，编译 17930 µs）查询包，复用宿主内置 parser，真窗对拍、按需加载、离线回退与卸载回收全部通过；`供⑭` 仍按产品排程门控。 |
| 第二个扩展点与第二宿主 [PLAN-1198](../../plans/archive/1198-ape-extension-point-and-second-host.md) | **已交付**（2026-12-03）。`auto-lang` `f3b35d4e2a`、`auto-ui` `ad03f558`、`auto-down` `680255b`、`auto-edit` `4bf4c98`。 | `editor.outline/v1`（AutoEdit 实窗显示+跳转+编辑同步）与第二宿主 `autodown`（`jade-garden-back` `/api/ape/{status,outline}`），双宿主独立目录/授权/更新/撤销/重启及 `editor.syntax/v1` 兼容回归全部通过。 |
| 第三方代码与发布者信任 [PLAN-1199](../../plans/archive/1199-ape-publisher-trust-and-abc-isolation.md) | **已交付**（2026-12-03）。`auto-lang` `7d4912725a`、`auto-ui` `cea2f727`、`auto-edit` `025d54a`。 | Ed25519 签名（`ring 0.17.14`）与 `ape.sig/v1` 绑定、权限增权挂起/`approve-update`、撤销拒回滚、watcher `CancelFlag` 中止与 `Arc<ActiveProvider>` 释放；实窗与隔离探针全过，明确拒绝第三方 `source` 与原生 DLL。 |
| 远程分发与插件目录 [PLAN-1200](../../plans/archive/1200-ape-remote-distribution-and-catalog.md) | **已交付**（2026-12-03）。`auto-lang` `fc9246d91e`、`auto-edit` `8a50610`。 | 单一受信 HTTP 源（`remote-set`/`remote-list`/`remote-install`/`remote-update`）、5s 超时/防重定向/字节上限、SHA-256 + 清单字段 + Ed25519 复核、`<root>/cache/<digest>/` 内容寻址缓存命中、`rollback` 与 6 类故障零推进零残留及断网重启保活/撤销拒绝；`auto-ape` 14/14 + `auto-ui-runtime` ape 5/5 + `ape_remote_catalog.py` 真窗探针 + `cargo t auto-ape ace-ape` 全过。 |
| Web／浏览器宿主 [PLAN-1201](../../plans/archive/1201-ape-browser-resource-host.md) | **已交付**（2026-12-03）。`auto-lang` `9abf80c66b`、`auto-ui` `ac68d114`。 | `editorBridge.ts` + `checked_widget_view.js` + `CodeEditor.vue` 浏览器 `editor.syntax/v1` 资源宿主（同源守卫先于缓存、去重准备、SHA-256、UTF-8→UTF-16/CM6 双坐标映射与代次装饰，Playwright 实测 3.771s 全过）；`source` 与 `abc` 独立探测均具名 `ape.compatibility` 拒绝（0 浏览器编译/调用）并已登记精确 `wasm32` 与编译器前置条件。 |

五份后续计划（PLAN-1197～PLAN-1201）均已按序交付并归档。产品排程继续遵循供⑭，远程原生 parser 与浏览器端 `source`/`abc` 执行能力按各归档计划登记的前置条件另行立项。

## 第二阶段（Wave II ～ Wave V）：对标 VS Code / Chrome / Zed 的 Auto 原生插件生态

优先执行顺序（已确认）：**Wave II 优先（PLAN-1207 → PLAN-1208 → PLAN-1209 → PLAN-1210）**，随后推进 `PLAN-1211` / `PLAN-1212` / `PLAN-1213` → `PLAN-1214`。

| 波次 | 方向与计划 | 状态与前置依赖 | 目标仓 | 首批交付与退出条件 |
|---|---|---|---|---|
| Wave II | 多贡献点包模型与 `.apepkg` [PLAN-1207](../../plans/archive/1207-ape-v2-multi-contribution-and-apepkg.md) | **已交付**（2026-12-03）。`auto-lang` `60dce7bd0d`、`auto-ui` `d4ede226`。 | `auto-lang`, `auto-ui` | `ape.plugin/v2` 多 `contributes`、激活事件、`host_api`、`settings` Atom Schema、包依赖与 `.apepkg` 单文件归档/验签，向下兼容 `v1`。 |
| Wave II | 双向宿主 ABI v2、命令与能力门控 [PLAN-1208](../../plans/archive/1208-ape-host-abi-v2-commands-and-capabilities.md) | **已交付**（2026-12-04）。`auto-lang` `eab26a6ed6`、`auto-ui` `b640ccc2`、`auto-edit` `4072185`。 | `auto-lang`, `auto-ui`, `auto-edit` | `editor.command/v1`、`editor.diagnostics/v1`、`editor.action/v1`（原子 `TextEdit[]`）与细粒度能力门控（`editor.read/edit`、`storage.plugin`、`net.http`、`fs.workspace.read`）。 |
| Wave II | 常驻有状态会话与安全点在线热更 [PLAN-1209](../../plans/archive/1209-ape-resident-sessions-and-safepoint-hotswap.md) | **已交付**（2026-12-04）。`auto-lang` `443efc4b40`、`auto-ui` `491e3855`。 | `auto-lang`, `auto-ui` | 接入 ACE 安全点在线热替换；插件跨调用保活状态、fuel 切片配额、单插件故障隔离与毫秒级零重启热更。 |
| Wave III | AutoUI 零 iframe 原生 UI 贡献 [PLAN-1210](../../plans/archive/1210-ape-autoui-declarative-ui-contributions.md) | **已交付**（2026-12-04）。`auto-lang` `f10ae2fcf8`、`auto-ui` `4ccbb9bf`。 | `auto-lang`, `auto-ui` | `ui.panel/v1`（`dock-layout`）、`ui.status/v1` 与 `ui.settings/v1`（`settings` Schema 自动表单）在 Iced 与 Vue/DOM 双端同构呈现，继承 `themes`。 |
| Wave III | 语言智能与受控 LSP 托管 [PLAN-1211](../../plans/archive/1211-ape-language-intelligence-and-managed-lsp.md) | **已交付**（2026-12-04）。`auto-lang` `2024894466`、`auto-ui` `09449c64`、`auto-edit` `8df37d0`。 | `auto-lang`, `auto-ui`, `auto-edit` | `language.intelligence/v1`（纯 ABC 补全/悬停/格式化）与 `language.lsp/v1`（`process.lsp` 白名单、stdio JSON-RPC 桥与退出回收）。 |
| Wave IV | 浏览器 `abc` WASM/Worker 执行器 [PLAN-1212](../../plans/archive/1212-ape-browser-abc-wasm-worker-runtime.md) | **已交付**（2026-12-04）。`auto-lang` `02916b3eff`、`auto-ui` `b0a4cb12`。 | `auto-lang`, `auto-ui` | `ace-av-core` `wasm32` 时钟抽象、`auto-ape-wasm` + Web Worker 硬超时与 WebCrypto Ed25519，实现同包跨端同构执行。 |
| Wave IV | 生产级多源市场、TUF-lite 与管理 UI [PLAN-1213](../../plans/archive/1213-ape-multi-source-marketplace-and-host-ui.md) | `archived`（已交付 `auto-lang@99e58a6843` / `auto-ui@6540e53c` / `auto-edit@6e5e300`） | `auto-lang`, `auto-ui`, `auto-edit` | HTTPS/多源/防降级签名索引、`.apepkg` 侧载与 AutoEdit 内可视化市场、权限审批弹窗及运行监控面板。 |
| Wave V | 开发者工具链 `auto ape dev` 与第三宿主 SDK [PLAN-1214](../../plans/archive/1214-ape-developer-toolchain-and-third-host-sdk.md) | `archived`（已交付 `auto-lang@3a1502578a` / `auto-man@dc6edc4`） | `auto-lang`, `auto-ui`, `auto-man`, `auto-down` | `auto ape init/dev/test/publish`（文件监听+安全点热重载）、通用宿主 SDK 抽离并在第三宿主验证复用。 |
| Wave V | APE 产品级最后一公里闭环 [PLAN-1227](../../plans/archive/1227-ape-product-last-mile-e2e.md) | `archived`（已交付 `auto-lang@b4bd288e82` / `auto-ui@a898c5285a` / `auto-edit@0b5096bd66` / `auto-man@82f2fd480c`） | `auto-lang`, `auto-ui`, `auto-edit`, `auto-man` | 真实 `ureq/rustls` HTTPS + TUF-lite、Chromium `auto_ape_wasm.wasm` Worker + Ed25519、AutoEdit 真窗 `PLUGINS (APE)` UI 面板与 `auto ape dev --watch` 实时热重载 E2E。 |

AutoEdit 的 RQHost 触发条件与产品包体积目标继续由产品路线管理。远程分发原生 parser 需单独验证原生代码与发布边界。[AutoEdit 供⑭ §9](../../../../auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md)

## 如何推进

首期已交付本地 TOML 资源、Auto 源码和 ABC 三种载荷，统一使用 `editor.syntax/v1`。真实窗口复跑中两个普通 TOML 共一次准备，大文件零载荷读取，卸载后活动资源归零。资源探针的首次打开与两页复用合计 4.831 秒，热更新 0.613 秒，回滚 0.375 秒，卸载 0.154 秒。计时包含测试驱动与等待可观察状态，完整数据见归档计划。后续按上表依赖和计划的开工条件推进，立项状态与交付证据随计划更新。跨 DLL、解释器或 Wasm 的速度、安全性比较需要相同负载、宿主权限与隔离条件的独立证据。
