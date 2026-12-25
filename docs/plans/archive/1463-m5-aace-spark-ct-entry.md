---
plan_id: PLAN-1463
status: archived
completion_kind: delivered
feature_name: "M5 · Spark Auto 编译时执行入口与桥接域核验"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1406, PLAN-1441, PLAN-1449, PLAN-1454]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1463] M5 · Spark Auto 编译时执行入口与桥接域核验

## 0. 变更摘要

**P0 · archived（delivered）· 7/7（代码/规范/复审/报告已落地 `master@c2c3f9a30f`，守卫清理完成）。** 用 Spark 原生 ELF 从 Auto `invoke_ct` 进入真实桥，实证 C4 与合流主线上均因 `invoke.at:86` 硬编码 Windows 三元组触发 `bridge.domains`（`CtResult.status=1`）；T-05 经 `#in sys is current` 静态绑定本机域模块，保留 Windows 合同，全套 V-01～04 及双模式 Gen1 / 固定组通过，独立终审 `pass` 并快进主线，专树与材料已按守卫清零。

## 1. 目标

把 1441 留下的 CT 调用关系验证到实际进程、帧和类型值。区分入口未到达、传输失败、域拒绝、MIR 身份错误和合法执行。交 1460 可复查的调用依据与 M6 保留的 Rust 服务清单。

## 2. 架构方案

同一合法 ABC、输入身份与时间预算分两路。参照路显式提交 `Domains::spark(Mode::CompileTime)`，被测路让原 Auto 入口自己构造元数据。两路分别启动真正的 `ace-aac-bridge --exchange`。独立校验响应与已知标量值，禁止在驱动中替换生产请求或把 Rust 直调当成入口通过。

## 3. 技术栈

仅在 Spark Linux ARM64 工作。合流前从 1454 签收的 C4（`a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`）显式建 `plan-1463-dev`，专树 `~/.codex/worktrees/lang-1463/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1463`，真实同级检出，禁止链接。单独使用 target、工件与可写缓存。主检出只记账、接收与跑规定批次。重构建与 1455 错峰。RACE 保持产品默认，AACE 显式启用。Windows、Aunix 验收及替换归 M8.5。

## 4. 需求分析与背景调查

[规范入口](../../specs/overview.md) · [服务边界](../../specs/auto-ac/aac-service-boundary.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m5-third) · [M5 第三批](../../design/strategy/v06-m5-delivery-roadmap.md#third) · [1454 C4](../../reports/plan-1454.md) · [1455 生效条件](../../design/strategy/v06-m4-delivery-roadmap.md#mainline)

- C4 `aac/host/cte-entry/invoke.at` 的 `invoke_ct` 在 build、host、target 三处写入 `x86_64-pc-windows-msvc`。`crates/aac-bridge/src/{protocol,execution}.rs` 在 Spark 核本机 AArch64 三域及 `av-value/1`、`hosted-av`。静态差异尚未证明真实故障。
- `crates/aac-bridge/tests/spark_hosted.rs` 两例在 Rust 侧制备请求，Auto 调 `app.client.exchange`。保留原例。`support::fixture(false)` 的身份不能直接代替入口指定的 `app.main` 和 `auto.mir.av-data/1`。先对齐这些字段再测域。
- `tests/aac-gen1/src/lib.rs` 嵌入 `invoke.at`。若有改动必须核 [1449](../../reports/plan-1449.md) 两种 Gen1 和缓存失效。1457～1459 持有装配、会话和 SDK。1464 仅验语义模块。与 [1460](../1460-m5-aace-implementation-selection.md) 只交换实际路径、证据和未判原因，互不代签。

## 5. 详细设计

1. 新增 `crates/aac-bridge/tests/m5_spark_ct_entry.rs` 和同名子目录下的独立 Auto 驱动。复用公开装配能力，`sys_product_backend → build_stdlib_ac_linux_for_target → run_aarch64_elf`。真实 `invoke_ct → exchange → spawn5`，核 ELF 架构、工具身份、请求及响应关联。不得改共用支持、生产源码、门禁、锁或配置来获得首测绿灯。
2. 用 `MirModule::new_data`、`OwnerScope` 和 `MIR_DATA_SCHEMA` 建无能力、无全局初始化的合法标量模块。预先解码、校验并独立执行，固定期望。保存实际帧或可复验的摘要、类型、失败码和文件清理结果。若需观测帧，用测试侧透明转交，另跑原工具直连，不能改写内容。
3. 按单变量分别破坏域、ABI、身份、期限和请求关联。参照路不绿先定位夹具。仅在其它字段一致且实际返回 `bridge.domains` 时归因于域。若未进入桥，保留阻塞点和最小重现。
4. **合流门。** 提前只做 T-01～03，记录 C4、工作提交 W、路径、首败和未验项，留树并保持 `executing`。不把实现、工件或结论带入 1455 的任一父或候选。若 1455 在此期间生效，按实际进度交接。须等两父合流点 M 快进、落地复核且登记生效。确认 M 未撤销且为最新已验主线 H 的祖先，核 `C4..W`、`C4..H`，在原树合入 H 得 N，独立核 `H..N` 仅本案变更。在合流后才开工的直接从 H 建树，在 T-04 核 C4 差额与实际工作提交。工具、依赖及受影响结果在新树重验。回退或结论未定时保留原证据，暂停迁移、采用与合入，不双写。
5. T-05 仅在迁移后仍证实域缺陷时，修改 `invoke.at` 的本机域构造及必要的直接装配点。由可信宿主配置区分平台并复用已有域定义，保留 Windows 原合同。不得将三域全局改为 Linux、放宽桥校验、允许任意调用者注入或失败重试换轨。其它根因单列交归属方，待闭合复验。未复现则保留回归及原因，无依据不改生产实现。

### 规范增量

SD-01 · [aac-service-boundary.md](../../specs/auto-ac/aac-service-boundary.md) · AC-02～05。现有说明覆盖桥侧准入。若修复生效，补 Auto 入口选择本机 CT 域的可信来源、拒绝条件与真实验证范围。若仅固化测试且既有合同不变，复审注明无增量并清空对应元数据。M6 另行负责服务替代。

## 6. 测试设计

均待执行。按 1406 在本树制备集合库和 GNU 链接器，显式设置 `AUTO_PLAN_ARTIFACTS`、`ACE_LINUX_ELF_LINKER`、`ACE_AAC_COLLECTIONS_LIB`。核路径、版本和摘要。固定组未包含独立 Spark ELF 测试，两种入口都跑。

```bash
cargo test --offline --locked -p ace-aac-bridge --test spark_hosted --test m5_spark_ct_entry -- --test-threads=1
cargo t ace-aac-bridge
```

| 用例 | 独立判据与结果 | 验收 |
|---|---|---|
| V-01 | 原两例、合法 ABC 离线执行和正确三域的参照路均返回已知值。故意清空 owner 或错配 schema 触发身份拒绝，区分 `bridge.mir-identity` 与域错误 | AC-01 |
| V-02 | 未改入口的 ELF 真调用。核 `CtResult`、关联摘要、值类型和值。桥拒绝时分辨 `status=1` 的失败帧与传输错误。提前首败保留，最终须正确返回且无残留 | AC-02 |
| V-03 | 分别改一域、ABI、响应关联及返回类型，必须拒绝。过期和大于 10000 ms、含非法字符的 64 字符 pin、非法预期值在相应层失败。预置文件冲突不覆盖也不误删，正常和失败均核自建文件清理。按原例核 `MN-COLL` 存活、无效及元数据计数归零，分配非零且与释放数相等 | AC-03 |
| V-04 | 迁移后用新工具重放 V-01～03。若改入口或其嵌入点，独立重建 `debug`、`release` Gen1，核旧缓存拒用，按 1449 制备 `AAC1053_GEN1_DIR`，补 `cargo t ace-aac-gen1 ace-aac-bridge` 和受影响的 C4 实际用例。实际编译后端与 ACE 实现分别登记 | AC-04 |

## 7. 验收标准

- AC-01 · work · 参照和输入独立成立，未偷换身份或跳过原例。
- AC-02 · work · 真实入口可复建并返回已知类型值。仅凭静态检查、进程成功或直调结果不得通过。
- AC-03 · work · 错域与错身份可区分，超时、关联与文件负控有效，无放宽默认。
- AC-04 · work · 在已生效主线上重验，登记改或不改的依据及嵌入消费者结果。
- AC-05 · review · 独立重放两路、最小首败及拒绝，核差额、SD-01 和未验项。
- AC-06 · merge · 受审结果仅回主线，交 1460 和 M6 调用证据、限制与回退依据。

## 8. 执行步骤

跟踪器与 §9 逐任务记录基面、提交、命令、输入、首败与复验、执行与排除数、准备与运行用时、未验范围。复审查遗漏、延后、绕行、格式与告警。按最终受审提交核固定组与消费者并集，按 `covered_commit` 核到期批次，`cargo t all` 仅在规定窗口于主检出单实例运行。

- [x] T-01 · work · 冻结输入，建立原例与参照值。V-01，AC-01。
- [x] T-02 · work · 接 T-01，新增独立真实入口探针，记录实际结果。V-02，AC-02 初测。
- [x] T-03 · work · 接 T-02，完成单变量反例，保留 W 和待复验清单。V-03，AC-03 初测。
- [x] T-04 · work · 接 T-03 和 1455 生效，按 §5 迁移并复现。V-01～03，AC-01～03。
- [x] T-05 · work · 接 T-04，按归因做最小修复或保留纯回归，完成全套复验。V-01～04，AC-01～04。
- [x] T-06 · review · 接 T-05，独立复审，新增 `docs/reviews/plan-1463.md`。AC-05。
- [x] T-07 · merge · 接 T-06 通过，核主线差额和冻结验证，仅合回 `master`。按审定结果沉淀规范，新增 `docs/reports/plan-1463.md`，回填路线，归档并按守卫清理。AC-06。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1463 r1 · outcome: pass · next: work / T-01。用户批准 M5 第三批四案。依据 `master@73837dd000` 上的 Design 78、M5 §2～3、1454 r3 报告与 C4 源码，Spark 取号 `68335d28d1`。仅立案，未执行实施与验收测试。

2026-12-25 · stage: work · PLAN-1463 r1 · outcome: pass（T-01～T-05 / AC-01～AC-04 完成）· next: review / T-06（独立复审）。

- **专树、基面与提交链**：`~/.codex/worktrees/lang-1463/auto-lang`，分支 `plan-1463-dev`，材料 `P=~/autostack/plan-artifacts/plan-1463`（已登记 `.retention/policy.json`，0 符号链接，无共享锁变更）。起点 `C4=a62544e3e83b3881a8a265ec37bd3101fc8ea1fb` → T-01～03 隔离探针提交 `W=5961a0062f210ff947700a6f9e639b475fea83d2`（仅新增 `crates/aac-bridge/tests/m5_spark_ct_entry.rs` + `driver.at`，0 生产改动）→ 等待 1455 落地复核并登记生效（`M=67eb8bdc2defc925d49ea54789cf313f9e0f42ef` 未撤销且为 `H=b591c02edf4b769eba807f322f41cfb87e717759` 祖先，`C4..H` 在 `aac/`、`crates/aac-bridge/`、`tests/aac-gen1/` 零改动、`Cargo.lock` +2 行）→ T-04 合并 `H` 得 `N=258d6ca73a9b44f06a90eadac21178972b40f3fe`（`H..N` 严格仅本案两文件）→ T-05 最小修复提交 `c806f37a84fcc374940700a02ff4c1d88a4dc1e2`（7 文件 `+1724/-1`：`aac/host/cte-entry/{ct_domains_win.at,ct_domains_lnx.at,invoke.at}`、`tests/aac-gen1/src/lib.rs`、`tests/aac-syntax/src/native.rs`、`crates/aac-bridge/tests/m5_spark_ct_entry{.rs,/driver.at}`）→ SD-01 规范提交 `6b8ab5f33e6b300ef4956484bb92f93552daa501`（仅 `docs/specs/auto-ac/aac-service-boundary.md`）。`aace-module-dependencies.py --check` PASS（84 包、6 根、37 调用点、0 违例）；`rustfmt --check`（新增 Rust 文件）与 `git diff --check` 干净，新增文件 0 告警。
- **工具链与输入身份**：Spark Linux ARM64（`aarch64-unknown-linux-gnu`），`rustc 1.100.1 (20ddd0171)`，LLD 23.1.5（`$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld`），`libace_collections_runtime.a`（`runtime-dev`，`1.152s` / 迁移后 `0.104s`），`ace-aac-bridge`（N/T-05 BLAKE3 `f630a971e7b78359…`，ELF64 LE `EM_AARCH64=183`）。冻结标量模块 `MirModule::new_data`（`owner="app.main"`、`mir_schema="auto.mir.av-data/1"`、`19 + 23 = 42`，无能力/无全局/无初始化器，ABC BLAKE3 `9f1be6fe86a90501…`，离线 `decode_abc → verify_abc → execute` 独立期望 `I32(42)`）。
- **T-01～T-04 首败与归因（真实保留）**：
  - `W`（C4）上 `spark_hosted` 2/2 PASS（2.66s）、`ace-aac-bridge` 固定组 11/11 PASS（准备 3.892s、驱动 1.172s）；`m5_spark_ct_entry` 5/7 通过、2 项如实首败：`v02_real_invoke_ct_entry_end_to_end`（1.796s）实测进入真实 `ace-aac-bridge --exchange`，`owner/mir_schema/inputs/abc/id/request_hash` 全与参照路一致，但 `AQ01.domains = x86_64-pc-windows-msvc` 致桥返回 `CtResult.status=1` 与 `AR01 Outcome::Failure(Admission, "bridge.domains")`；`v03_invoke_ct_return_type_mismatch_refused`（1.455s）同因 `bridge.domains` 返回 `status=1` 未达 `-6`。
  - 迁移 `N`（`258d6ca73a`）重放完全复现同首败（5/7 通过，同两例分别 1.764s / 1.430s 报 `bridge.domains`）。另记录夹具初期首败：`driver.at` 初版直接用长路径 `argv` 触发 `sysplat_lnx::pf_args` 64 字节扫描限制（改为相对路径 `c.txt` 配置文件消除）；`spark_gen1` 跨模式用例要求同父目录 `debug/`、`release/` 命名（按 1449 同父目录复跑后全过）；`m4::checked_events` 误滤 `--test conformance` 致 0 例（改用 `--features portable-frontend --test portable_frontend` 后两模式各 12/12 PASS）。
- **T-05 最小修复与 Gen1 双模式 / 缓存失效（`c806f37a84`）**：
  - 方案：`invoke.at` 经 `#in sys is current` 按可信宿主 `TargetOs` 静态选择 `ct_domains_win.at`（原 Windows 合同）或 `ct_domains_lnx.at`（Spark ARM64 合同）；Macos 或缺对应模块在装配/编译期 fail-closed；不放宽桥校验、不开放调用方注入、不换轨。
  - Gen1 缓存失效与双模式重验（dev/debug `prepare-gen1`，同 `--cache-dir $P/gen1-cache`）：
    - 修复前 `gen1-pre-debug`：`mode=debug`、`compile_path=direct-ac`、`codegen_backend=cranelift`、`implementation=independent-m5-ace-impl`、`cache_hit=false`、`key=eb1e4c4727b8d3e4…`（95.781s）。
    - 修复后 `gen1-post-debug`（同缓存根）：`cache_hit=false`、新键 `36705505de86ac06… != eb1e4c47…`（旧缓存拒用，92.817s）；二次 `gen1-post-debug-hit` 命中新键 `cache_hit=true`（2.017s）。
    - 修复后 `gen1-post-release`（同缓存根）：`mode=release`、`compile_path=a2r`、`codegen_backend=rustc-llvm`、`implementation=independent-m5-ace-impl`、`cache_hit=false`、`key=b5ae66d59211a248…`（111.530s）。

| 测试模块 / 实际范围（`c806f37a84`） | 执行 / 排除与结果 | 准备 / 构建 | 测试执行 | 墙钟合计 |
|---|---|---:|---:|---:|
| `spark_hosted` + `m5_spark_ct_entry`（`--test-threads=1`） | 2+8=10 执行 / 0 排除 / PASS | 已预制（`runtime-dev` 0.104s；测试重编 2.90s） | 2.62s + 14.28s | 17.0s（含重编 20.438s） |
| `spark_gen1` + `spec_param_hir` + `m4::checked_events`（Gen1 `debug` / `direct-ac`+`cranelift`） | 5 + 4 + 12 = 21 执行 / 0 排除 / PASS | 见上 Gen1 debug | 32.68s + 12.44s + 31.22s | 76.34s（不含构建） |
| `spark_gen1` + `spec_param_hir` + `m4::checked_events`（Gen1 `release` / `a2r`+`rustc-llvm`） | 5 + 4 + 12 = 21 执行 / 0 排除 / PASS | 见上 Gen1 release | 24.50s + 0.65s + 0.82s | 25.97s（不含构建） |
| 固定组 `ace-aac-gen1 ace-aac-bridge`（`--prepare-only --debug-tools` + `--run-prepared`，Gen1 `release`） | gen1 53 执行 / 13 既有 ignored；bridge 11 执行 / 0 排除；`gate_passed=true`（`source_state == prepared_source_state == a9106871…`） | 11.830s（驱动内 11.692s） | gen1 5.069s + bridge 1.082s（驱动 6.185s） | 6.564s（运行） |

| 新增用例 ID（`m5_spark_ct_entry.rs`，dev/test profile，均 ≤10.000s） | 验证行为与独立判据 | 实测秒 | ≤10s 门 |
|---|---|---:|---|
| `v01_reference_ct_and_mir_identity_distinction` | 离线 AV=42、直连/透明观测参照路=42、空 owner / 错 schema → `bridge.mir-identity`、清文件与 `MN-COLL` 归零 | 2.178 | PASS |
| `v02_real_invoke_ct_entry_end_to_end` | 真实 `invoke_ct` 直连+透明观测均 `ct_status=0`、Spark 三域、`Value::I32(42)`、`int`/`i32` 别名、帧关联与清理 | 1.742 | PASS |
| `v02_distinguishes_bridge_failure_frame_from_transport_error` | 坏 ABC → `status=1`（`abc.decode.truncated` 非 `bridge.domains`），缺工具 `127`、exit-5 工具 `5`（空帧） | 1.724 | PASS |
| `v03_single_variable_domain_and_abi_refusals` | 单改 `build`/`host`/`target`/`abi`/`execution` 5/5 拒于 `bridge.domains`、清理与 `MN-COLL` | 2.187 | PASS |
| `v03_response_correlation_and_reference_type_refusals` | 篡改重签 `id`/`request_hash`、坏校验和均 `-4`；参照路 `bool` 进 `ct_i32` 拒于 `-6` | 1.942 | PASS |
| `v03_invoke_ct_return_type_mismatch_refused` | 真实 `invoke_ct` 请求 `expected="bool"` 对 `i32(42)` 拒于 `-6` 且空帧 | 1.435 | PASS |
| `v03_invoke_ct_local_guards_and_file_collision_controls` | 期限 `0`/`-50`/`10050`→`-3`、非法 64 字符 pin/错长/非法 expected→`-6`、预置文件冲突→`-2` 保原字节不误删、直连桥冲突退出 2（12/12） | 1.876 | PASS |
| `v04_target_os_selection_preserves_windows_and_selects_spark` | 真实 `TargetOs::Windows` 仅绑 `ct_domains_win`、`TargetOs::Linux` 仅绑 `ct_domains_lnx`、`TargetOs::Macos` 编译期 fail-closed、JSON 对齐 `Domains::{windows,spark}` | 0.890 | PASS |

- **占用与错峰记录**：T-05 统一验证前检全机进程，避让 `lang-1464` 的 `m4-project-check` 与 `portable_frontend` 两次共等待 40s 后确认空闲启动。
- **未验与交接边界**：Windows 实机执行、Aunix 与正式替换归 M8.5；本案不修改产品默认 RACE；`ace-aac-bridge` 与 AV CT 执行器作为 M6 保留的受限 Rust 本地服务，实际调用证据交 1460 与 M6。T-06（独立终审与 `docs/reviews/plan-1463.md`）和 T-07（合回 `master`、报告、路线与守卫清理）待其负责人执行。

2026-12-25 · stage: review · PLAN-1463 r1 · review_scope: final · outcome: pass · next: merge / T-07。独立子代理上下文（`b5382591-3289-4ad8-9084-6c9a8125f633`）在专树 `~/.codex/worktrees/lang-1463/auto-lang`（`plan-1463-dev`）核定 `reviewed_commit=c806f37a84fcc374940700a02ff4c1d88a4dc1e2`、SD-01 仅文档提交 `6b8ab5f33e6b300ef4956484bb92f93552daa501`、仅文档复审提交 `29be7963fcbaf1d5a61f1d7e45307c842c3f48b0`（[正式复审](../../reviews/plan-1463.md)）。AC-01～AC-05 全过、0 阻塞发现（2 条非阻塞 `info`：F-01 注释措辞、F-02 `prepare-gen1` 缓存失效因 `prepare-gen1` 二进制摘要变化及两套目录键具名）；独立重放 `spark_hosted` 2/2 + `m5_spark_ct_entry` 8/8（17.049s，新增 8 例 0.906s–2.168s 全 ≤10.000s）、`ace-aac-bridge --lib --test conformance` 11/11（0.879s）、`spec_param_hir`（Gen1 release）4/4（0.849s）、`aace-module-dependencies.py --check` PASS。冻结文档增量：`SD-01`（`docs/specs/auto-ac/aac-service-boundary.md`），`supersedes_spec_components=[docs/specs/auto-ac/aac-service-boundary.md]`，`new_spec_components=[]`，`touched_goals=[]`。待 T-07 合回 `master`、冻结验证、报告、路线与守卫清理。

2026-12-25 · stage: merge · PLAN-1463 r1 · checkpoints: `prepared` / `landed` / `canonical_verified` / `archived`（待 `cleaned`）· outcome: in_progress · next: guarded cleanup。
- 变基至 `master@707890c7c4` 得 `c2c3f9a30f2253c3bf16f3a9fa8019eff87a3230`（`git range-diff` 4/4 `=`：`5961a0062f=44f79bbf5a`、`c806f37a84=cabab1e7ef`、`6b8ab5f33e=925842ba14`、`29be7963fc=c2c3f9a30f`；代码/测试/规范/复审树 0 字节差异）。
- 在最终变基提交 `c2c3f9a30f` 空载复跑冻结并集 `ace-aac-gen1`（53 执行/13 既有 ignored，5.063s）+ `ace-aac-bridge`（11 执行/0 排除，1.170s），准备 8.356s、运行 6.635s（驱动 6.266s），`gate_passed=true`、`source_state == prepared_source_state == 1f6676dc8ae5fee9…`；重放 `spark_hosted` 2/2（2.72s）+ `m5_spark_ct_entry` 8/8（14.11s），墙钟 19.668s 全过。
- 严格 `git merge --ff-only` 落地 `master@c2c3f9a30f`。规范与关键文件 SHA-256：`aac-service-boundary.md` `e20abfee2f3f28af…`、`docs/reviews/plan-1463.md` `3834b2081191429e…`、`invoke.at` `272e5f6290797891…`、`ct_domains_win.at` `203b32b1425a0e1a…`、`ct_domains_lnx.at` `0953c5971953f71d…`。已发布 [交付报告](../../reports/plan-1463.md)、更新 M5 路线与 Design 78 并归档本计划（`5545fb52c1`）。批量回归核查：`1463` 非 10 的倍数且 M5 未签收，不触发 `cargo t all`。

2026-12-25 · stage: merge · PLAN-1463 r1 · checkpoint: `cleaned` · outcome: pass（7/7 全部完成）。
- 守卫预检：`scripts/check-junctions.sh` clean、全深度 `find -type l` 专树组 0 / 材料目录 0、`/proc` 活动进程引用 0、工作树干净且 `c2c3f9a30f` 为 `master` 祖先。
- 已移除：`~/.codex/worktrees/lang-1463/auto-lang`（31,927 文件 / 11,167,363,078 B，2.005s）、已合分支 `plan-1463-dev`（0.005s）、空组目录 `~/.codex/worktrees/lang-1463`、`~/autostack/plan-artifacts/plan-1463`（34,679 文件 / 1,645,018,087 B，0.650s）；无其他散落输出目录。`.retention/policy.json` 已更新为 `deleted`，`holds: []`。

## 10. 待澄清事项

无立案阻塞。T-03 由桥接维护方判定首败层次。涉及公共域协议或超出本案范围的生产改动时，先提交独立变更建议，不以跳过、替身或扩大权限结案。
