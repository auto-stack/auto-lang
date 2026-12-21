---
plan_id: PLAN-1413
status: archived
feature_name: "M3.5 Spark A2R 应用后端的文件、环境与类型适配"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-21
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/a2r-std/project.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/a2r-std, auto-lang/auto-a2r]
current_step: 6
total_steps: 6
---

# PLAN-1413 · M3.5 Spark A2R 应用后端的文件、环境与类型适配

## 0. 变更摘要

为 M3.5 Spark 上 Explorer 和 Config 生成的 Rust 后端补齐文件、环境访问和实际调用所需的类型适配。与已归档的 [UI-283](../../../../auto-ui/docs/plans/archive/283-m35-spark-a2r-controls-and-keyboard.md) 的成果对照。语言仓交付可编译、可运行的后端模块和明确签名，双应用整包引用 [UI-285](../../../../auto-ui/docs/plans/archive/285-m35-spark-a2r-api-and-app-builds.md) 的既有验证。

## 1. 目标

从两款应用原样源码复现失败，按真实调用链补齐标准库引用、参数和返回值。让 Explorer 的目录清单、预览和文件操作，Config 的偏好读写在隔离根上产生可观察结果。保留缺失、权限失败和符号链接保护。

## 2. 架构方案

沿用 AutoUI 合并后端 → auto-api-gen → auto-generation-core → ACE Rust Web 模块生成器 → 现有标准库及宿主适配层。只修改 auto-lang。先定位表达式、模块限定、运行时导出或调用方 ABI 中的首个偏差。UI 路由、Store、外部服务、终端引擎和产品代码由对应仓维护，禁止按产品名分支或注入空实现。

## 3. 技术栈

Spark AArch64 Linux、Rust、ace-a2x-rust、auto-generation-core、a2r-std、auto-host-runtime。依赖同组 auto-down，原样 UI 与产品仅作只读消费者。

## 4. 需求分析与背景调查

- 依据[模块总览](../../specs/overview.md)、[S5b](../../design/strategy/v06-m35-delivery-roadmap.md#s5b)、[Web 模块语义](../../specs/auto-a2r/ordinary-language-and-stdlib.md)、[运行时标准库](../../specs/a2r-std/project.md)与 [UI-282 报告](../../../../auto-ui/docs/reports/plan-282.md)。UI-282 两款 emit 均通过，Explorer 与 Config 的 check 各有 196、334 个错误。E0425、E0423 不能直接等同于缺少运行时函数。
- 取号前 auto-lang `05360e463`（含 [1410](1410-web-lib-list-terminal.md) 的列表与标量实现，取号时 Windows V-03 尚未签收，现已 718/718 并归档），auto-down `48cd962f`、auto-ui `a257c045`、Explorer `9324b65a`、auto-get `0b49579e`、Config `ffb8f9ba`。开工更新实测版本，核对 1410 回传是否触及同一文件，串行合入重叠差异。1410 的分平台授权只适用原案。
- [Explorer api.at](../../../../auto-explorer/src/back/api.at) 的 impl_list 对 `fs.read_dir` 要求 JSON 名单字符串，空串表示失败，随后按项读取大小和时间。另查 [downloads.at](../../../../auto-explorer/src/back/downloads.at)。[Config api.at](../../../../auto-os-config/auto/src/back/api.at) 使用 `Env.get`、`Env.local_data_dir`、`File.exists/read_text/write_text` 和类型化列表。已存在的 `dir_names` 返回 Vec，不能直接代替 read_dir。
- `crates/a2x-rust/src/web_lib.rs::emit_method_call` 已适配部分 File/file 调用。`crates/a2r-std/src/fs.rs` 有 read_text_range、exists、is_dir 等，`crates/auto-host-runtime/src/a2r_std.rs` 还包含 copy_recursive、remove_dir。须核最终工程实际指向的模块和整数宽度，优先复用现有实现。

**本案归档边界**　按用户 2026-12-21 的分工，Spark 在 Linux/ARM64 完成本案实现与实际验证。涉及 Aunix/ARM64 的应用验收由 Spark 的 OS-105 集中执行（KVM/QEMU），按清单和适用范围收件。Windows/x86-64 和 Aunix/x86-64 分别由 Win 端验收。四种结果按系统与架构分列。

本案在 §9 或正式报告中给出提交、工具与依赖锁、可复建输入、命令、逐项预期和实测、首败与剩余项。核 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 中的接收计划和键后，可独立复审、合入及归档，无需下游运行或回签。缺少本机必验证据、真实失败未处置或未通过复审仍阻断本案。下游失败阻断对应验收和签收，具名回交修复并按同版重测。

- **1413-W** → [1399 · W1](1399-m35-windows-language-aac-acceptance.md)、[1400 · W2](1400-m35-windows-native-abi-acceptance.md)。在 Windows/MSVC 按 1413 V-04 复跑四组及受影响增量，逐例核 66 个 MSVC、/STACK:268435456、32 个 Node 依赖、worker 空 stderr 与 HTTP 截止。W1 主测，W2 核工具、链接和 ABI 差异，保留首败与重放。

## 5. 详细设计

1. 追踪 `auto-ui/crates/auto-ui-tools/src/rust_ui.rs` 的 `merged_route_a_impl`、`generate_merged_api_client` 实际选路。对照 `crates/auto-generation-core/src/shared_generation.rs` 的 `transpile_back_module_to_rs_with_proofs`、`verify_web_stdlib_refs`、`qualify_a2r_std`、`post_process_db_rs` 以及 `emit_web_module`，核处理前后调用、引用证明与消费 crate 的路径。区分转译失败、缺导出、类型错误与 UI 未生成包装器。
2. 以当前 VM 合同和产品调用点逐一冻结必需签名。Explorer 核 canonical、parent、join、read_dir、is_dir、metadata、mtime、exists、read_text_range、create_dir、write、rename、copy_recursive、remove_dir、remove_dir_all、delete。Config 补核共享的 File 和 Env 实际入口。保持大小写、错误值、时间单位、路径及数字范围。权限失败、冲突和非法目标按既有语义返回。真实写操作只在隔离根中验证。
3. 只对解析为内建的接收者生成适配。遮蔽、同名导入仍走原语义。处理已证实属于后端的有类型 List、数值转文本、记录字段、JSON 和字符串借用，实参只求值一次。无匹配签名时保留明确诊断。保留 1410 的锁、作用域和所有权规则。若 UI 工具未走预期分支，用公共转译入口独立复现并交 UI-285 对齐。
4. 对照 UI-285 已归档结果核真实模块、调用签名和失败边界。路线图只更新已验范围。不得把非文件类服务、A2R 窗口或 Windows 验证计为通过。

### 规范增量

| delta_id | 动作 | 目标 | 行为变化与原因 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` | 在既有 Web 列表和标量规则上明确已核内建的解析、实参转换、遮蔽与拒绝语义，避免误发射裸标识符 | AC-01、02 |
| SD-02 | modify | `docs/specs/a2r-std/project.md` | 将文件和环境模块的已验可用子集、宿主复用、成功值与失败值列明，区分 JSON 名单和向量 | AC-02、03 |

## 6. 测试设计

执行记录见 §9。先核全机占用、依赖锁、工具与源码版本，保留冷编译、准备、发现、执行、清理、整命令耗时及每轮真实终态。

| 检查 | 输入、入口与判据 |
|---|---|
| V-01 | 在 `crates/auto-generation-core/tests/plan1413_app_backend.rs`（新建）用两个产品的最小同构源及同仓真实转译 API 分别发射、编译、执行。记录旧版第一个失败位置。用未知方法、错误参数个数、同名局部或导入、计数型参数、调用后再次读源列表作反控。核引用证明和实际输出，禁止字符串替换生成物 |
| V-02 | Explorer 隔离目录含空目录、中文与空格文件、大小写不同文件和超过预览上限的文本。解析目录 JSON 后按名称集合、大小、mtime 和实际文件对比。检查空目录与缺失目录可区分、路径拼接和分段读取。新建→重命名→复制→移动→删除逐步核磁盘，拒写、同名冲突、非空目录与符号链接删除守卫核返回及原目标内容不变。链接夹具仅限专属外部材料目录，严禁进入 worktree |
| V-03 | Config 以两套 `AUTOOS_UI_STATE_PATH` 和隔离的用户数据目录测试默认路径、写入、重新读取、损坏输入与拒写，核另一根未改变。用真实 List、Unicode、整数转文本和 JSON 记录核类型，不碰用户配置。以同版 UI 工具按 UI-285 §6 原样生成两款工程，验证所列后端调用可达并无本案诊断，其他首因具名移交。UI 未能触达时保留阻断并另交公共 API 实跑结果 |
| V-04 | 专树内 `cargo test --locked --offline -p auto-generation-core --test plan1413_app_backend` 和 `cargo test --locked --offline -p ace-a2x-rust --lib web_lib::tests`。冻结组以 `cargo t ace-a2x auto-generation-core a2r-std auto-host-runtime` 为起点，按真实修改补 auto-api-gen、auto-stdlib-assembly 等责任组，未触及的组说明理由。同一组集先 `--select-only`，再 `--prepare-only --debug-tools --out "$P/prep"`，成功后 `--run-prepared "$P/prep/prepared.json" --out "$P/verify"`。核逐例结果和子进程，保留原平台、性能、忽略条件，Windows/MSVC 专属项逐例映射 1413-W，Spark 记录排除依据，绝不充通过 |

本机保持完整组选择与原始分母。补齐 Node 或 A2TS_NODE 后重验 32 项，单列 tsready_02_worker_identity_daily_emit_and_run 空 stderr 和 plan727_execute_queued_deadline_bounded 超时。基线与修订版用同配置复现，处理失败并保留归因。仅生成文本断言不能代替 V-02、03 的生成工程运行和真实文件结果。

## 7. 验收标准

- AC-01 · work · V-01 复现并分清真实生产者、声明、导出与 UI 消费链，负控可区分错误实现。
- AC-02 · work · V-01、02 的后端代码原样编译执行，磁盘结果、类型和失败路径符合合同。
- AC-03 · work · V-03 的偏好持久化与隔离通过，双产品调用点逐项有结果，未达部分保持待验。
- AC-04 · review · 独立复核签名、作用域、路径保护、消费者和 SD-01、02，核 V-04 组选择与回归。
- AC-05 · merge · Spark 冻结影响组按平台规则通过并提交 1413-W 复现清单，核合入、规范、报告、批次、归档及清理。

## 8. 执行步骤

确认执行后用 `~/.codex/worktrees/lang-1413/auto-lang`、`codex/lang-1413`，同组真实检出依赖，UI 工具在同组只读源码的消费树构建。登记 `P=~/autostack/plan-artifacts/plan-1413/auto-lang`，外部工程与 target 分轮落 P。主检出仅记计划。

- [x] T-01 · work · 无前置，核 §4 源版本及 `shared_generation.rs` 真实分支，建立 V-01 首败和签名清单。AC-01。
- [x] T-02 · work · 接 T-01，补 `crates/a2r-std/src/{fs,env}.rs` 或已选宿主适配的缺项，验证 V-02、03 的原语结果。AC-02、03。
- [x] T-03 · work · 接 T-02，在 `web_lib.rs` 和必要的 `shared_generation.rs` 修正类型与引用并加入 V-01 正反例。AC-01、02。
- [x] T-04 · work · 按 r2 复核 V-01～04 的本机证据，补运行与首败处置，交 1413-W。AC-02、03。
- [x] T-05 · review · 接 T-04，按 r2 独立复审并更新 docs/reviews/plan-1413.md。AC-04。
- [x] T-06 · merge · 接 T-05，冻结验证，落实两项规范、`docs/reports/plan-1413.md`、归档引用、守卫和材料清理。AC-05。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · r1 · outcome: pass · 只完成规划，next: work，待确认后从 T-01 开始。未开树、未构建、未测试。UI-283 可独立开始，UI-285 最终验证须采用本案可追溯的实现提交。

2026-12-20 · stage: review · r1 · outcome: needs_fix · 独立复审（`558545bdf`）发现 F-01：`fs::copy_recursive` 仅检查子项符号链接，顶层 symlink `src` 被跟随。

2026-12-20 · stage: review · r2 · outcome: pass · `be4e28aa0` 修复 F-01（`symlink_metadata` 顶层拒绝 + 目录/文件顶层 symlink 单测，`a2r-std --lib -- plan1413` 3/3 pass, `0.00s`, build `1.73s`）。`SD-01`/`SD-02` 与 `docs/reviews/plan-1413.md` 已在 `17129f7e7dc2353a7689d7ccb01ecc750664f021` 快进合入 `master`。见 [plan-1413 报告](../../reports/plan-1413.md)。

2026-12-20 · stage: handoff · Windows V-04 待办（按 §6 V-04 及 PLAN-1410 先例，**保留本计划在 `docs/plans/` 未归档**）：Spark `verify-r2`（`558545bdf`, `59.26s`）实测 `auto-host-runtime` 142/142、`auto-generation-core` 60/61（1 个 Windows `/STACK:268435456`）、`a2r-std` 118/119（1 个既有 `plan727_execute_queued_deadline_bounded`）、`ace-a2x` 564/663（27 `ace-a2x-ts` + 6 `tsready_976` [其中 32/33 报缺 `node`/`A2TS_NODE`，1 例 `tsready_02_worker_identity_daily_emit_and_run` 空 stderr] + 66/66 精确匹配 PLAN-1410 Windows/MSVC 清单）。批次回归核对：`1413` 非 10 的倍数，Spark 未移动批次指针。非阻塞备注见报告。

**2026-12-20 · 排期核对**　[顺序 0 · Windows](../../design/strategy/v06-m3-m35-execution.md#windows)。Spark 已合入，Windows 在当前组合重跑 V-04 四组，核 Node、空 stderr、超时和 MSVC 首败。结果回传后核 T-06。 重排后当前语言仓实现 37bf31b75、修复 a11764938、规范 cd0a5c614、交接 6e8e90f6f。历史证据保留原提交。UI-285 已通过编译与离窗探针，不能抵扣本案冻结组。 本次仅更新分工，未新增实测或签收。

### Windows V-04 回执（2026-12-20，保留供 W1/W2 与 r2 对照）

- **基线与工具**：`auto-lang` `00145dec1bd931a6967ed85acac051074b3f1ae3` + Windows 测试适配提交 `7b9b206316a6097dba139978b382ebd065f72f06`（rebase 后为 `25b79285a9`），`auto-ui` `8d42e2d4df8be76a52d856baa752f114a26f38ed`，sibling `auto-down` `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。`Cargo.lock` SHA-256 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`。工具链：`rustc 1.98.0`、`cargo 1.98.0`、`cargo-nextest 0.9.138`、`node v25.2.1`、`python 3.14.2`、`A2PY_PYTHON=D:\autostack\.tools\a2py-py314-numpy\Scripts\python.exe`、`RUST_MIN_STACK=67108864`、`NEXTEST_TEST_THREADS=2`，已清除外置 `CARGO_TARGET_DIR`。
- **首轮定向检查（`00145dec1b`，`win-20261220-181512/targeted.log`）**：`auto-generation-core --test plan1413_app_backend` 5/5 PASS（`0.20s`, elapsed `156.765s`）、`ace-a2x-rust --lib web_lib::tests` 11/11 PASS（`0.08s`, elapsed `101.239s`）、`auto-generation-core --lib plan910_tests` 12/12 PASS（`0.10s`, elapsed `3.046s`）、`a2r-std --lib plan727_execute_queued_deadline_bounded` 1/1 PASS（`0.73s`, elapsed `1.149s`）；`a2r-std --lib -- plan1413` 1/2 FAIL（exit `101`, `18.408s`）：`fs::plan1413_fs_tests::v02_read_dir_dotfiles_unicode_case_and_missing_distinction` 在 `crates/a2r-std/src/fs.rs:549` 因 Windows NTFS 大小写不敏感导致 `case.txt` 覆盖 `Case.txt`，仅返回 `[".hidden", "Case.txt", "中文 文件.txt"]`。
- **Windows 测试适配提交（`7b9b206316a6097dba139978b382ebd065f72f06`，rebase 后 `25b79285a9`，仅改测试，`+46 / -0`）**：`crates/a2r-std/src/fs.rs` 将 `case.txt` 写入与断言限定于 `#[cfg(not(windows))]`，并在 `#[cfg(windows)]` 补写/断言 `lower.txt`（保留 `.hidden`、Unicode、`Case.txt` 及路径/元数据/空目录与缺失区分断言）；`crates/a2r-std/src/env.rs` 新增 `#[cfg(windows)]` `v03_local_data_dir_prefers_localappdata_then_appdata_fallback`（`ENV_LOCK` + `Drop` 守卫覆盖 `LOCALAPPDATA`、`APPDATA` 回退及双缺失空串）。重跑 `cargo test --locked --offline -p a2r-std --lib -- plan1413`：**3 passed / 0 failed**（`0.00s`, build `4.34s`, 0 warnings）。
- **冻结 4 组完整 V-04（`win-r02`）**：`source_state == prepared_source_state == 02be85cafe58339de0e04691e3244eacd46730cfe4c07a123f8426e54b75282e`。`--select-only` exit `0`（`2.684s`），离线工具构建 `auto-case` + `a2x-worker` exit `0`（`77.89s`），`--prepare-only --debug-tools` exit `0`（`371.311s`, `prepared_seconds` `370.821s`），`--run-prepared` exit `0`（`215.87s`, `wall_seconds` `214.950s`）。`gate_passed=true`，四组 `child_validation.valid=true`、`errors=0`、`not_run=0`。
  - `ace-a2x`：**718/718 PASS**（`inv=178.262s`, `exec_wall=167.998s`, `excluded=15` 原 `#[ignore]`, `native_unselected=11`；分包 `core=16`, `python=128`, `rust=192`, `store=1`, `ts=82`, `worker=299`；按裁定排除 Linux/WSL 专测）
  - `auto-generation-core`：**63/63 PASS**（`inv=2.659s`, `exec_wall=2.053s`）
  - `a2r-std`：**119/119 PASS**（`inv=31.241s`, `exec_wall=30.626s`）
  - `auto-host-runtime`：**143/143 PASS**（`inv=2.738s`, `exec_wall=2.416s`）
  - 合计：**1043/1043 PASS，0 失败**。
- **证据摘要哈希**：`prepared.json` SHA-256 `2d3d87cb408af48222cbc80e7e8c91f751962cac845d7e0282e2e084125df98c`；`results.json` SHA-256 `b277c0056be0a9ab425e94be96d9e62184aa907b9c4feb93d58ea3dc41b1ea36`；归档 `archive-0.tar.zst`（`228988272B`, `06f70f169dfd4e0771c583251feca8396ad9c6a390c0b964fd778704f5f4b81d`）、`archive-1.tar.zst`（`15859857B`, `d0c4cb5fade3a24cd3853ba0412caa512c51db2bdb633f88ed031923a129360a`）、`archive-2.tar.zst`（`16743531B`, `1d0cd46a1921086c6f8d61b8f9795f9b09c8553c851c5ada3eaeb2c57b099d54`）、`archive-3.tar.zst`（`7606988B`, `86a79aca06d2d93f837169094f613c9e4b40e5bf2da9f45980e76302eaaa168a`）。
- **Spark 交接项逐项清零**：PLAN-1410 66 项 Windows/MSVC 清单（SHA-256 `2f4f6260920dfee0229d7fc7ecdad21ab1a6259875ac78374aa90ef3eaed7d22`）**66/66 PASS**；`ace-a2x-ts` **82/82 PASS**；`tsready_976` **6/6 PASS**（含 `tsready_02_worker_identity_daily_emit_and_run` `ok` `7.612s`）；`generated_build::plan910_tests::context_uses_managed_stack_flag_and_respects_user_override` `ok`（`0.065s`）；`http::client::tests::plan727_execute_queued_deadline_bounded` `ok`（`0.738s`）；`plan1413_*` **8/8 PASS**（`a2r-std` 3 + `plan1413_app_backend` 5）；`web_lib::tests` **11/11 PASS**。
- **清理记录**：`plan-1413-win`（`7b9b206316`）已于 2026-12-20 合入；批次回归核对 `1413` 非 10 的倍数，指针未动；`wt-guard.ps1` 检查 `D:/autostack/.wt/lang-1413/{auto-lang,auto-down}` 均为 `clean` 后移除双工作树、分支 `plan-1413-win` 与组目录；无 reparse point 且无未闭持有，已删除 `D:/autostack/plan-artifacts/plan-1413`（`64` 文件，`271628319` 字节）。按 2026-12-21 r2 修订，本案保留在 `docs/plans/` 未归档，由 Spark 补本机证据与复审；上述 Windows V-04 结果交 W1/W2 作为 `1413-W` 对照。

### 2026-12-21 · stage: new · PLAN-1413 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-04）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `3de1804684f5a4c43dbf543b39cda061f25aa80a2beea315b3b6a58b1b781744`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

r1 已合入，原 T-04、05 已勾选，reviewed 5/6。验收边界变化，T-04、05 重新开放，executing 3/6。保留 r1 工作和证据，按实际差额补验并重新独立复审。T-06 取消等待 Windows 回传。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

### 2026-12-21 · stage: work · PLAN-1413 r2 · T-04 · outcome: **pass（Spark 4/6，转 T-05 独立复审）**

- **基线与状态**：`auto-lang` `master` `64d8cb67b075cb362bf303292ad1db075f9499bb`；V-04 四组经 `python3 -B scripts/fixed-tests.py` 运行（本机 `cargo t` 别名指向不存在的 `/home/zpm/github/auto-lang/scripts/fixed-tests.py`），`source_state == prepared_source_state == d73cb6cc91f0c6bd3c7d047242317eec77d372ba97ef86d929d2db2c8a79b25b`，prep `98.503s`，wall `61.168s`，四组 `child_validation.valid == true`。
- **定向测试（19/19 PASS）**：
  - `auto-generation-core --test plan1413_app_backend`：**5/5 PASS**（`0.20s`，build `37.07s`）
  - `ace-a2x-rust --lib web_lib::tests`：**11/11 PASS**（`0.11s`，build `31.88s`）
  - `a2r-std --lib -- plan1413`：**3/3 PASS**（`0.00s`，build `6.63s`）
- **V-04 四组并集（启用 `A2TS_NODE=/usr/lib/chatgpt/resources/node` v24.24.0）**：
  - **TS / `tsready` 通道：88/88 PASS（0 失败）**（`82` `ace-a2x-ts` + `6` `tsready_976`；r1 的 33 项失败全部清除），含 `ace-a2x-worker::conformance$tsready_976::tsready_02_worker_identity_daily_emit_and_run` **PASS（`13.487s`）**。
  - `auto-host-runtime`：**142/142 PASS**（`0.618s`）。
  - `auto-generation-core`：**60/61 PASS**（`1.308s`）；唯一失败 `plan910_tests::context_uses_managed_stack_flag_and_respects_user_override`（Windows `/STACK:268435456` 断言，已于 Windows `1413-W` 通过）。
  - `a2r-std`：**118/119 PASS**（`6.473s`）；唯一失败 `http::client::tests::plan727_execute_queued_deadline_bounded`（未改动 `client.rs` 既有项，单跑 `0.75s` 复现 `Err(Transport(...))` vs `Err(Timeout)`，已于 Windows `1413-W` 通过 `0.738s`）。
  - `ace-a2x`：**593/663 PASS**（`51.722s`，15 忽略），70 失败分属：
    - `ace-a2x-worker`：**66 项** = **65 项** PLAN-1410 Windows/MSVC 专属清单 + **1 项** `conformance$scalar_semantics::depth_budget_named_rejection`（`1.248s`，未设 `RUST_MIN_STACK=67108864` 栈溢出）。
    - `ace-a2x-python`：**2 项**（`plan1348_arrays_a2py`）因未设 `A2PY_PYTHON` 默认查找 `python` 缺失；补 `A2PY_PYTHON=/usr/bin/python3` 单跑 **3/3 PASS（`0.10s`）**。
    - `ace-a2x-rust`：**2 项**（均非本案引入，已在 Windows `ace-a2x-rust` 192/192 通过）：① `a2r_l1_stdlib_and_c_provider_1245$a2r_platform_rt_157_ops_compile_and_execute_via_rustc`（`0.735s`，PLAN-1410 #66，硬编码 Windows 命名管道 `\\.\pipe\...` 与 `kernel32.dll`）；② `plan1115_t01_pilots$p11_depth_budget_named_rejection`（`1.263s`，500 层嵌套表达式在 Linux debug 默认栈/`16 MiB` 下溢出；PLAN-1410 基线与 Windows 使用 `RUST_MIN_STACK=67108864`）。
    - 核对 PLAN-1410 66 项 Windows/MSVC 清单（`2f4f6260920dfee0229d7fc7ecdad21ab1a6259875ac78374aa90ef3eaed7d22`）：**缺项 0**（65 `worker` + 1 `rust` = 66/66），多出 4 项均为环境参数（2 `A2PY_PYTHON` + 2 `depth_budget_named_rejection` 未设 `64 MiB` 栈）。
- **真实生成工程消费证据（V-02/V-03）**：[Explorer-009 交付报告](../../../../auto-explorer/docs/reports/plan-009.md)（`auto-explorer@b88dcdd`，ELF `d0bbd61b…`，14 项文件操作 + 真实下载服务 + RQ 窗通过）与 [Config-018 交付报告](../../../../auto-os-config/docs/reports/plan-018.md)（`auto-os-config@d5523a6`，ELF `9ce3b1a0…`，5 模式 + V-04 PTY 通过）。
- **`1413-W` 交接核对**：Windows V-04（1043/1043 PASS，`7b9b206316` / `25b79285a9`）及 W1（`1399`）/ W2（`1400`）已闭环归档，按 r2 分工本案独立推进 T-05/T-06。

### 2026-12-21 · stage: review/merge · PLAN-1413 r2 · T-05/T-06 · outcome: **archived（6/6）**

- 独立只读复审子代理（`28cdfa52-650b-498a-a405-1118aecb292e`）复核 `reviewed_commit: 35630ccebbb3f2fecf74ad94d0728c7610804ee6`，**`verdict: pass`**（零代码缺陷；F-02/F-03/F-04 低级文档记账更正已于本提交完成），详见 [docs/reviews/plan-1413.md](../../../reviews/plan-1413.md)。
- `SD-01`（`ordinary-language-and-stdlib.md` L129–140）与 `SD-02`（`a2r-std/project.md` L145–161）已核实准确在位；交付报告已刷新至 [docs/reports/plan-1413.md](../../../reports/plan-1413.md)；本计划已归档至 `docs/plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md` 并修正相对链接；`1413` 非 10 的倍数，批次指针未动。

## 10. 待澄清事项

T-01 由语言仓负责人核分支、符号归属和被前置错误遮蔽的实际签名。涉及新文件权限协议、服务提供者或终端 ABI 的需求超出本案时保留具名阻断，交归属仓确认，不凭空定义语义。
