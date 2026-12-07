# ace-migration: m2-man-gen — AutoMan 配置/任务模板与生成器迁移（PLAN-982）

> Status: **M2-B 全案交付并验证**（PLAN-982，2026-12-02 终审收口）：
> 配置引擎（B-CONFIG）、A 门面（B-PROOF）、执行命令族（B-EXEC）、模板与事务回滚（B-TEMPLATE）、
> Rust 多模块与桌面 Iced A2R CLI（B-RUST / `V-UI-CLI-ICED`）、C 与 CMake/Ninja 导出（B-C / B-EXPORT）、
> Web/Vue CLI 与生产 TS/JS 消费闭包（B-WEBTARGET / `V-UI-CLI-WEB`）、逆向与源到源（B-REVERSE）、
> 候选 ACE SDK 安装/重定位/回退与 watch 快路径（B-DEVSDK）均已交付并验证；
> 产品侧 PY 目标依 r7 范围裁定为 N/A（语言侧 `p982_python_driver` 已交）；
> 移动端 A2Ark/A2Jet 与 C 导出 IAR/GHS 依 2026-11-19 用户裁定分别后置/延期；
> 默认发行切换与旧链退役归 PLAN-986 / PLAN-987。
> 来源：[PLAN-982](../../plans/archive/982-ace-m2-man-gen.md)（r11 终审与收口记录）；
> 配置文档求值独立规范见 [config-document-evaluation.md](config-document-evaluation.md)。
> 本文件只写**已验现值行为与具名边界**；未列入的能力不视为已支持。

## 1. 配置求值（982/CONFIG）

详细合同见 [config-document-evaluation.md](config-document-evaluation.md)。产品侧选择与观测在
`auto_man_runtime::config_engine`：

| 面 | 现值行为 | 来源 |
|---|---|---|
| 显式覆盖 | `set_choice_for_test` → `AUTO_CONFIG_ENGINE=av\|ace` / `legacy\|vm` | `auto-man-runtime/src/config_engine.rs` |
| 默认 | 桥已装 ⇒ **ACE**（`AceAv`）；无桥构建 ⇒ legacy 并打印一次性可观测提示 | 同上 |
| 失败纪律 | 显式 ACE 失败绝不回退 legacy；坏 `pac.at` 诊断直透 CLI，不吞错冒充 `unsupported-command` | `config_engine.rs`, `auto/src/main.rs` |
| 观测 | `observation()` 真实统计 `ace_dispatches`/`legacy_dispatches`；候选回执写 `config.engine`/`config.legacy_dispatch` | `config_engine.rs`, `ace_candidate.rs` |

## 2. 执行命令族与 AV 服务（982/EXEC）

- **默认脚本入口（Windows，round 199 切换）**：`auto <file.at> [args...]` 在 Windows 候选构建下默认走 sys/Aggregates 车道（同时支持 `fn main(input str)` 管道 stdin UTF-8 文本与 `process.args()` 窄能力 `platform.process.argv`，保留 spawn 拒绝）；`AUTO_ACE_CANDIDATE=0` 为显式回退钮。
- **工具命令**：`auto test`（含 `--filter` 执行前筛选与零匹配退出 0）、`auto debug`（非交互入口断点与具名失败码）、`auto req` / `auto serve`（跨进程持久变量 daemon + 限额旗标 1:1）。交互式 GDB/agent 与 `test:ui` 保持具名拒绝。
- **AV HTTP 服务（`auto service --server av`，983 前置）**：Rust HTTP + ACE AV 执行 handler，支持 `AUTO_AV_ENTRY`/`AUTO_AV_ROUTES=derive`/`AUTO_AV_TEXT=1`（`ac.runtime.text.v1` 借用 `str` 入口）、`AUTO_AV_WALL_MS` 及 413/431/414/503/404/405/504 状态映射；`AvServiceEngine`（`!Send`）在专用 owner 线程构造并驻留，结束输出 `✓ AV service receipt: served=… av_dispatches=… legacy_dispatches=0 same_sdk=true`。
- **余留具名**：`03_image_scraper.at` 整支迁移（全 sys 装配前裁剪先行）、`read_line()` 阻塞交互单列、`serve` T-08 store 核定非必需。

## 3. 模板与事务物化（982/TEMPLATE）

- `AUTO_ACE_TEMPLATE` 开关与五族模板 ACE 求值、族键派生、用户模板目录、事务写盘 `materialize_transactional`（`copy`/`copy_user` 共用）。
- 取消与回滚：`AUTO_ACE_TEMPLATE_CANCEL_AFTER_MS`（`0`＝确定性立即取消，每次物化前清旗不跨 run 残留）＋中断回滚（新建文件删除、既有文件截断前字节快照还原、新建空目录逆序清理），失败具名 `ace.template/write` / `ace.template/cancelled`。
- **存量具名**：`clib` 模板默认不插值节点位（设 `AUTO_ACE_TEMPLATE_NODE_INTERP=1` 可插值并可读回）；`clib` materializes 腿的 P583 存量红移交 P583 线。
- **独立 `auto-gen` 仓复活与迁移（PLAN-1240，关闭 `UK-10`，2026-12-05）**：`auto-lang-ace-host::template`（`eval_template`）提供公开零 legacy 回退的 ACE AV 模板求值桥（支持自定义 `note` 字符、强类型记录架构统一与列表/条件控制流）；独立仓 `D:/autostack/auto-gen`（`crates/auto-gen`、`crates/autodbc`、`crates/autodcm`）已彻底移除旧 `auto-lang` 与失效 `gpui`/`auto-ui` 依赖并全量纳入 workspace，迁移至 `auto_lang_ace_host::template` 与 `clap` CLI，任意模板/绑定失败均逐字节保留既有输出文件。

## 4. Rust 多模块与桌面 Iced A2R CLI（982/RUST · `V-UI-CLI-ICED`）

- **非 UI 多模块 A2R（round 200 → PLAN-1188 P1+P2 阶段增量）**：
  - `auto rust <entry.at>`（`cmd_trans.rs` → `rust_engine::discover_project_modules`）与 `pac.at` 构建入口（`target.rs` → `rust_engine::collect_target_modules`）在 `AUTO_ACE_RUST=ace` 下按受控工程根递归发现层级 `.at` 模块（`<dir>/<file>.at` → `<dir>.<file>`、`<dir>/mod.at` → `<dir>`；跳过 `.git`/`.am`/`rust`/`target`/`gen`/`node_modules`/隐藏目录与根 `pac.at`），同物理文件幂等去重；`<dir>.at` 与 `<dir>/mod.at` 冲突拒 `ace.rust/module-conflict`，符号链接/联接点拒 `ace.rust/symlink-rejected`，越出工程根拒 `ace.rust/path-escape`，非法段拒 `ace.rust/module-identity`。单文件 `auto rust <file.at>` 保持原打印面。
  - 包级 A2R 驱动（`auto-lang-ace-host::rust_transpile::transpile_package_rust`）按规范排序模块 ID 并拒重名，走普通语言包车道（`compile_package_product_auto_prepared` + `ModuleGlobalsPlan` + `SemanticView` + `lower_language_program` + `assemble_language_file_set`），覆盖嵌套模块、空/纯重导出 `mod.at`、反引号 FStr、`pub enum` 多载荷、`mut fn`、`str`/`?T`/`List<T>` 与 `List.join`，重定位与模块输入序无关；scheduler 面保持具名拒绝。
  - 发布层通过 `write_project_files_atomic` 先落同级临时目录再原子切换并保留备份回滚，任意发现/编译/写盘失败均逐字节保留前一版 `rust/src` 并可由修复后的同命令恢复（V-06）；`target.rs` 与 `cmd_trans.rs` 均先记 `note_ace_a2r_dispatch()` 再落盘 proof（`engine=a2r`, `a2r_dispatches>=1`, `legacy_dispatches=0`）。
  - **包级 A2R 按需标准库装配（PLAN-1194 `1194/ASSEMBLY`，2026-12-03）**：`transpile_package_rust` 走 `PackageAssemblyContext::local_av()` + `assemble_auto_package_stdlib_inputs`，在 `Faces::Auto` 下按真实导入按需装配纯算法（`stdlib/ace/asm/*`）、数据（`std.json`/`std.csv`）与系统库（`std.file`/`std.fs`/`std.path`/`std.env`/`std.process`/`std.time`/`std.digest`/`std.bytes`）；`stdlib_http_files()`（`std.httpclient`）严格仅在导入 HTTP 模块时装配，非 HTTP 工程零 `a2x_net_` 注入；`a2x-rust/src/coll.rs` 在 `view.has_platform_ops()` 时附加 `platform_rt_source()`；`auto-man` `cargo.rs` 将 `a2x_runtime` 与 `generated` 列入内置模块豁免 external Cargo.toml 扫描。
  - **PLAN-1188 终验实证与交接合同（`IF-ACE-A2R-NESTED-PROJECT/1`，2026-12-04）**：
    - 10 模块嵌套参考工程经公开 CLI 发现、重定位一致、干净目录 `rustc` 冷构建与运行及 V-06 失败恢复已通（`plan1188_nested_project_cli` 1/1）；
    - **T-07（`auto-code-rs/auto`，17 模块，`CLOSURE_SHA256=40ca0a346a1016dc`）**：公开入口 `auto rust main.at` 一次完成（`11.03s`，`engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`，`rust/src SHA256=47fb9be87658a53f`），独立 `rustc --edition 2021` 冷构建 PASS（`7.64s`，`2,514,944` B），S1–S6 全行为验证与 V-06 失败保旧/恢复 PASS；Rust 参考 `ac-api/tools/runtime/cli` 155/155 PASS；
    - **T-06（`auto-coder/coder`，38 模块 + `pac.at`，`CLOSURE_SHA256=96162e067b2b942f`）**：双入口 `auto rust main.at`（`15.89s`，`rust/src SHA256=4d4b8c90ca8b102e`）与 `auto build`（`40.71s`）均一次完成（`engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`），独立 `rustc --edition 2021`（零额外 `-l`）冷构建 PASS（`48.96s`，`3,587,584` B），S1 CLI `--cli --prompt`（mock Anthropic SSE）、S2 Server `--serve`（`OPTIONS=204`, `GET /api/project/status=200`, `POST/GET /api/forge/sessions=200`）与 S3 V-06 双入口保旧/恢复 PASS；
    - 两原工程完整产品业务合同验收继续交 [PLAN-984](../../plans/archive/984-ace-m2-os-apps.md)（`B-CODER` / `B-CODERS`）。
- **桌面 Iced A2R CLI（与 PLAN-1074 联验）**：
  - `auto gen [--dir <d>] --render iced`（或 `pac.at` 声明 `render: "iced"`）经 `auto-ui-tool --features ace-vue`（`iced_a2r.rs` → `ace_a2r_guest::emit_module_source`）生成 `gen/front/iced/<stem>.a2rmod.rs` + `<stem>.a2rgen.json`（`schema: "a2r.gen/1"`, `engine: "a2r"`, `legacy_dispatches: 0`），不调用 `rustc`；编译前完成错误检查，坏源保旧。
  - `auto build --render iced` 经 `ace_a2r_guest::build_module_atomic` 在同级 staging 目录调用真实 `rustc --edition 2021 --crate-type cdylib` 编译并生成 `a2r.mod/1` 收据（绑定 `source_sha256` 与 `module.sha256`），促进阶段带旧产物快照回滚，失败逐字节保旧。
  - `auto run --render iced` 校验既有 `app.a2rmod.{dll,json}` 的源哈希与模块哈希，匹配即直接复用（零重复 `rustc`），以 `AUTO_UI_ENGINE=a2r` + `AUTO_UI_A2RMOD_DIR` 启动真实 `NodeDesktopBridge` + Iced 窗口宿主，无 `ace-vue` 特性时具名拒绝 `ace.iced-lane-unavailable`（零旧 `RustGenerator` / 旧 VM 回退）。
  - **已验真实工程**：原样 `002-counter`（含点击 `0→1→2→0` + `Solarized` + `ToggleMode` + `close/late/reopen` 两代生命周期）、`001-helloworld`、`005-login`、`010-contact-form` 全过 `gen`/`build`/`run` 真窗（`engine="a2r"`, `errors=[]`, 退出 0），以及坏源保旧恢复与缺工具具名拒绝（`plan982_iced_ui_cli` 4/4）。
  - **具名边界**：单入口 `iced_a2r` 暂不承接带兄弟 `.at` 单元的多单元工程（前置具名拒绝 `ace.iced/multi-unit-unsupported`）；`AUTO_UI_SCRIPT`/`AUTO_UI_EVIDENCE_PATH`/`AUTO_UI_INSTANCES` 为桌面窗口自动化验证测试钩子（登记为 `D-982-01`）。

## 5. C 转译与 CMake / Ninja 导出（982/C · 982/EXPORT）

- 新版 A2C 驱动含 `std.math.square` 标准库与跨模块工程（`CTrans=0` / `legacy_dispatches=0`）；本机 MSVC x64 DevShell（Release）实测 `value:25`。
- **CMake 导出**：生成 `CMakeLists.txt` 及源/头闭包，仓外空构建根经 `cmake -G Ninja` 配置、构建、链接并运行。
- **AutoMan 自有 Ninja**：修复 `build_location "."` 根布局 `src_prefix`，生成 `build.ninja` 并由 `auto build` 直接调 `ninja` 编译链接运行（`plan982_export_a2c_cli` 2/2）。
- **延期范围**：IAR/GHS 按 2026-11-19 用户裁定延期；历史适配与夹具保留。

## 6. Web / Vue CLI 与生产 TS/JS 消费（982/WEBTARGET · `V-UI-CLI-WEB`）

- 候选态下 `auto gen` / `auto build` / `auto run` 对显式 `--render vue` 或 `pac.at` 声明 `render: "vue"` 的工程自动透传 `AUTO_UI_ACE_VUE=1`（同时清理 `AUTO_UI_ENGINE`，并在 `--ai`/`--format json` 下静默人类横幅），调用 `auto-ui-tool --features ace-vue` 走 PLAN-1072 交付的 ACE Vue lane（无特性时具名拒 `ace.vue-lane-unavailable`）。
- **已验真实工程**：原样 `002-counter`、`005-login`、`010-contact-form`（含 `packages/themes` 拓扑）全过 `auto gen` → 干净目录 `auto build`（真实 `pnpm install` + `vue-tsc && vite build` 产出 `dist/index.html` + `dist/assets/*.js`，`App.vue` 含 `./a2x_rt.mjs`）→ 真实 Vite dev server `auto run` + Playwright 浏览器状态/事件/`v-for`/零 page error 验收 + stdin `q\n` 优雅关停与端口回收（`plan982_u0_vue_run_cli` 3/3、`plan982_vue_ui_cli` 3/3）；严格模式 `auto build --gen-only` 覆盖语法错与 ACE `source.undefined` 语义错诊断并逐字节保旧恢复。
- **脚本目标**：A2JS/TS 驱动、强类型确定性与真 Pac/Target 工程构建（`plan982_ace_ts_*`）已交。
- **具名边界（跨引用 `D-1072-02`）**：Vue lane 仍以旧 `VueGenerator`/`TypeScriptTrans` 为底稿拼接受检 handler，`pages/`/`widgets/`/`stores/` 与 `computed`/`watch`/`setup` 下沉及默认开启切换沿 `D-1072-02` 追踪；独立全语言 A2TS 不自动附加。

## 7. Python（982/PY）与逆向/源到源（982/REVERSE）

- **PY**：语言侧 A2Py 驱动 `p982_python_driver` 已交并真跑 Python；产品侧无 py 目标（`Target.lang` 仅 rust/ts），按 r7 范围裁定产品面 N/A，不另开独立全语言 a2py 产品义务。
- **REVERSE**：`r2a`（Rust→Auto 真跑）与 `s2s`（Auto→Auto 保语义）及 `trans --target auto --map`（消费 PLAN-977 的 `lower_source_for_ace` 规范方言 + 行级 map sidecar JSON，坏源诊断映回原源行，规范产物在默认 sys 车道可执行）已交（`plan982_ace_reverse`、`plan982_ace_s2s`、`plan982_ace_s2s_map_cli`）。历史方言产物（无注解 `fn main()`）在 sys 车道维持具名拒；py 改写产物的运行面归 py 运行时。

## 8. 候选 ACE SDK、Watch 快路径与双端对账（982/DEVSDK）

- **候选 SDK 实装与事务回退（`scripts/man-install.py --profile ace-candidate`）**：
  - 保留 `core`/`full` 默认发行形态不变（不提前正式发布）；新增 `ace-candidate` 档打包 `auto.exe`（校验 `ace-candidate` 标记）+ `auto-ui-tool.exe`（校验 `ace-vue` 标记）+ 五仓源闭包 + `sdk/experimental/ace/` + 已核验 `sdk/packages/themes/` + `install-manifest.json`（含 `ace_candidate` 双二进制 SHA-256 身份块）。
  - 共用 `install_payload()` 事务引擎：staging 校验、旧安装备份、`os.replace` 原子换装、`prepare`/`verify`/`swap`/post-swap 失败回退保旧并保用户数据、未管理/篡改根目录前置拒绝（`test_install_transaction.py` 10/10、`test-man-install-compat.py` 全通）。
- **Watch 快路径（`cmd_watch.rs` + `plan982_ace_watch_fastpath` 4/4）**：
  - 源码护栏钉死 `cmd_watch.rs` 零 `Command::new`/`process::Command`。
  - 候选态前端 `.at` 编辑经持久 `ToolUiOps` → `auto-ui-tool` 走 ACE Vue lane 重生 `gen/front/vue/src/App.vue`（含 `./a2x_rt.mjs`），后端 `.at` 编辑走 ACE A2R `rust_engine::render_files`（零 legacy `trans_rust`）。
  - 实测 Win32 进程树轮询证明：编辑 Auto 源期间 **`cargo`/`rustc` 派生数 = 0**；编辑 Rust 源经真实 `auto run --render rust` 与编辑 Iced 源经 `auto build --render iced` 均正确触发真实重建并产出新二进制/模块哈希。
- **重定位、防旧二进制误发现与双端同版 SDK 对账**：
  - 将实装候选 SDK 搬迁到新路径并复验清单；剥离 `AUTO_UI_TOOL_BIN`/`AUTO_UI_ROOT`/`CARGO_MANIFEST_DIR` 并在 `PATH` 前置伪造旧 `auto-ui-tool.exe`；同一套搬迁后的 `auto.exe` 仅发现邻接 `auto-ui-tool.exe`，先后跑通 `same_sdk=true`（`config.engine="av"`, `legacy_dispatch=0`）、Iced CLI（002 真窗）与 Web CLI（002 生产构建 + 真浏览器），跑后清单复验零篡改。
- **终验交接**：正式默认安装切换、升级渠道与旧链退役归 PLAN-986 / PLAN-987。

## 9. 永久验证入口汇总

- **语言侧（`auto-lang`）**：`plan982_config_document`、`plan982_config_document_e2e`、`p982_config_engine`、`p982_vcfg_cases`、`p982_pac_corpus_probe`、`p982_rust_driver`、`p982_rust_package_multifile`、`p1188_nested_project_a2r`（日常 3 例 + 显式 `#[ignore]` `rustc` 冷构建 2 例）、`p1188_coder_frontdoor_gaps`（日常 14 例 + 显式 `#[ignore]` `rustc` 2 例）、`p1188_coders_frontdoor_gaps`（日常 11 例 + 显式 `#[ignore]` `rustc` 1 例）、`p1194_package_stdlib_a2r`（9/9）、`p982_python_driver`、`p982_test_filter`。
- **工具侧（`auto-ui`）**：`ace_node_desktop_a2r`（5/5）、`plan1072_vue_web`、`plan1072_vue_error_recovery`。
- **产品 CLI 与安装侧（`auto-man`）**：`cargo tc`（262/4）、`auto-man-runtime::rust_engine::tests::p1188_*`（5/5）、`plan982_iced_ui_cli`（4/4）、`plan982_vue_ui_cli`（3/3）、`plan982_u0_vue_run_cli`（3/3）、`plan982_ace_watch_fastpath`（4/4）、`plan982_ace_candidate_config`（5/5）、`plan982_ace_config_b`（2/2）、`plan982_default_switch_cli`（3/3）、`plan982_ace_exec_b`（3/3）、`plan982_ace_template_tx`（3/3）、`plan982_ace_s2s_map_cli`（3/3）、`plan982_export_a2c_cli`（2/2）、`plan982_rust_multifile_cli`（3/3）、`plan1188_nested_project_cli`（1/1）、`plan1194_stdlib_data_cli`（5/5）、`python scripts/test_install_transaction.py`（10/10）、`python scripts/test-man-install-compat.py`。

## 10. Windows 默认切换与旧引擎开关退役（PLAN-1274 `SD-CLI`）

- **脚本默认与旧开关退役（`auto-man` `659ac25`）**：Windows `auto <file.at>` 默认走 ACE AV sys 车道；显式 `AUTO_ACE_CANDIDATE=0|false|no|legacy|vm` 在读项目/执行前具名拒绝 `ace.engine/legacy-retired`，未知非空取值具名拒绝 `ace.engine/unknown-engine`（无写入、零回退）。`ui_lane` 桌面动态 UI 分支交 [PLAN-1275](../plans/1275-windows-ace-ui-vue-retirement.md)。
- **配置引擎退役（`config_engine::validated_choice`）**：默认始终选 `AceAv`（无桥时具名拒绝 `executor-unregistered`）；显式 `AUTO_CONFIG_ENGINE=legacy|vm` 具名拒绝 `ace.config/legacy-retired`，未知取值具名拒绝 `ace.config/unknown-engine`。
- **Rust 转译与 Watch 默认（`rust_engine::validate_choice`、`cmd_trans.rs`、`cmd_watch.rs`、`target.rs`）**：`auto rust`、`auto trans --target rust`、`pac.at` Rust 目标与 `auto watch` 均默认走 ACE A2R；显式 `AUTO_ACE_RUST` / `AUTO_RUST_ENGINE` 的 `legacy|0|false|vm` 具名拒绝 `ace.rust/legacy-retired`，未知取值具名拒绝 `ace.rust/unknown-engine`，缺渲染器具名拒绝 `ace.rust/renderer-unregistered`。
- **`man-install.py` `ace-candidate` 打包**：补齐非 `experimental/ace/` 实验依赖包（如 `experimental/ase-m0`）复制，满足 `auto-ui-runtime` 在离线 `cargo generate-lockfile` 中的路径闭包。
