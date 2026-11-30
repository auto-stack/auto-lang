---
plan_id: PLAN-1073
status: archived
feature_name: AutoUI Tauri 工程接管
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-30
plan_revision: 1
current_step: 3
total_steps: 5
depends_on: [PLAN-980, PLAN-978, PLAN-1072]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md#10.1, docs/specs/ace-migration/m2-autoui.md#10.2]
new_spec_components: [docs/specs/ace-migration/m2-autoui.md#tauri-工程接管plan-10732026-11-30]
touched_goals: [GOAL-002]
---

# [PLAN-1073] AutoUI Tauri 工程接管

## 0. 变更摘要

2026-11-19，用户批准按交付拆分 980/981。本计划接手原义务及可复用输入，按交付来源身份匹配后计验收。

## 1. 目标

真实 Tauri 工程的 ACE 前端与 Rust 后端生成、构建、启动、权限、失败和恢复收据。

## 2. 架构方案

auto-ui tools 主责，按实际桥接需求消费语言与 AutoMan 接口。复用 ACE 受检前门、共享 Schema、现有宿主和生成入口。

## 3. 技术栈

沿原合同冻结 Windows 工具链、SDK、资源路径及产物身份。真实窗口、GPU、浏览器、外仓或离线消费按实际用例运行。

## 4. 需求分析与背景调查

取材 [AutoLang 全局总览](../specs/overview.md) 的 UI/Web 生态，以及 [980 原合同](980-ace-m2-autoui.md#0-变更摘要)。原技术合同、输入、测试分母和负控按归属表接收。

## 5. 详细设计

AutoMan v0.6 的通用 UI CLI 验收聚焦 Vue Web 与 A2R/Iced。本计划沿 Tauri 自有实际工程入口验收，按实际使用的已有接口接 AutoMan；Tauri 真实产品收据单独交 985。

**前置**。消费 1072 的 Vue 生成接口、978 构建入口及真实后端使用的 Rust 接口。若该工程确实消耗 1074 的新增接口，记录具体接口及交付版本，独立的 Tauri 面可先施工。

**接手范围**。接 980 B-TAURI 与完整生产 TS/JS 的 Tauri 子面，保持前后端 invoke/事件/资源和权限，原生 Rust 后端生成闭包随原工程实际验证。

每组开工确认精确输入源、对应原用例、接口 owner 及身份。共享语义和 ABI 由原 owner 串行写入，变化时重验实际受影响格。已有阶段收据保留其验收边界。

### 规范增量

- **规范目标**：`docs/specs/ace-migration/m2-autoui.md`（worktree 已备，commit `4fd114beb`）
  - 改 §10.1 TAURI 行与 §10.2 网格 TAURI 行：`待 WEB` → `✅ 落主（PLAN-1073）`，列出窗口档与 prep 入口。
  - 新增 `## Tauri 工程接管（PLAN-1073，2026-11-30）`：入口序列；后端 crate 布局与写事务（`gen/back/rust.pending` 换入、`tauri.backend.*` 具名零写入拒绝、确定性收据）；适配层桥接表；IPC 契约的 Tauri 2 运行时事实（camelCase 键、Channel 流、`__CHANNEL__:<id>` 线格式、前缀可选、类型单源）；壳接线（path 依赖、`use <backend>::api;`、`build.rs` AppManifest、capability 授权标识 `_`→`-`）；验证入口；边界。
- **债务账本目标**：`docs/plans/KNOWN-DEBT-AND-RISKS.md`（同 commit）：D-1073-01（lane 不派生调后端的 handler）、D-1073-02（983 ACE A2R 腿未接 Tauri 面）、D-1073-03（auto-ui 默认 feature 构建红，基线既有）、D-1073-04（a2r 两处缺口由后处理兜底）、D-1073-05（`tauri dev` 开发服务器支路与 `commands.rs` 未使用 `Manager` 警告）。

**授权（2026-11-30 `/goal 完成计划1073`）**：全链一次授权——work（含建 worktree）→ review → 合同内有界修复 → merge（规范沉淀、归档、worktree 清理、落地核查）。不改目标/验收/阈值/仓与动作范围；merge 须有绑定当前 `plan_revision` 与已复审提交的 final `pass`。

**实施仓（T-01 路径校正）**：计划 §8 点名的 `auto-ui/crates/auto-ui-tools/src/tauri.rs`、`tauri_backend.rs` 位于独立仓 **`D:/autostack/auto-ui`**（auto-lang 主检出无该路径；`git ls-files | grep auto-ui-tools` 仅命中 `docs/specs/auto-ui-tools/*.md`）。沿 1072 先例以双仓组 `D:/autostack/.wt/lang-1073/{auto-lang,auto-ui}`（+ auto-down detached 兄弟）实施，计划簿记留 auto-lang 主检出。

## 6. 测试设计

沿原 V-B-TAURI、V-TS-CONSUMER-UI 的 Tauri 格，跑真实产物生成、编译、窗口启动、invoke/事件、拒权、坏源/坏工程、关闭重开与旧 emitter 零回退。

沿原入口记录源码/目标/SDK、命令、子终态、独立 oracle、资源、条件排除与恢复。材料归本计划的统一目录。

## 7. 验收标准

| ID | 标准 |
|---|---|
| AC-01 | §5 对应原分母齐，输入、原独立预期、负控及实际依赖可追溯。 |
| AC-02 | §6 真产品入口及全部适用原检查通过，故障、恢复、资源和来源身份对证。 |
| AC-03 | 同树冻结独立复审，正式交付 source/SDK/ABI 与验收证据，消费者可按约定接口接收。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结工程**。从原 980 Tauri 工程、`auto-ui/crates/auto-ui-tools/src/tauri.rs` 和 `tauri_backend.rs` 核对调用路径与工具链。

- [x] **T-02｜work｜完成生成与桥接**。接 Vue 生成接口和真实 Rust 后端，复用已有权限、诊断和工程生成事务。

- [x] **T-03｜work｜实跑产品窗口**。执行原 V-B-TAURI 工程级命令，收集真实 invoke、事件、失败保旧、退出重开和闭包证据。

- [ ] **T-04｜review｜独立复审**。逐项核 AC-01..03、原任务和实际反例，修复发现后复验。

- [ ] **T-05｜merge｜正式交付**。按 owner 合入、沉淀规范，记录可消费版本，按项目规约归档及清理。

## 9. 复审记录

2026-11-19 stage: new，规划与交接基面 78b375bf4，实施与复审待执行。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1073/{auto-lang,auto-ui,auto-down}（lang/ui @ plan-1073-dev，down detached）| commit: lang a47671c7865201a8b2dfa403f3b8338491df7ebb, ui 9546befe605270ada2eb2e0c9f72759b7749dcdf, down 456c86ac886f9781e56f6153ce9aa41cd59e5c8e | next: work`（授权见 §4；`plan-artifacts/plan-1073/` 已建，owner=PLAN-1073，用途=本计划唯一暂存区，在途。主检出预检：auto-lang 仅 `docs/design/**` WIP、auto-ui 仅 `docs/design`+`docs/plans` WIP，均非代码路径；与 1073 改件零重叠，不触。依赖核：980/978/1072 均 archived，985 executing、1074 drafting 属 Tauri 面之外的前置候选，T-01 核实是否实际消耗。）

2026-11-30 stage: work（T-01 冻结工程）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass | worktree: `D:/autostack/.wt/lang-1073/{auto-lang,auto-ui}` @ `plan-1073-dev` + 兄弟 `{auto-down 456c86ac8, auto-web 5d97406, auto-man 30891a5}` detached（只读消费，不改）| task_ids: T-01 | evidence: 静态勘定 + 两个只读探针（原始输出在 `plan-artifacts/plan-1073/`，摘要如下）。

**①调用路径（冻结）**。`generate_ui("tauri")`=`tool_ops.rs:231-245`（`incremental_compile_changed` → `VueProject::from_workspace_with_request` → 缺则 `generate()` → `generate_tauri_backend`，硬错）；`run_ui("tauri")`=`tauri.rs:42-192`（Vue 工程 → `auto_api_gen::api_gen::generate_api(root,"tauri")` → 后端 crate → 依赖安装 → `tauri init --ci --force` → 再生 commands → 注册 → `tauri dev`）。`build_ui` 不服务 tauri（`host.rs:54`，由 `tauri dev` 自带构建）。

**②既有缺陷（基线实测，T-02 修复面）**：
- `tauri_backend.rs:143-201` `extract_types`/`extract_commands` 为**硬编码占位**（`getuser/listusers/…`，与任何 `api.at` 无关，`TODO` 自述）；`:205` 包名写死 `api-example-backend`；占位命令用 `#[command]` 非 `#[tauri::command]`。
- **路径错配**：后端落 `gen/back/rust`（`tool_ops.rs:447` 亦如此声明），`tauri.rs:237-270` 注入的依赖却是 `../../rust`（=`gen/front/rust`）或 `../../../back/rust`，均不可解析——壳工程从未链上后端。
- **类型双源**：`auto-lang-core/src/api/targets/tauri.rs:319-359` 在 `commands.rs` 内联 `pub struct Todo`（`int`→`i32`），同时命令体调外部 `api::{fn}`（a2r 的 `Todo` 为 `i64`、无 serde）——同名异型，即使路径修好也 E0308。
- **参数键**：Rust 命令为裸 `#[tauri::command]`，TS 客户端 `api_gen.rs:199-207` 发原始 snake_case 键；Tauri 2 默认期望 camelCase——多词参数必坏（真窗口实证见④）。
- **流式端点**：Rust 侧 `tauri.rs:122-131` 要求 `on_event: tauri::ipc::Channel`，TS 客户端无 Channel 调用形（`:192/199` 仅 `invoke`）——事件链断。
- `tauri.rs:116-118` 后端生成失败被降级为 `⚠ skipped`（失败不诊断）；权限面 `capabilities/default.json` 仅 `tauri init` 的 `core:default`，与契约无关联。
- 仓内**无任何 Tauri 工程夹具/示例**（两仓 `pac.at` 全为 `render: "vue"`）；既有覆盖仅 `tool_process.rs:1457-1483` 目录算术、`auto-api-gen/src/api_gen.rs:252-345` 三例内联单测（mock IPC）、`targets/tauri.rs:397-489` 单测。

**③消费的已交接口（身份）**：
- **1072 Vue lane**：`vue.rs:8595` `AUTO_UI_ACE_VUE=1` + feature `ace-vue`（缺 feature=`ace.vue-lane-unavailable` 具名拒，`:8775`）；Tauri 两个入口均经 `from_workspace_reads`（`:4189/4406/4744`）与 `incremental_compile_changed`（`:7546/7776/7953`）到达 lane——`app.at` 与 `components/*.at` 走 lane，`pages/widgets/stores/` 及 front 兄弟 `.at` 仍 legacy（1072 §15 边界不变）。
- **978**：交付物为 `ace-m2-build`/`ac-build`（语言仓 experimental）；Tauri 壳经 `tauri dev`→cargo 构建，后端 crate 消费同族生成 cargo 面 `auto_api_gen::rust_workspace::write_shared_cargo_config`（`auto-generation-core/src/rust_workspace.rs:14`）。不直接调用 `ac-build` CLI。
- **真实后端 Rust 接口**：`auto_api_gen::shared_generation`（=`auto-generation-core/src/shared_generation.rs`，公开）：`try_full_parse`、`transpile_back_module_to_rs(_with_proofs)`、`post_process_db_rs`、`post_process_companion_rs`、`promote_api_types_in_companion`、`extract_db_fn_names`。
- **983 ACE A2R 腿**（auto-web 公开 `ace_a2r_lane::{engine_is_ace, emit_api_module}`，`AUTO_WEB_A2R_ENGINE=ace`，子集=int/str/bool 且无 db.at，门外写前具名拒）——Tauri 面是否接入由 T-02 按实测决定。
- **1074**（公共 A2R 工程宿主链，drafting 0/10）：**本计划不消耗其新增接口**；多文件 A2R 后端闭包仍归 1074，Tauri 后端函数体沿上述既有转译道，具名记账不冒 ACE 交付。

**④工具链（真窗口实证，原型 `probe-tauri-check`）**：`tauri-cli 2.13.0`、crate `tauri 2.13.0`/`tauri-build 2.8.0`/`tauri-macros 2.8.0`、`rustc 1.98.0`、WebView2 Runtime `158.0.4370.45`、MSVC 2022、node `v25.2.1`、npm `11.6.0`/pnpm `11.7.0`/bun `1.3.12`；crates 走 aliyun 镜像。冷 `cargo check` ≤~2 分钟，原型 debug 全量 `cargo build` 47s，增量（仅 capability 变更）3.2s；窗口启动→自驱→关窗退出 **~0.5s/轮，两轮一致**。语义：`rename_all="snake_case"`+snake 键 ✅／camel 键 ❌`missing required key user_name`；`AppManifest` 声明后命令**默认拒**，capability 列 `allow-<cmd>` 才放行，未列者 ❌`<cmd> not allowed. Permissions associated with this command: allow-<cmd>`；无 capability=全拒（含 `core:window:allow-close`）；Channel `invoke('tick',{onEvent:ch})` ✅ 3 条；未注册命令 ❌`nope not allowed. Command not found`。Tauri 2.13 `AppManifest::new()` 无参。

**⑤原分母定位**：V-B-TAURI/AC-B-TAURI=980 §6 第 782 行/§7 第 874 行；V-TS-CONSUMER-UI Tauri 格=980 第 823/893 行；B-TAURI-I/V/R=980 第 1040-1044 行；规范 `m2-autoui.md` §10.1 TAURI 行"待 WEB"、§10.2 网格。原始预期（独立 oracle）：窗口内 invoke 返回值=后端函数真实返回；事件=Channel 消息序列；拒权=ACL 拒绝文案；均不经生成器自证。

next: T-02。

2026-11-30 stage: work（T-02 生成与桥接）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass | worktree: `D:/autostack/.wt/lang-1073/{auto-lang,auto-ui}` @ `plan-1073-dev` | task_ids: T-02 | code_commit: auto-lang `6e8c6dd48`（基于 `a47671c78`）, auto-ui `0a03ffb0`（基于 `9546befe`）| evidence: 单测+集成测试实测（命令与计时见下表）。

**实施（修复 §9 T-01 ② 全部既有断点）**。
- *auto-lang（IPC 契约两端）* `auto-api-gen/src/api_gen.rs`、`auto-lang-core/src/api/targets/{tauri,mod}.rs`：①TS 客户端 IPC 参数键改 camelCase（Tauri 2 按 camelCase 解析到 snake_case Rust 参数；TS 形参名不变）；②流式端点客户端改为 `function f(..., onEvent: Channel<T>)`（原仅 `invoke`，Rust 命令却要求 `on_event`）；③流式命令体由同步 `for` 改为 `futures::StreamExt::next().await` 消费（a2r 的 `~Stream` 是 `impl futures::Stream`，原命令体不可编译）；④`to_rust_type` 补 Auto 前缀可选 `?T`（原样透传为 `-> ?Todo`）；⑤`TauriGenerator::generate_with_types(Some(ident))`：契约类型改 `pub use <backend>::types::*` 单源（默认 `generate()` 逐字节不变，`test_plan734_tauri_fixture_matches_generator` 锁仍过）；⑥`tauri_ipc_type`（供后端适配层按同一映射生成）与 `tauri_backend_{package_name,lib_ident}`（后端包名单源）。
- *auto-ui（后端 + 壳 + 流程）* `tauri_backend.rs`（重写）、`tauri.rs`、`tool_ops.rs`：①`plan_tauri_backend` 全内存规划 → `gen/back/rust.pending` 暂存 → 换入；解析/转译/桥接任一失败=`tauri.backend.*` 具名错且**零写入**；②crate=`types.rs`（serde，`int`→`i64` 同 a2r 存储视）+`api.rs`（适配层：IPC 型→实现型，`i32↔i64`/`String→&str`/拥有→借用/列表元素宽度/`Vec`·`Stream` 源）+`api_impl.rs`（api.at 去 `#[api]` 行转译，同形 struct 提升为 `pub use crate::types::X`）+`db.rs`/伴生模块（经 auto-lang 公开 pass）+`generation.json` 收据（fnv1a 输入哈希/命令清单，无时间戳→确定性）；③两条 a2r 既有缺口的机械后处理：被 `for x in &p` 迭代的 `&[T]` 参数改拥有 `Vec<T>`（`&&[T]` 非迭代器 E0277），委托调用处补 `.to_vec()`；④`wire_tauri_shell`：可解析的 path 依赖、`use <ident> as api;`、`build.rs` `AppManifest::new().commands(..)`、capability 向 `main` 窗授予 `core:default` + 恰好契约命令的 `allow-<cmd>`（用户手写 capability 只追加缺失授权）；⑤`generate_ui/run_ui("tauri")`：契约或后端生成失败=硬错（原 `⚠ skipped` 后照常启动）；`generate_ui("tauri")` 补出 IPC 客户端（与 run 路径对齐）。

**边界（不超宣称）**。①后端函数体沿既有 a2r 转译道（auto-lang 公开 `shared_generation`）；多文件 ACE A2R 后端闭包归 PLAN-1074，本计划未消费其接口。②983 的 ACE A2R 腿（`AUTO_WEB_A2R_ENGINE=ace`）**未接入** Tauri 面：其子集门要求"无 db.at 且仅 int/str/bool"，接上只服务无状态纯标量工程，收益不抵面——记候选债务 D-1073-02。③**ACE Vue lane 不派生"handler 内调后端 API"**：`AUTO_UI_ACE_VUE=1` 下 `ace.vue-lane-unsupported`，缺席 `App[.Add/.Load/.Rename/.Sum]`（旧道回退禁用）——1072 遗留（`#6p` 分支内调用形），Tauri 的 V-TS-CONSUMER-UI 格因此只能覆盖 UI 面；UI handler→`@/lib/api` 这一段在文本层验证（见 `p1073_ipc_client_and_commands_match_the_backend_contract`）。④基线红（auto-ui master 默认 feature 构建失败）未动。

**测试（本会话实测，`--features ace-vue`，worktree 冷编后）**：

| 范围 | 结果 | 准备/编译 | 执行 |
|---|---|---|---|
| auto-lang `cargo test -p auto-lang-core --lib api::targets::tauri` | 6/6 | 复用热构建 | 0.00s |
| auto-lang `cargo test -p auto-api-gen --lib` | 5/5（含既有 fixture 锁与 mock IPC 派发） | 复用 | 0.01s |
| auto-ui `cargo test -p auto-ui-tools --features ace-vue --lib tauri_backend` | 8/8 | 复用 | 0.00s |
| auto-ui `--test plan1073_tauri_backend` | 7/7 | 复用 | 1.26s |
| auto-ui `--test plan1073_tauri_wiring -- --test-threads=1` | 1/1 | 复用 | 5.12s |
| 真实语料编译核（手工，非日用测试） | `013-todo` 与夹具的后端 crate `cargo check` 均 Finished 0 警告 | 探针 target | 0.35–0.39s |

新增用例（均 <10s）：`plan1073_types_reexport_from_backend_crate_or_inline_default`、`plan1073_ipc_type_matches_command_signature_mapping`（lang-core，各 <0.01s）；`plan1073_tauri_client_camel_case_keys_and_channel_streams`、`plan1073_tauri_backend_package_name_is_cargo_valid`（api-gen，各 <0.01s）；`plan1073_{backend_type_matches_a2r_storage_view,adapt_arg_and_ret_bridge_ipc_to_implementation,find_signature_reads_transpiled_functions,stream_sources_are_recognized,companion_stems_are_validated}`、`plan1073_shell_{cargo_dependency_replaces_stale_pre_1073_lines,lib_rs_registers_commands_once,build_rs_and_capability_follow_the_registered_commands}`（auto-ui lib，各 <0.01s）；集成 `p1073_backend_crate_is_generated_from_the_contract`、`p1073_backend_failure_keeps_the_previous_crate`、`p1073_backend_without_contract_is_a_noop`、`p1073_backend_refuses_reserved_companion_modules`、`p1073_backend_plans_a_real_example`、`p1073_ipc_client_and_commands_match_the_backend_contract`、`p1073_shell_wiring_binds_the_generated_backend`（合计 1.26s，串行）；`p1073_generate_ui_tauri_runs_the_ace_vue_lane_with_backend_and_ipc`（5.12s，含三次完整生成）。夹具 `auto-ui/crates/auto-ui-tools/tests/fixtures/plan1073-tauri-notes/`。

next: T-03（预备构建车道 + 真实窗口档）。

2026-11-30 stage: work（T-03 实跑产品窗口）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass | worktree: `D:/autostack/.wt/lang-1073/{auto-lang,auto-ui}` @ `plan-1073-dev` | task_ids: T-03 | code_commit: auto-lang `43fa6336f`（基于 `6e8c6dd48`）, auto-ui `99742d9e`（基于 `0a03ffb0`）| siblings（只读）: auto-down `456c86ac8`, auto-web `5d97406`, auto-man `30891a5` | evidence: 真实工具链实跑（摘要如下；原始日志在 `plan-artifacts/plan-1073/probe-*.log`，merge 时折叠删除）。

**入口与命令（冻结）**。①预备构建车道 `cargo run -p auto-ui-tools --features ace-vue --example plan1073_tauri_build`（`auto-ui/crates/auto-ui-tools/examples/`，显式 prep，日用测试不触发编译）：复制夹具并把 `pac.at` 的 render 置为 `tauri` → `generate_report_with`（`frontends: ["tauri"]`，`AUTO_UI_ACE_VUE=1`）→ `materialize_ui_components`/`npm_install`/`install_shadcn_components` → `tauri::init_tauri` → `generate_api` + `wire_tauri_shell` → `vite build` → 去掉 devUrl 改内嵌 dist → `cargo build`。退出码 0；总耗时 57–66s（generate 3.8s；pnpm 各步 1.4–2.5s；vite build 0.66–2.13s；壳 cargo build 28–35s；撤权变体增量 4.8–5.5s）。产物 `target/p1073/{app-allowed.exe, app-denied.exe}`（debug，14.3MB 各一）+ `stamp.json`（夹具/生成器源/mjs/auto-lang 两文件的 SHA-256、rustc·cargo·node 版本、两仓 HEAD、两 exe 哈希）。②窗口档 `AUTO_UI_TAURI_E2E=1 cargo test -p auto-ui-tools --features ace-vue --test plan1073_tauri_window -- --test-threads=1`。③真实产品入口 `run_tauri_project`（=`run_ui("tauri")`）一次性实跑探针（未入库）。

**真实工具链在 T-03 揭出并修复的缺陷（单测的单词命令夹具无法暴露，均在首次壳构建中出现）**：(a) `tauri-build: invalid permission identifier 'allow-list_notes'`——Tauri 权限标识符不许下划线，tauri-build 把命令名 `_`→`-`（实测 ACL：`allow-list-notes`/`allow-add-note`…）；`shell_capability` 改按此映射。(b) `cannot find module or crate api`——表达式路径不向父模块解析 `use` 别名，壳根的 `use <backend> as api;` 到不了 `commands` 模块；改为壳根 `use <backend>::api;` + wired 形式的 `commands.rs` 首行 `use crate::api;`。(c) `no method named emit found for struct Channel<TSend>` / `expected InvokeResponseBody, found Value`——Tauri 2.13 的 `Channel` 需 `<serde_json::Value>` 类型参数且方法为 `send`。(d) 预备车道首跑 `frontends: ["vue"]`——夹具 pac 未声明 tauri render，被车道内的"必须产出后端 crate / frontends==tauri"断言当场拦下（断言保留）。

**V-B-TAURI 真实窗口结果（WebView2 Runtime 158.0.4370.45，页面源 `http://tauri.localhost`，IPC 由页面内 `__TAURI_INTERNALS__.invoke` 发出，关闭=向主窗投递 WM_CLOSE）**：

| 用例 | 断言的独立预期 | 实测 | 耗时 |
|---|---|---|---|
| `p1073_window_invoke_events_and_close` | `list_notes`=2 条种子；`add_note {noteTitle:"third"}`=`{id:3,…}`；`rename_note {noteId:1,noteTitle:"renamed"}`=`{id:1,title:"renamed"}`；`rename_note(99)`=`null`；`sum_ids {ids:[1,2,3]}`=6；再列可见写入（3 条，首条已改名）；`note_ticks` Channel 按序 3 条消息 + `{end:true,index:3}`；`nope`→`nope not allowed. Command not found`；WM_CLOSE→退出码 0 | 全部相符 | 0.684s |
| `p1073_window_revoked_command_is_denied`（`app-denied.exe`，撤 `allow-rename-note`） | `list_notes` 仍放行且=种子；`rename_note`→`rename_note not allowed. Permissions associated with this command: allow-rename-note`；退出 0 | 全部相符 | 0.701s |
| `p1073_window_close_and_reopen_resets_state` | 首开 `add_note`→id 3、退出 0；重开 `list_notes`=2 条种子（内存态复位）、退出 0 | 全部相符 | 1.253s |
| `p1073_window_frontend_is_the_lane_product` | 页面含 lane 产物按钮 `Ping` 与文本 `Notes: notes`；点击后变 `Notes: pong`；退出 0 | 全部相符 | 0.896s |

`test result: ok. 4 passed`，总 5.22s（含 stamp 逐项校验）。**负控**：门控开而无 `stamp.json` → 4 例具名失败 `tauri.window.preparation-missing`（不跳过）；stamp 条目与现源不符 → 具名失败 `tauri.window.preparation-stale: …`（开发中实测一次，4 FAILED）；门控关（`AUTO_UI_TAURI_E2E` 未设）→ 4 例不执行、打印 `not executed (window lane; not a PASS)`——**条件排除，不充 PASS**。**资源**：每例均经 WM_CLOSE 正常退出（exit 0），用例后无 `app-allowed/app-denied/app.exe` 残留进程。

**真实产品入口**：`run_tauri_project(proj)` → Step 1 API client → Step 2 后端 crate `proj-back`（5 命令）→ Step 3/4 组件与依赖 → Step 5 `tauri dev`（DevCommand `cargo run` → `target\debug\app.exe`）→ 窗口出现 → WM_CLOSE → `Ok(())`，11.35s，无残留进程。**注**：该次探针工程的 `tauri.conf.json` 已被预备车道改为内嵌 dist（无 devUrl），所以 `beforeDevCommand`（vite dev @3000）这条"全新 init 后的开发服务器"支路**未实跑**——`init_tauri` 写出 devUrl 的分支只有代码走查，记观察项。

**失败/恢复/保旧（产品级）**：契约解析失败或桥接拒绝 → 具名错且后端 crate 零写入（T-02 集成，逐字节比对旧 crate）；后端缺失时壳接线拒绝 `tauri.shell.backend-missing`（集成负控）；lane 无法派生的源在 `AUTO_UI_ACE_VUE=1` 下 `ace.vue-lane-unsupported`（集成负控，不回退旧道）；壳 rustc 失败时预备车道在复制前中止，旧预备 exe 不被替换（T-03 开发中 (a)(b)(c) 三次真实失败均如此）；重开=干净的新进程从种子启动。

**资源与身份**：SDK=crates.io（aliyun 镜像）`tauri 2.13.0`/`tauri-build 2.8.0`/`@tauri-apps/{cli,api} 2.13.0`；目标=x86_64-pc-windows-msvc debug；源=夹具 `tests/fixtures/plan1073-tauri-notes/`（4 文件，哈希在 stamp）；平台=Windows 桌面会话（Linux/WSL 腿按 2026-11-14 裁定排除，归专用 Linux 环境）。

**本会话测试汇总（work 阶段终态，均 `--features ace-vue`）**：

| 模块/范围 | 结果 | 执行数/排除数 | 准备 | 执行 |
|---|---|---|---|---|
| auto-lang `-p auto-lang-core --lib api::targets::tauri` | 6/6 | 6/0 | 复用热构建 | 0.00s |
| auto-lang `-p auto-api-gen --lib` | 5/5 | 5/0 | 复用 | 0.01s |
| auto-ui `--lib tauri_backend` | 8/8 | 8/0 | 复用 | 0.00s |
| auto-ui `--test plan1073_tauri_backend` | 7/7 | 7/0 | 复用 | 1.29s |
| auto-ui `--test plan1073_tauri_wiring` | 1/1 | 1/0 | 复用 | 5.16s |
| auto-ui `--test plan1073_tauri_window`（`AUTO_UI_TAURI_E2E=1`） | 4/4 | 4/0 | 预备车道 61s（显式，单独计时） | 5.22s |
| auto-ui `--test plan1073_tauri_window`（门控关） | 不执行 | 0/4（条件排除，不充 PASS） | — | 0.00s |

新增窗口用例 4 个均 <10s（见上表）。统一回归门：待终审后由 merge 在冻结提交上跑受影响固定组并集（见 T-04/T-05 收据）。

next: review。

`stage: work | plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1073/{auto-lang,auto-ui} | branch: plan-1073-dev（两仓）| base_commit: auto-lang a47671c7865201a8b2dfa403f3b8338491df7ebb, auto-ui 9546befe605270ada2eb2e0c9f72759b7749dcdf | code_commit: auto-lang 43fa6336f（代码，基于 6e8c6dd48）+ 4fd114beb（规范/债务，文档）, auto-ui 99742d9e（基于 0a03ffb0）| dependency_revisions: auto-down 456c86ac886f9781e56f6153ce9aa41cd59e5c8e, auto-web 5d97406, auto-man 30891a5（只读兄弟）| task_ids: T-01, T-02, T-03 | blockers: 无 | next_responsible_role: review（T-04，`review_scope: final`）`

**移交就绪记录**。①work 自有 AC：AC-01（§5 原分母齐、输入/独立预期/负控/依赖可追溯）=T-01 ①③⑤ + 夹具/stamp；AC-02（真产品入口及适用原检查、故障/恢复/资源/来源身份）=T-03 真实窗口 4/4 + 真实入口 `run_tauri_project` + 负控 + stamp 身份；AC-03（同树冻结独立复审、交付 source/SDK/ABI 与证据）=待 T-04。②合同内未决发现：无（边界五项已具名入 D-1073-01..05，不在本计划合同内）。③统一回归门：**留给 merge 在冻结提交上执行**——auto-lang 受影响固定组并集 `cargo t auto-lang-core auto-api-gen`（本会话已跑一遍，见下）；auto-ui 受影响面=`auto-ui-tools` 的 Tauri/lane/工具协议测试目标（无 `cargo t` 固定组覆盖，按 `--features ace-vue` 显式目标）。④身份：lang HEAD `4fd114beb`、ui HEAD `99742d9e`，两树干净。

**固定组实跑（auto-lang worktree，`cargo t auto-lang-core auto-api-gen`，2026-11-30）**：`auto-api-gen` PASS；`auto-lang-core` 1689 run / 1678 passed / **11 failed** / 128 skipped，总 113s（与另一会话的 `nextest -p ace-native` 并行）。11 红全部为 `test_cases::aac_baseline::tests::v01..v06`（6）与 `test_cases::obligation_ledger::tests::p985_*`（5）——**基面重放**：把本计划改动文件还原到 `a47671c78` 后同 11 例同样失败（3 passed / 11 failed），即基面既有红、与 API targets 改动无关，不判为本计划回归。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 2 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1073/{auto-lang,auto-ui} @ plan-1073-dev | commits: lang 43fa6336f + 4fd114beb, ui 99742d9e | 证据锚点: 真实 Tauri 窗口档 4/4（invoke/Channel 事件/撤权/关闭重开）+ 真实入口 run_tauri_project Ok + 单测/集成 31 例全绿 | next: review`

## 10. 待澄清事项

T-01 已核（§9 收据）。**观察项（非阻塞）**：①auto-ui master 默认 feature 构建红（`auto-ui-runtime` `ase_gallery.rs:223` 非测试 `todo_closure_files` 与 `iced/renderer/devtools.rs:5452/5462` 引用 `ace-bridge` 门控模块，5×E0433；lang `a47671c78` × ui `9546befe` 基面实测，日志 `plan-artifacts/plan-1073/probe-baseline-build.log`）——非本计划改面，本计划所有 auto-ui-tools 构建以 `--features ace-vue` 规避，候选债务 D-1073-03 记入 KNOWN-DEBT。②原 `tauri_backend.rs` 占位/路径错配/类型双源为既有缺陷，由 T-02 修复（非范围变更：原合同 B-TAURI-I 即"接 Rust backend 生成"）。

2026-11-30 stage: review（T-04 独立终审，`review_scope: final`）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: **needs_fix** | reviewer: 独立上下文子代理（通用型，与实施会话分离；同一冻结树）| reviewed_commit: auto-lang `4fd114beb`, auto-ui `99742d9e`（两树复审前后均干净）| base: lang `a47671c78`, ui `9546befe`。

**复现**：真实窗口档 4/4（6.23s，每例 1.07–1.71s 含 stamp 校验 1.79–2.46s）、预备车道 68.1s、单测 8/8、集成 7/7 + 1/1、auto-lang 5/5 + 6/6；既有 11 红确认为钉死文档哈希的台账用例（与本计划无关）；基面默认 feature 构建红与代码一致。复审者另实跑 `run_tauri_project` 的**开发服务器形态**（全新工程，页面源 `http://localhost:3000`，47.7s `Ok(())`，WM_CLOSE 退出，无残留），并在该真实页面里经官方 `@tauri-apps/api/core` 动态导入生成的 `src/lib/api.ts`：`add_note`→id 3、`rename_note(99)`→null、`sum_ids([1,2,3])`→6、`note_ticks(new Channel())` 按序 3 条——即 UI handler→`@/lib/api` 之外的"生成客户端→后端"一段在真窗内成立（旧前端道）。

**发现**：F-1（must-fix）契约含枚举/别名类型时两个生成器都报 OK 并写盘，`types.rs` 得 `pub struct Status {}`，`cargo check` 失败，只在 `tauri dev` 才暴露——须写前具名拒绝并加负例；F-2（should-fix）`-> []int` 与 `?int` 参数未桥接即拒绝；F-3（should-fix）生成器自有的 capability 再生不收敛（撤掉的命令仍留 `allow-*`，`CAPABILITY_MARKER` 从未被读）；F-4（should-fix）用户 `build.rs` 被无条件覆盖；F-5（must-fix/健康）example `write_stamp` 的 `Result` 未处理；F-6（should-fix）stamp 只绑 7 个文件，未绑生成产物与 `vue.rs`/a2r/`pkg.rs`/example 自身；F-7 规范漏写 `?T` 前缀这一默认输出变化；F-8 标量 `int` 返回 `as i32` 静默截断未记；F-9 V-B-TAURI 的 `cargo t ace-a2x generated-delivery-controls` 腿未跑未排除、§9"未决发现：无"不实；F-10..13 备注（门控关在 libtest 下计为 ok；文本重写规则的已知局限；`tool_ops.rs:182/206` 为基面既有 rustfmt 漂移）。**边界裁定**：(i) lane 不派生调后端的 handler 使 V-TS-CONSUMER-UI 的 Tauri 格不完整——复审认为需用户在 merge 时裁定而非计划自行判为合同外；(ii) 开发服务器支路经复审实跑成立；(iii) 后端函数体沿 a2r 在合同内。

next: work（第 1/3 轮修复）。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 3 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1073/{auto-lang,auto-ui} | commit: lang 4fd114beb, ui 99742d9e | next: work`

2026-11-30 stage: work（第 1/3 轮修复，对应终审 F-1..F-9）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass（切片交付）| worktree: 同上 | code_commit: auto-ui `b2b6666c`（基于 `99742d9e`）, auto-lang `826015b81`（文档，基于 `4fd114beb`）。

**闭合行（发现 → 不变量 → 修复 → 永久用例 → 现状）**：
- F-1 → 契约类型只能是记录 → `plan_tauri_backend` 在解析后、任何规划前拒绝 `alias_of.is_some() || fields.is_empty()` 的类型（`tauri.backend.type-shape: contract type \`X\``）→ `p1073_backend_refuses_non_record_contract_types`（`pub enum Status { Todo, Done }` + `-> Status`：具名拒绝、零写入）→ 闭合。
- F-2 → 整数宽度桥接对称 → `adapt_ret` 增 `Vec<i64>→Vec<i32>`（`.into_iter().map(|v| v as i32).collect()`）与 `Option<i64>→Option<i32>`；`adapt_arg` 增 `Option<i32>→Option<i64>`（`n.map(|v| v as i64)`）；非整数列表/可选仍具名拒绝 → `plan1073_review_repairs_bridging_capability_and_type_shape` → 闭合。
- F-3 → 生成器自有的 capability 每次按已注册命令重生成 → `shell_capability` 对含 `CAPABILITY_MARKER` 的文件按 `None` 处理（用户手写仍只追加）→ 同上单测（撤掉的命令失去 `allow-*`；用户文件保留原授权）→ 闭合。
- F-4（用户 `build.rs` 被覆盖）→ 未改代码，规范边界已写明并记 **D-1073-07**（含接线非事务、中断时 `rust.old-*` 不回收——复审 §6 所列）。
- F-5 → example `write_stamp(..).expect("stamp")`；重跑日志无 `unused Result` 警告 → 闭合。
- F-6 → stamp 增 `generated` 组（`gen/back/rust/**`、`api.ts`、`commands.rs`、`lib.rs`、`build.rs`、`Cargo.toml`、`tauri.conf.json`、`default.json` 的 SHA-256），`sources` 组增 example 自身、`vue.rs`、`pkg.rs`、`lib.rs`、`trans/rust.rs`、`shared_generation.rs`；窗口档逐项复核（开发中因前缀 bug 被判 `preparation-stale`，修正后通过——负控顺带成立）→ 闭合。
- F-7/F-8 → 规范补写默认输出的第二处变化（`?T`）、仅记录类型、`int` 返回收窄（新债务 **D-1073-06**）→ 闭合。
- F-9 → V-B-TAURI 语言侧腿补跑：`python scripts/fixed-tests.py ace-a2x --prepare-only`（exit 0）后 `cargo t ace-a2x generated-delivery-controls` → **PASS: ace-a2x / PASS: generated-delivery-controls**，397s（含 prep）；§9"未决发现"表述由本记录更正 → 闭合。
- F-10..13：备注。F-10（门控关时 libtest 计 `ok. 4 passed`）按"条件排除不充 PASS"在本收据与台账口径登记，不改代码。

**修复后实测**：auto-ui `--lib tauri_backend` 9/9（0.00s）；`--test plan1073_tauri_backend` 8/8（1.90s）；`--test plan1073_tauri_wiring` 1/1（5.17s）；预备车道 exit 0（53s、75s 两次）；`AUTO_UI_TAURI_E2E=1 --test plan1073_tauri_window` **4/4**，每例 1.152 / 1.270 / 3.076 / 1.322s（stamp 增项后仍 <10s）。改动文件 rustfmt 0 漂移。

**auto-ui 既有测试（`--features ace-vue --no-fail-fast`，串行）**：`legacy_build_semantics` 0/0（2 ignored）；`plan124_ace_vue_routes` 2/3（`ace_project_uses_the_checked_package_for_the_original_photo_gallery` FAILED）；`plan980_010_form_short` 1/1；`plan980_ace_vue_tool_wiring` 0/1（`p980_ace_vue_tool_wiring_key_gate_and_named_rejects` FAILED）；`tool_process` 22/22（9 ignored）。**两处失败为基面既有红**：在 auto-ui 主检出（master `e35e5eaf`，本计划未触）单独重放，报同一错误（`ace.vue-lane-error … 029-photo-gallery` 与 `ace.vue-lane-unsupported … fp_editor` 缺席 `FpNoteEditor[.DraftEdit/.TogglePreview]`），与本计划改面无关。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 4 | from: work | to: review | status: execution_done | outcome: pass（第 1 轮修复交付）| commits: lang 826015b81, ui b2b6666c | next: review（定向复审）`

2026-11-30 stage: work（用户裁定补验：V-TS-CONSUMER-UI 的 Tauri 格必须由演示产生的界面 handler 触发）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass（判定条件闭环）| worktree: 同上 | code_commit: auto-ui `b32841f0`（基于 `b2b6666c`）, auto-lang `2014b823c`（文档，基于 `826015b81`）。

**裁定与裁定前状态**：终审与用户均指出，真窗证据此前只证明 IPC/后端/权限/事件；"生成客户端 → 后端"一段是复审者在旧前端道上动态导入客户端直接调用的结果，缺"界面 handler 触发"的证据。用户裁定该调用链属 1073 必验范围，`D-1073-01` 在收据补齐前为合入阻塞项；最小补验=Notes 夹具点「添加」→ handler 经生成客户端调 `add_note` → 页面显示后端返回记录，并保留断链反控。

**补齐（lane 侧能力按用户"可由 Vue lane 维护方修"的许可在本仓实现）**：
- `auto-ui-runtime/src/ui/ace_vue_script.rs`：承载判定（PLAN-108 具名承载）扩面——handler 体除 Http 效应族外，`use <mod>.api: …` 声明的**契约函数调用**同样视为承载的有效原因；其它域外调用保持具名缺席硬拒。契约函数名来自文件级 AST（`extract_api_imports_from_ast`）与原始源码扫描（`api_contract_import_names`，文件级 AST 对 app.at 的 `use` 不可见时兜底）。lane 基稿 `VueGenerator::with_project_api_functions` 拿到同一清单，承载体因此发射 `import { … } from '@/lib/api'` 与 `await …`。诊断行改为 `ace.vue-lane-carried: … 的 Http 效应/契约调用 handler 由受检旧道体承载：…`（逐名在案，不静默）。
- `auto-ui-tools/src/vue.rs`：`use back.api: …` 是契约客户端导入、不是 store 单元——不再触发会抹掉该行的组件源 prep（此前正是它让承载体缺 import/await）。
- 夹具 `tests/fixtures/plan1073-tauri-notes/src/front/app.at`：新增「Add」按钮，`.Add` handler `let note = add_note("from-ui")` 并把 `note.id`/`note.title` 显示到 `Last: …`；`Ping` 保留为纯状态 lane 派生件。
- 预备车道：撤权变体改为同时撤 `allow-rename-note` 与 **`allow-add-note`**（界面调用链的断链反控）。
- 窗口档新增 `p1073_window_ui_handler_calls_the_backend`：`app-allowed.exe` 点「Add」→ 页面出现 `Added: 1` 与 `Last: 3 from-ui`（后端返回的记录）；`app-denied.exe` 同一点击 → 状态保持 `Added: 0` / `Last: 0 none`（撤权后调用链断开）。
- 接线测试（`plan1073_tauri_wiring`）拆两段：纯状态源证明 lane 开关（`a2x_rt.mjs` 产物）；契约调用源证明承载体（`@/lib/api` 导入 + `await add_note(`）。

**实测（冻结提交 `b32841f0` / `2014b823c`，两树干净）**：unit 9/9（0.00s）；集成 8/8（1.93s）；接线 1/1（6.85s，四次生成）；窗口 `AUTO_UI_TAURI_E2E=1` **5/5**（8.69s；invoke 0.684 / denied 0.647 / reopen 1.863 / frontend 0.920 / **ui_handler→backend 0.966 + frontend_denied 1.482**）；`plan980_010_form_short` 1/1、`tool_process` 22/22（9 ignored）；既有两红（`plan124` 相册、`plan980` 的 `fp_editor`）在本次 lane 改动后**仍旧同形失败**（同一用例、同一消息），属基面既有红。预备车道 exit 0（82s）。改动文件 rustfmt 0 漂移，`git status` 空。

**规范/债务**：`m2-autoui.md` §16 边界改为"契约调用 handler 由受检旧道体承载（具名诊断）"，验证入口补该窗口用例；`KNOWN-DEBT` `D-1073-01` 收窄为残余（lane **原生**派生 handler body 与通用"分支内调用形→通道调用承载"仍归 1072 `#6p`/982；真窗收据已具备）。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 5 | from: work | to: review | status: execution_done | outcome: pass（用户裁定补验闭环）| commits: lang 2014b823c, ui b32841f0 | next: review（定向复审 #3）`

2026-11-30 stage: work（第 2/3 轮修复，终审 #3 的 F-19/F-20/F-21/F-22/F-23）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass（切片交付）| worktree: 同上 | code_commit: auto-ui `8e31cd2d`（基于 `b32841f0`）, auto-lang `d4ac2c48`（文档）。

**闭合行**：
- F-19（被指"修复引入的回归"）→ **归因更正**：013-todo 注入文件级 `use back.api` 后的失败发生在**包面**生成器（`ace_package_sfc`，`ace.vue-lane-error … model has no field store`），在我的改动之前即存在；真正需防的是"跳过 store 预处理"。已把预处理谓词细化为**只按单元 use 触发**（`use <unit>: …`，排除包形态 `use { … }` 与 `use back.api: …`）：契约客户端导入只在无 store 单元的源里保留（承载成立），store 单元源仍走 prep 内联。永久用例 `p1073_store_unit_source_still_preps_and_generates`（013-todo 原样 → 生成绿）与 `p1073_lane_carries_contract_call_handlers`（夹具 → `@/lib/api` 导入 + `await add_note(`）分别守住两侧。注入契约导入的包面源失败另记 **D-1073-08**（具名拒绝，非静默）。
- F-21 → ①原始源码扫描只认 `back.api`（`utils.api` 等不再被当契约客户端）；②同名文件级 `fn` 优先：名字从承载集剔除，handler 保持具名缺席（fail-closed，不静默改调客户端）。
- F-22 → 表达式块/if 体里的契约调用改由语句走查检测（`stmt_contains_contract_call`）。
- F-23 → 承载体见证拆为独立用例（`p1073_lane_carries_contract_call_handlers`），原合并用例降为 lane 开关见证。
- F-20（模块形态 `use back.api` + `api.<fn>(…)`）→ 规范边界与债务已写明：不进承载（具名缺席）。F-24（负控只断言状态未变、未取 ACL 错误文本）→ 备注，不改。

**修复后实测（冻结提交 `8e31cd2d` / `d4ac2c48`，两树干净）**：unit 9/9（0.00s）；集成 8/8（1.97s）；接线 **3/3**（12.30s，分三例：lane 开关 ~4.5s / 承载体 ~4s / store 基线 ~3.8s）；`plan980_010_form_short` 1/1（0.57s）、`tool_process` 22/22（9 ignored，1.05s）；预备车道 exit 0（69s）；窗口 `AUTO_UI_TAURI_E2E=1` **5/5**（8.67s；invoke 0.806 / denied 0.688 / reopen 1.757 / frontend 0.938 / ui_handler→backend 0.915 + frontend_denied 1.467）。改动文件 rustfmt 0 漂移。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 6 | from: work | to: review | status: execution_done | outcome: pass（第 2 轮修复交付）| commits: lang d4ac2c48, ui 8e31cd2d | next: review（定向复审 #4）`

2026-11-30 stage: work（第 3/3 轮修复，终审 #4 的 F-25/F-26/F-27）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: pass（切片交付）| worktree: 同上 | code_commit: auto-ui `e3e9e2cd`（基于 `8e31cd2d`）, auto-lang `258cb1f84`（文档）。

**闭合行**：
- F-25（新用例 >10s，测试纪律硬门）→ store 单元基线用例换为**最小** store 夹具（`store MyStore` + `use mystore: MyStore` 的两文件前端，无 backtick 模板），三次连续单跑 in-test **3.32 / 3.33 / 3.36s**（单测 wall 4.2–6.3s）；它见证 store 单元被解析/内联（handler 调 `store.Bump()`——缺单元即红，复审已按同一写法实测）；"契约导入排除不跳过 prep"这一语义由 D-1073-08 的具名拒绝与代码走查覆盖。013-todo 叠加文件级契约导入的事实只保留在 D-1073-08，不再作为用例。
- F-26（规范措辞）→ §16 改为"含单元 use 或包面 use 的源在文件级再加 `use back.api: …` 时由包面生成器具名拒绝（`ace.vue-lane-error: 包面 SFC 生成失败 …`），不是逐 handler 缺席"；同名本地函数行改为"该名字不参与承载，该文件中的调用保持具名缺席（不静默改调客户端，也不用本地函数顶替）"。
- F-27（债务范围）→ D-1073-08 现象句纳入"store 单元 use"的前端源。

**接线三例实测（单跑，in-test）**：`p1073_generate_ui_tauri_runs_the_ace_vue_lane_with_backend_and_ipc` 6.87s；`p1073_lane_carries_contract_call_handlers` ≈3.3s；`p1073_store_unit_source_still_preps_and_generates` 3.32–3.36s（wall 6.3 / 4.2 / 4.3s）。均 <10s。

**修复轮次记账（work↔review 上限 3）**：review#1→修复1（F-1..F-9）、review#2→修复2（用户裁定补验 + lane 承载）、review#3→修复3（F-19/F-21/F-22/F-23 + 规范）、review#4→本次 F-25/F-26/F-27 小修（用户裁定已确认闭合；仅存测试时长与措辞）。已达上限，后续只做定向确认，不再开新一轮全量复审。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 7 | from: work | to: review | status: execution_done | outcome: pass（第 3 轮修复交付）| commits: lang 258cb1f84, ui e3e9e2cd | next: review（定向确认）`

2026-11-30 stage: review（T-04 独立终审，`review_scope: final`，收口）| plan_id: PLAN-1073 | plan_revision: r1 | outcome: **pass** | reviewer: 独立上下文子代理（与实施会话分离，同一冻结树）| reviewed_commit: auto-ui `e3e9e2cd`（+ 其定向确认后按复审预授权的精确两行修正 `b3519b82`）, auto-lang `258cb1f84`（+ `11a5882ba` 记录句修正）| base: lang `a47671c78`, ui `9546befe`。

**复审轨迹（4 轮全量 + 1 轮定向确认，均在冻结树、两树干净）**：review#1 needs_fix（F-1 非记录类型写前拒绝、F-2 宽度桥接、F-3 capability 重生成、F-5 未处理 Result、F-6 stamp 绑定、F-7/8 规范、F-9 语言腿、F-4/F-10..13 记录）→ 修复 1；review#2 needs_fix（F-14 非 optional 路径的 `?int`、F-15 空记录、F-16..18 记录）→ 修复 2；用户裁定 V-TS-CONSUMER-UI 的 Tauri 格必须由界面 handler 触发 → lane 契约调用承载 + 真窗收据；review#3 确认用户裁定收据（非空反控）并把 F-19 归因更正（包面路径既有）、F-21/F-22/F-23 修复；review#4 只剩 F-25（新用例 >10s）与 F-26/F-27（措辞）→ 修复 3；定向确认 F-25/26/27 全过，新增 F-29（最小化用例空见证）→ 按复审给的可区分写法修正（handler 调 `store.Bump()`；缺单元即红）。

**终审结论**：用户裁定的收据独立复现（生成界面点击 → `await add_note` → 后端记录渲染；撤权反控非空：同一断言在断链下失败，ACL 错误文本被复审者实测捕获）；AC-01/AC-02/AC-03 全 pass；F-19/F-21/F-22/F-25/F-26/F-27 闭合；剩余项皆"备注"级或已入债务（D-1073-01..08）。复审明示：F-29 修正后 **PLAN-1073 可合入**。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 8 | from: review | to: merge | status: reviewed | outcome: pass | reviewed_commit: ui b3519b82 + e3e9e2cd, lang 11a5882ba + 258cb1f84 | next: merge`

2026-11-30 stage: merge（PLAN-1073:r1，checkpoints: `prepared` → `landed` → `canonical_verified` → `archived`）| outcome: pass | completion_kind: delivered。
- **`prepared`**：复审 pass 绑定 `reviewed_commit` ui `b3519b82`/`e3e9e2cd` + lang `258cb1f84`；规范增量=`m2-autoui.md` §10.1/§10.2 TAURI 行 + 新增「Tauri 工程接管（PLAN-1073，2026-11-30）」节；债务 `D-1073-01..08`；交付提交=rebase 后 `ui 3e357cd3` / `lang 1fcffacd1`。两 worktree `wt-guard` clean（auto-ui 的 326 个 pnpm 链接在守卫前按"只删链接"规则清除，目标全在树内）。
- **`landed`**：rebase 到当时 master（ui `acbd90a0`（master 侧 1165/1166 只改 `ace_ac_guest`/`ace_node_desktop`/`ace_route`/`mod.rs`，与本面零重叠）、lang 仅 `KNOWN-DEBT` 尾部冲突，按"master 全文 + 本计划 D-1073 块"解决）；`git range-diff` ui 7/7 `=`；lang 5/7 `=`，两处 `!` 仅为 `KNOWN-DEBT` 尾部 hunk 上下文（`git diff master..HEAD` 删除行数=0，纯追加）；master `--ff-only` 落地：lang `1fcffacd160517352dd7b3153b4a605f99227bc8`（旧 `6e8c6dd48…258cb1f84` → 新 `f52f65261…1fcffacd1`），ui `3e357cd382005cc1dfeb78a96ba8ad1eea441ca4`（旧 `0a03ffb0…b3519b82` → 新 `5167297a…3e357cd3`），无 merge commit。
- **`canonical_verified`**：`docs/specs/ace-migration/m2-autoui.md`（含 §16，sha256 `d5ee7abe79a8176aba1076262529f302e1dcbe3bb042b7c6aefeab3aa1bdd5e2`）+ `docs/plans/KNOWN-DEBT-AND-RISKS.md`（D-1073-01..08 八块）均在落地提交内。
- **合入基面验证**（rebase 后冻结提交，本会话实测）：lang `cargo t auto-lang-core auto-api-gen` → `auto-api-gen` PASS，`auto-lang-core` 1689/1678 通过、11 个既有红（`aac_baseline::v01..v06`、`obligation_ledger::p985_*`，与基面同形且与改面无关），358s；ui `--lib tauri_backend` 9/9（0.00s）、`--test plan1073_tauri_backend` 8/8（1.96s）、`--test plan1073_tauri_wiring` 3/3（15.41s）、`plan980_010_form_short` 1/1、`tool_process` 22/22（9 ignored），ui 套件合计 149s；预备车道 exit 0（75s）；窗口 `AUTO_UI_TAURI_E2E=1` **5/5**（9.44s；invoke 0.702 / denied 0.746 / reopen 1.849 / frontend 0.977 / ui_handler→backend 0.946 + frontend_denied 1.505）。两处既有红（`plan124` 相册、`plan980` `fp_editor`）未变（早前在主检出复现）。
- **`archived`**：本文件 `git mv` 至 `docs/plans/archive/`，frontmatter `status: archived`，与主检出簿记一并提交；相对链接从新父目录校验（`../../specs/overview.md`、`980-ace-m2-autoui.md#0-变更摘要`）。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 9 | from: merge | to: done | status: archived | outcome: pass | landed_master: lang 1fcffacd1, ui 3e357cd3 | next: done`

### `cleaned`（2026-11-30）
- **守卫**：五棵 worktree（`lang-1073/{auto-lang,auto-ui,auto-down,auto-web,auto-man}`）`wt-guard.ps1` 全部输出 clean；auto-ui 的 326 个 pnpm 符号链接（都在 `target/p1073` 的 node_modules 内，目标全部在树内）已按"只删链接、不穿透"规则先清除。
- **移除**：五棵 worktree 全部 `git worktree remove`；两仓 `plan-1073-dev` 已删（auto-lang 指向 `1fcffacd1`、auto-ui 指向 `3e357cd3`）；组目录 `D:/autostack/.wt/lang-1073` 已删；两仓 `git worktree list` 均无 1073 残留。
- **暂存区**：`D:/autostack/plan-artifacts/plan-1073/`（2.7 GB：预备车道探针、转译/后端探针、全部日志、复审 scratch 含 2.1 MB 探针工程）在结论折叠进本文件 §9 后整目录删除；`.retention/policy.json` 已登记 closeout（`merge_closeouts` 34 条，`last_merge_closeout=2026-11-30T10:16:14+08:00`，`holds=[]`），JSON 经 `json.load` 校验。无具名未解决问题持有。
- **完成文档**：本收据与 archived 状态已提交到 auto-lang 主检出（归档提交 `bab769e92`；其后主检出新增的其他计划提交不触及本计划文件）。
- **落地/部署观察**：本计划为源码+规范交付，未隐式触发发行/发布构建；消费者如需发布态二进制（auto-ui tools／Tauri 壳工程）请按各仓规范显式构建。预备产物（`app-allowed.exe`/`app-denied.exe` 及壳工程）随 worktree 删除，符合"构建中间产物不回收"裁定。
- **批回归到期检查**：PLAN-1073 编号非 10 的倍数，亦非具名里程碑；按 regress due-check 不触发 `cargo t all`（下一次批量由编号 10 倍数或具名里程碑触发）。

`stage: goal | plan_id: PLAN-1073 | plan_revision: r1 | round: 10 | from: merge | to: done | status: archived | outcome: pass | landed_master: lang 1fcffacd1, ui 3e357cd3 | spec: docs/specs/ace-migration/m2-autoui.md (§16, sha256 d5ee7abe79a8176aba1076262529f302e1dcbe3bb042b7c6aefeab3aa1bdd5e2) | debt: D-1073-01..08 | archive: docs/plans/archive/1073-autoui-tauri.md | cleanup: 5 worktrees + 2 branches + group dir + 2.7 GB scratch removed; registry refreshed | next: done`
