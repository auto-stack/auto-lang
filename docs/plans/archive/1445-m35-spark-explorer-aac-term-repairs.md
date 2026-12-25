---
plan_id: PLAN-1445
status: archived
feature_name: M3.5 · Spark 首发修复与 AAC 基线校正
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 1
supersedes_spec_components:
  - auto-explorer/docs/specs/spark-file-operations.md
  - auto-term/docs/specs/app-unified-entry.md
  - auto-ui/docs/specs/runtime/linux-a2r-app-package.md
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-av, auto-ui/runtime, auto-explorer/files, auto-term]
current_step: 8
total_steps: 8
---

# [PLAN-1445] M3.5 · Spark 首发修复与 AAC 基线校正

## 0. 变更摘要

用户于 2026-12-23 指定将 Explorer、AAC 和 AutoTerm 三项修复合为一案。由 auto-lang 统筹，按各仓归属交付可复验版本。本轮仅授权规划。未启动开发、测试、推送或平台操作。

## 1. 目标

在 Spark Linux/ARM64 闭合三个有明确反例的缺口。让 AV 和 A2R 的 Explorer 真窗能可靠地请求打开文件，恢复 AAC 1044 的来源校验，确保终端按指定目录启动且仅加载与产品候选匹配的核心库。交付各仓的采用提交、影响面、拒绝和恢复证据，供 [OS-112](../../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 复验与 [1420](../1420-m35-joint-milestone-signoff.md) 签收。

## 2. 架构方案

| 工作 | 主改面与协作 | 结果如何使用 |
|---|---|---|
| Explorer | auto-explorer 的选择与打开逻辑，auto-ui 的 AV 宿主与输入分发，必要时由 auto-lang 补受限宿主接口 | 验证器按应用、后端、窗型、动作独立判定。交 Linux 第 64、66、70 行及第 68 行回归 |
| AAC | auto-lang 的 AAC 1044 合同、路线图依据与固定测试组 | 交 1420 批量回归负责人，保留 1419 首败和原 M3 签收版本 |
| AutoTerm | auto-term 解析目录、选择和加载库，auto-ui 制包与启动，核 Config 共享库消费者 | 锁定实际加载文件和配套版本，交 OS-112 在两个 ARM64 环境复验 |

三线共享一份候选清单、一次独立终审、一套跨仓交接。产品路径和 Linux 定向验证在本案完成。全矩阵与来宾实跑归 OS-112。Win 在 1420 接收 Windows 与 Aunix/x86-64 的影响清单，Spark 可在本地完成本案归档。

## 3. 技术栈

AutoLang/ACE、AV、A2R rust-ui、Rust、Cargo 固定组、Python 3、私有 Xvfb、RQ 宿主、XDG 文件关联、ELF 动态库与 PTY。产品线以 auto-lang、auto-ui 的 `master` 及独立应用仓 `main` 为准，避开 `aace-dev` 和 `spark-desktop-parity`。

## 4. 需求分析与背景调查

依据 [Design 83 §1、§2](../../design/83-spark-native-linux-and-arm64.md)、[M3 有条件签收](../../reports/plan-1419.md)、[M3.5 S5b](../../design/strategy/v06-m35-delivery-roadmap.md#s5b)、[联合排期](../../design/strategy/v06-m3-m35-execution.md#spark)与[规范总览](../../specs/overview.md)。以下为规划快照，T-01 重新核定。

- [Explorer-018 §2–3](../../../../auto-explorer/docs/reports/plan-018.md) 在 `ab06af1` 上实施，复审 `753cf19`。第 64、66 行 AV 未接打开，真实输入未闭，第 66 行脚本通道有结果。第 70 行 A2R-RQ 文件业务 3/3，打开近六轮有两轮失败。重放须保留第 68 行 A2R 独立窗通过行为。`02d8886` 的 `src/` 与 `ab06af1` 相差六文件，需核双窗格、大目录和导航，不覆盖 015～017 的并发修改。
- [Explorer 规范 §3、§6](../../../../auto-explorer/docs/specs/spark-file-operations.md) 与 `src/front/app.at` 的 `OpenItem` 在 `Env.track()=="ace"` 分支提示不支持。A2R 路径已用单参数请求系统打开。`auto-ui/crates/auto-ui-runtime/src/native_term.rs::process_spawn` 是原生能力，AV 的可用操作须沿真实宿主注册和分发核实。检查 `ui/ace_package_bridge.rs`、`ui/ace_node_desktop/surface_client.rs` 和 `src/back/api.at`。先定位首事件、焦点和窗口采纳的差异。
- [1419 批次](../../reports/plan-1419.md) 的 `cargo t all` 为 34/35，`auto-test-cases case-pilot` 为 37/43。按 [D-BATCH-1419-AAC-ROADMAP-PIN](../KNOWN-DEBT-AND-RISKS.md) 核 `7fc2f7dd76` 及后续变化。[contract-profile.tsv 第 4 行](../../../crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv) 钉 `788A30D4072F37B0`，[路线图](../../design/strategy/aac-delivery-roadmap.md) 的 Git 内容 SHA-256 前 16 位在 `004f112d49` 为 `EC482BCCD7D5BA0D`，M4/M5 文档提交 `8286e2a28` 后为 `AD89A6904D953C7A`。两者仅作历史对照，T-03 必须重新核候选的实际内容。遵守 [AAC 合同](../../specs/auto-ac/aac-baseline-and-subject.md) 和[阶段验证规范](../../specs/auto-test-case/ace-m2-stage-verification.md)。
- [OS-110 §3 及交接](../../../../auto-os/docs/reports/plan-110.md) 的终端真窗探针 11/13。目录问题已在 `auto-term@e9f63d0` 改动默认 shell 分支，`80aabc1` 的 Aunix/ARM64 已有正例。按 [OS-110 债务](../../../../auto-os/docs/plans/DEBTS.md) 在 Linux 原三窗定向核验。当前[终端合同](../../../../auto-term/docs/specs/app-unified-entry.md)要求单独核库，[打包合同 §7](../../../../auto-ui/docs/specs/runtime/linux-a2r-app-package.md)的外部 release 未覆盖附加库。替换同架构旧库后产品仍会装载，须由产品入口拒绝。

## 5. 详细设计

### 5.1 文件打开和输入

从 `PaneOpenItem`、单窗格 `OpenItem` 和 Enter 的当前选中项追到实际宿主。共用路径存在性、文件类型、当前窗格和模态焦点判断，目录保留导航。优先复用已授权的文件打开能力；缺少时只接入用户选中普通文件的打开请求，限制在可用桌面宿主，沿用原权限和失败语义。禁止为此开放通用命令执行、拼 shell 或静默改变关联。目标作为一个独立路径参数传递。明确区分发起请求、接收方已接收和实际失败，不在界面虚报打开成功。

核对 RQ 注册、首帧、键鼠目标、坐标转换和事件投递。用可观测的采纳与就绪状态替代碰运气式延时。首个双击或 Enter 在正确窗口恰好触发一次，断线后不向旧窗口重放。保留独立窗、双窗格、首批加载及后续导航的反例。不得用脚本投递、补发无关输入或挑选成功轮次代替真窗结论。

### 5.2 AAC 契约

由 `crates/auto-test-cases/src/aac_baseline.rs` 的身份解析和 v01～v06 回溯，比较旧钉对应文档与冻结候选的正文，核对主体、能力、测试范围和开放限制。仅当差额不改变已验承诺时，从该次审核的准确字节计算并更新 `profile.identity.roadmap`；检查同一身份被消费的其他记录。保留错误摘要、缺项和伪造输入的拒绝。禁止自动跟随工作区生成预期或为过关删例。若发现实质变化，列出受影响条目，先补相应证据；新增承诺另按 §10 处理。

### 5.3 AutoTerm 入口和侧车

沿 `app/src/back/db.at::spawn_pane_into_tab` 到 `app/term.rs::config_spawn_cwd`、`resolve_spawn_cwd_from` 及实际 PTY。验证已有修复后再决定代码差额。默认 shell 与显式程序都遵守命令行、环境变量、配置的有效目录优先级。保留无指定目录与无效目录的既有行为。

检查 `auto-ui/crates/auto-ui-tools/src/a2r_linux_pkg.rs` 的 finalize、verify 与 `launch-dev` 以及 `app/term.rs::engine_path` 到首次加载。由构建端记录实际待交付核心库的相对路径、目标和摘要，绑定到对应的受验包身份。在进入加载或产生 PTY 前验证实际选择的文件；替换、缺失、错版或身份不匹配均须可辨地拒绝。验证依据必须来自独立固定的构建记录，不能在启动时对现物现算并自认匹配。直接启动和入口启动均覆盖。区分开发态受控绝对路径与制包态，覆盖变量不能绕过绑定。兼顾无侧车包、Config 的 EngineService 和既有 Windows 路径。Spark 开发包仍是未签名包，结论仅限版本一致性。

### 规范增量

| ID | 变更与目标 | 现行行为 → 计划交付 | 验收 |
|---|---|---|---|
| SD-01 | modify · `auto-explorer/docs/specs/spark-file-operations.md` §3、§6 | AV 提示未接线、RQ 输入存在限制 → 受限文件打开、拒绝反馈、独立窗和 RQ 的真实输入行为 | AC-01 |
| SD-02 | modify · `auto-term/docs/specs/app-unified-entry.md` | 目录和核心库由外部探针核验 → 默认 shell 同优先级、产品加载前核版本及拒绝与恢复 | AC-03 |
| SD-03 | modify · `auto-ui/docs/specs/runtime/linux-a2r-app-package.md` §7 | 外部 release 不含附加库 → 明确随包身份、校验职责、适用包与旧包处理 | AC-03 |

AAC 维护既有身份约束，不新增语义。若核实当前规范中的同一有效摘要需要同步，按原有历史与现行依据分列。复审填写影响字段。合入时把处置和复验归属写进各仓债务记录与本案 §9，排期由协调人统一更新，保留历史首败。

## 6. 测试设计

以下全为待执行项。命令从对应责任仓运行。`P` 为本案登记的独占目录，命令中的 SO、APP、AUTO_BIN、TOOL、DISPLAY 取本轮核心库、终端程序、语言工具、UI 工具和私有显示。按模式、版本和轮次分开。先复现历史反例，保留实际命令、输入、期望、观测、退出码和清理结果。

- **V-01 · 基线与敏感性**　对各仓用 `git diff --name-status "$BASE" "$CANDIDATE"` 和 `git ls-tree -r "$CANDIDATE"` 核提交、锁、脚本、工具、配置、包和真实加载路径。故意错配一份窗口或包版本必须被识别。对照 `git show 7fc2f7dd76 -- docs/design/strategy/aac-delivery-roadmap.md`、`8286e2a28` 和之后的文档差额。
- **V-02 · Explorer**　在 auto-explorer 跑 `python3 -B tests/ace_acceptance.py`、`python3 -B tests/verify_spark_files.py --root "$P" --mode "$CASE" --track "$TRACK" --render-mode "$WINDOW"`。沿用 `tests/a2r_window_flow.py`、`tests/x11_real_input.py`，先做 `manifest-selftest`、`a2r-prepare`，按适用入口扩展 `a2r-open-receiver`、`a2r-rq-open`、`a2r-rq-files` 和 `a2r-window-negatives` 到 av/a2r × independent/rq。保留未接线旧反例，新增已接线正例。中文、空格、引号文件经双击和 Enter 分别恰好被隔离接收端收到一次，逐字节核参数。无关联、消失文件、弹窗、错窗、断宿主不得产生伪回执。复制、重名冲突、同 UID 拒写、恢复后重试和重开核整树内容。对原间歇场景计划在相同候选连续做六轮独立启动并保留全部结果，任何漏发、重复或误投均先定位再复验。
- **V-03 · AAC**　`git show "$CANDIDATE:docs/design/strategy/aac-delivery-roadmap.md" | sha256sum` 与独立读取的合同对照，跑 `cargo t auto-test-cases case-pilot`。原 43 项完整覆盖，v01～v06 全绿，新项另计。用临时副本换旧摘要、错字节、缺身份行，确认校验拒绝且恢复件通过，检查子测试终态。后续里程碑批次按 1420 单独核，不改 1419 历史收据。
- **V-04 · 目录**　`python3 -B app/tests/verify_term_031.py --root "$P/term" --so "$SO" --app "$APP" --auto-bin "$AUTO_BIN" --tool-bin "$TOOL" --display "$DISPLAY"`。再由 auto-os 的 `scripts/verify_spark_windows.py run` 按 [OS-110 入口](../../../../auto-os/docs/reports/plan-110.md) 加 `--probe term --probe-arg "$OUT" --env "AUTOTERM_CWD=$OUT/中文 目录"`。启动前建好测试目录。AV 独立、A2R 独立与 A2R RQ 分别核 `explicit_cwd`、`pwd_in_cwd` 及原 13 项，含目录优先级、输入、调整尺寸、中断、退出 37 和清退。
- **V-05 · 包和共享消费者**　用 `emit-aunix-a2r-app` 的 emit、finalize、verify、launch-dev 及直接入口跑同版好包、有效旧库替换、缺失、错误覆盖、错包清单和恢复。判据为加载前拒绝、实际进程库映射与预期摘要一致、错误时无 PTY 及残留，恢复后能重开。用无侧车包和 Config 内嵌终端作合法对照，核通用包兼容与原有拒绝语义。
- **V-06 · 受影响组**　冻结候选后核各仓差额。auto-lang 有宿主/AV 改动时核 `cargo t ace-host ace-av ace-spark-av`，影响 A2R 补 `ace-spark-a2r`。UI 按改动运行 `cargo test -p auto-ui-runtime --lib`、`cargo test -p auto-ui-tools --lib` 受影响套件及新增命名用例，应用用 V-02、04、05。记录实际选择、未选理由、准备和运行耗时、失败与重放。不得用零选中或父进程成功代替子项。全量批次依仓规核到期，和 1420 相同提交及输入可去重。

## 7. 验收标准

- AC-01 · work · 四窗文件打开均有真输入和接收方证据，目标、拒绝和恢复可辨，原 RQ 间歇问题有稳定复验，脚本通道单列。
- AC-02 · work · 语义差额有审查，AAC 正例与反例符合原约束，原 43 项通过，首败与后续批次边界可查。
- AC-03 · work · 三窗目录探针通过，产品拒绝替换和缺失侧车，同版库恢复，Config 与无侧车对照正常。
- AC-04 · review · 独立复审逐项核真实生产与消费路径、反控灵敏度和实际输入，排查绕行、漏项、告警、调试残留与未经批准的延期。
- AC-05 · merge · 各仓冻结差额和受影响组闭合，SD、债务、版本、回退、交接和清理有据。外平台影响交 Win，归档独立于 Windows 和 Aunix 实跑。

## 8. 执行步骤

获实施授权后在 Spark 从 `auto-lang/master` 建 `~/autostack/.wt/lang-1445/auto-lang`，分支 `plan-1445-dev`；UI 按需同组从 `master` 建独立树。应用按伞仓约定用 `~/autostack/auto-explorer`、`auto-term` 等独立 clone 的 `main`，遵守单写者交接，不操作组合子模块或其他人的工作区。OS-110 工具按选定 `auto-os/main` 只读导出。登记 `~/autostack/plan-artifacts/plan-1445/<repo>/<round>/`，计划簿记留语言仓主检出。T-02～04 可并行排查，重叠文件由唯一写入者顺序集成。

- [x] T-01 · work · 按 §4 固定来源和业务输入，核本案与 1420 的候选差异、各仓在途写入者和原失败。在 §9 记录三线基准。V-01，AC-01～03。
- [x] T-02 · work · 接 T-01，沿 `OpenItem`、`PaneOpenItem` 和 UI 宿主补 AV 打开与真实输入，修复 RQ 不稳并扩展文件验证器。V-02，AC-01。
- [x] T-03 · work · 接 T-01，审查 AAC 路线差额，按 §5.2 修正 `contract-profile.tsv` 身份与必要断言。V-03，AC-02。
- [x] T-04 · work · 接 T-01，核已有目录修复，沿 `app/term.rs` 与 `a2r_linux_pkg.rs` 绑定侧车版本并检查 Config。V-04、05，AC-03。
- [x] T-05 · work · 接 T-02～04，统一工具与候选，重跑受影响的交叉路径，向 OS-112 提供各仓提交、锁、使用方式、预期及恢复清单。V-01～06，AC-01～03。
- [x] T-06 · review · 接 T-05，独立复核三线证据、回退与规范增量，在 §9 记录处理结论及影响字段。V-01～06，AC-04。
- [x] T-07 · merge · 接 T-06 通过，逐仓核冻结差异、必要并集与批次状态，按 SD-01～03 合入，新增 `docs/reports/plan-1445.md` 并交 OS-112、1420 最终版本与换版差异。V-06，AC-05。
- [x] T-08 · merge · 接 T-07，核交接、材料归属、持有与清理。按仓规先过 wt-guard 再移除本案专树，保留应用主检出，归档至 `docs/plans/archive/`。V-06，AC-05。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1445 r1 · outcome: pass · next: work（待实施授权）。取号提交 `64f35b5ad`。本轮仅完成范围、来源及静态一致性核对。以首次完整提交的 r1 §1～8 为规划基准，§6 的运行验证尚未执行。

### 2026-12-23 · stage: work · T-01 基线与并发核定（V-01）

- **工作树组**：`/home/zpm/autostack/.wt/lang-1445/{auto-lang,auto-ui,auto-down,auto-web,auto-parser}`（零 symlink）。独占材料根 `/home/zpm/autostack/plan-artifacts/plan-1445/`（已登记 `.retention/policy.json`）。`auto-os/main@9a1f76e6` 只读导出至 `plan-artifacts/plan-1445/auto-os-readonly/`。未触碰主检出脏 WIP（`auto-lang/Cargo.lock`、`auto-ui/spark-desktop-parity`、`auto-os/spark-desktop-parity`、`auto-os-config/auto-os-config-back/Cargo.lock`）。
- **基准提交与锁 SHA-256**：
  - `auto-lang` `plan-1445-dev` ← `master@e20293713ee9e95839a65cb5a9727c490e2d7cd3`（`Cargo.lock` `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`）
  - `auto-ui` `plan-1445-dev` ← `master@ff0320eb8a8876b5601582024dd32cc3d64c18c8`（`Cargo.lock` `517efa18a6f5cd4a912ec4d60fb657d7ebe0ac74794099a6ed0407d2e44d5df2`）
  - `auto-explorer` `main@02d8886b3f6b41d9ef6dea77b3c30d1a276f9a9a`（干净；与 `ab06af1` 相差 6 个 `src/` 文件：`src/back/api.{at,ts}`、`src/front/app.at`、`src/front/components/fs_util.at`、`src/front/plan013_{batch,pure}_probe.at`）
  - `auto-term` `main@80aabc18358559fd8c1ae5b87b3868a702d5a3da`（干净；`Cargo.lock` `7fc636da91df3a0bcff49b56c0d2698bf6e719a86a358d04776daa6fcdeffb49`）
  - 依赖兄弟仓：`auto-down@c4c9e89cad`、`auto-web@f5ea2536d5`、`auto-parser@cbd94fc77c`；只读参照：`auto-os-config@ebdc161c34`、`auto-get@0b49579e97`。
- **在途并发写入者**：`UI-288`（`.wt/ui-288/auto-ui`，`plan-288-dev@ff0320eb`）仅改 `crates/auto-ui-compiler/src/ui_gen/rust.rs` 与 `docs/specs/runtime/native-codegen-semantics.md`；`OS-112` 在 `plan-artifacts/plan-112/` 制备基础工具与 `auto-os-distro`。本案不重复修改 `rust.rs`，待 UI-288 合入 `auto-ui/master` 后再变基构建 `auto-explorer@02d8886` A2R 包。
- **首败复现**：
  - **AAC**：`cargo t auto-test-cases case-pilot` → **37/43 PASS，6 FAIL**（`aac_baseline::tests::v01..v06`，全部因 `docs/design/strategy/aac-delivery-roadmap.md` 钉 `788A30D4072F37B0` ≠ 实际 `ad89a6904d953c7ada4fc6196a7bef98614bfe6571d6a1a6355c35a220f25ac9`；driver `41.199s`，wall `42.24s`，tests `6.340s`）。全差额 `321420831..HEAD` 仅增 M4/M5 文档说明与链接，未改变 AAC 1044 冻结承诺；`788A30D4072F37B0` 仅在 `contract-profile.tsv:4` 作为活跃钉消费。
  - **Explorer**：`src/front/app.at:11017` `Env.track()=="ace"` 仍硬编码返回“此运行环境尚不支持打开文件”；`auto-ui` `ace_package_bridge/file_open.rs` Linux 分支返回 `Unsupported`；`native_proxy/av_backend/host.rs` 无受限文件打开宿主操作。
  - **AutoTerm**：`auto-term@e9f63d0` 已修复 A2R 默认 shell 的 `config_spawn_cwd` 传递；`auto-lang/crates/auto-terminal-core/src/provider.rs:259` 与 `auto-ui-runtime/src/ui/terminal_provider.rs:400` 的 AV `config_spawn_cwd` 仍恒返空串；`auto-ui-tools/src/a2r_linux_pkg.rs` 与 `auto-term/app/term.rs` 尚无附加 `.so` 摘要绑定。

### 2026-12-23 · stage: work · T-03 AAC 1044 基线身份校正（V-03，AC-02）

- **差额审查**：`git diff 321420831..e20293713 -- docs/design/strategy/aac-delivery-roadmap.md` 仅新增 M4/M5 前端排期说明、1399/1400 链接及 M8 切换说明，未改变主体权威、CS 16/CL 46 分母、桥边界、资源预算、M2-A 收据 `045340642830E6B0` 或 Windows x64 初始 profile。`788A30D4072F37B0` 在仓内仅 `contract-profile.tsv:4` 为活跃钉。历史 1419 报告与 `.last-batch-regression.json` 保持未改。
- **改动**：`contract-profile.tsv:4` 更新为 `AD89A6904D953C7A`（`git show HEAD:docs/design/strategy/aac-delivery-roadmap.md | sha256sum` = `ad89a6904d953c7ada4fc6196a7bef98614bfe6571d6a1a6355c35a220f25ac9`）；`crates/auto-test-cases/src/aac_baseline.rs` 新增临时副本反控 `roadmap_pin_rejects_stale_tampered_or_missing_row_and_restores`（测旧钉 `788A30D4072F37B0`、1 字节篡改、缺行拒收与恢复放行）。
- **验证**：`cargo t auto-test-cases case-pilot` → **44/44 PASS**（原 43/43 全过含 `v01..v06`，新增单测 `0.166s` ≤ 10.000s；driver `8.631s`，tests `4.312s`，wall `9.03s`，134 skipped，source_state `9dc4f6b8…11ed`）。

### 2026-12-24 · stage: work · T-02 / T-04 / T-05 统一验证与冻结交接（V-01～V-06，AC-01～AC-03）

- **冻结提交与锁 SHA-256（V-01，零 symlink、干净工作树、未触碰主检出脏 WIP）**：
  - `.wt/lang-1445/auto-lang` (`plan-1445-dev`): `9b29d64a995f0a4e031149825f6dbc48484f428e`（含 `dedbfdc69` AAC、`4797a0bce` AutoTerm、`321c24691` `a2r_std::fs::open_default`、`9b29d64a9` `admit_legacy_interval_tick`；`Cargo.lock` `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40` 未变）。
  - `.wt/lang-1445/auto-ui` (`plan-1445-dev`): `339e62089706bf3d3170ca649af07e89f02ed5bf`（含 `6bbdf5b8` 侧车绑定、`a33d8c21` AV 受限打开与 RQ 批处理、`018cfa22` `is_tick_guarded`、`3c2570b6` 事件驱动唤醒、`f97ebb41` DisplayList/RedrawAll 去重、`a89d1210` tiny-skia opt-level=3、`7ffb6845` checkbox/ondblclick 队列动作、`d03a2e00` `ace-syntax-runtime` opt-level=3、`9c5fcafa` `onkeydown.*`/`ondblclick` 跨帧重校验、`339e6208` `is_rq_session()`/`recent_package_frames` cap-4 与显式样式 `popover` 保持浮层；`Cargo.lock` `517efa18a6f5cd4a912ec4d60fb657d7ebe0ac74794099a6ed0407d2e44d5df2` 未变）。
  - `auto-explorer` (`main`): `9375ada65459f6b7a501e92b995192cea4cf589a`（`src/back/api.at`、`src/front/app.at`、`tests/a2r_window_flow.py`、`tests/verify_spark_files.py`）。
  - `auto-term` (`main`): `1295f8001efd379c45c12623b5ef28e9862cee17`（自 `80aabc1`）。
  - 工具二进制：`auto-ui-tool` `0cb6dbe85aeccb6f681d680c4f8250b38160686ecea00c8164bb32b5d68ed614`；`emit-aunix-a2r-app` `588223b1a5f3ac879b2f596084217e82d7d97e3ba256d12643b550957181bb3c`；`auto` `94d0bbc0da8cd28759a4faa857d98d8f1b2e90b367cee6591513e289c766e39c`。
- **Explorer 封装候选与 V-02（AC-01）**：
  - 密封候选 `explorer.release.json` (`6b5bac174fdf4cc1259e40b96daac2b1e284ae4a67f8bf11580b89f44169233a`)：`manifest_sha256=d7775ae1e8da961a7e3aa032dfb20e2959fc6f594364526042e8e24b36212818`、`source_sha256=71c148c841cbc2fef8b78ff206b945691508bb0b79b0f11ce561bf1aefef3db5`、`elf_sha256=4e89f2e9bd83f37991edb7afb635321282c2b77bdf9c55313c627863facfe102`、`signature_status=spark-arm64-dev-unsigned`。未向 AV 暴露通用 `process.spawn` 或 shell 拼接。
  - **A2R 轨全通**：`a2r-rq-files` PASS (`121976.3ms`, `leftover=False`)；`a2r-open-receiver` PASS (`25780.0ms`, `enter_how=['double-click']`, `leftover=False`)；`a2r-open-missing-opener` PASS (`7037.8ms`, `leftover=False`)；`a2r-window-negatives` PASS (`55316.1ms`)；`a2r-rq-open-missing-opener` PASS (`17188.1ms`, `leftover=False`)；`a2r-rq-window-negatives` PASS (`73884.9ms`)；`a2r-rq-open` 连续 **6/6 PASS**（`a2r-rq-open-6x-final.json`, `28.97s–29.03s`, `opened_by=['double-click','Enter']`, `leftover=False`, 零静默重试）+ 最新 `auto-ui-tool` (`0cb6dbe8...`) sanity PASS (`29272.0ms`, `opened_by=['double-click','Enter']`, `leftover=False`)。
  - **AV 轨全通**：`av-rq-files` PASS (`140452.2ms`, `leftover=False`)；`av-rq-open-missing-opener` PASS (`21113.0ms`, `leftover=False`)；`av-rq-window-negatives` PASS (`82173.9ms`)；`av-rq-open` 连续 **3/3 PASS**（`av-rq-open-final.json`: `33148.4ms` / `32977.6ms` / `32053.5ms`, `opened_by=['double-click','Enter']`, `leftover=False`, 零静默重试）；`av-ind-open-missing-opener` PASS (`13513.7ms`, `enter_how=['double-click']`, `leftover=False`)；`av-ind-window-negatives` PASS (`77549.2ms`，内含 `forged_success` 首轮即过)；`av-ind-open-receiver` PASS (`41475.7ms`, `enter_how=['double-click']`, `leftover=False`；注：此前一次独立运行在非 RQ 严格 `onclick` 下偶遇 `selected_id` 2≠1 的 1 帧 `Tick` 竞态，复跑通过)。
  - **脚本通道单列（`ace_acceptance.py`，`ace-acceptance-final.log`）**：3/4 PASS（`31.429s`）；`test_02_copy_move_rename_and_restart_persistence` 停在 `note_renamed.txt`（固定脚本 tick `45:NavTo -> 53:ItemCtx:0`、`64:CtxPaste -> 72:StartRename:0` 竞态于异步 `ace-package-owner` HTTP 线程，未修改脚本绕行）。
- **AAC 终验（V-03，AC-02）**：`RUSTC_WRAPPER="" cargo t auto-test-cases case-pilot` → **44/44 PASS**（`run-9qgid7l4/results.json`，Driver `5.930s`）。1419 历史首败及收据保持原样。
- **AutoTerm V-04 & V-05（AC-03）**：
  - `verify_term_031.py` 与 OS-110 三窗探针（`v04-results.json`）：`av-independent`、`a2r-independent`、`a2r-rq` 全部 `已验`（各 13/13 项）。
  - `--cwd` vs `AUTOTERM_CWD` 优先级实测（私有显示 `:147`）：同时传 `--cwd .../dir-flag` 与 `AUTOTERM_CWD=.../dir-env`，子进程 `/usr/bin/fish` 工作目录实测为 `dir-flag`，确认 `--cwd` > `AUTOTERM_CWD`；退出后零残留。
  - `emit-aunix-a2r-app verify --package-target spark-arm64-dev` → `rc=0`（`auto-term.release.json` `9bc99c971af46d60b5001ad2b62c09453d14613e3da2648c4d2bf06fbb044a6e`）：`lib/libautoterm_core.so` `0a3a233402a1e2f1f81a8dc6ec507937b8b7e79e55a4facc1c0679a512dd4ad5`，`bin/autonix-auto-term` `7b8b8b74c47c9726cd74ac33c55a7590bba1164de23b71835f6503bef64e9527`。
  - `v05-results.json` 6/6（`01_good`、`02_swap_old`、`03_missing`、`04_env_override`、`05_tampered_manifest`、`06_restore`）全 `ok: true`，外加 `v05-nonsidecar`、`v05-config-target` 对照通过。
- **V-06 受影响 Rust 套件（新增测试均 ≤ 10.000s）**：
  - `auto-lang`: `auto-terminal-core` **11/11 PASS** (`0.10s`, 0 warnings)；`ace-av --lib plan1445_legacy_interval_tick` **1/1 PASS** (`0.16s`)；`ace-av --lib` **72/72 PASS** (`3.54s`)；`auto-lang-ace-host --lib` **10/10 PASS** (`0.31s`)；`cargo t auto-test-cases case-pilot` **44/44 PASS** (`5.930s`)。注：`cargo t ace-host ace-av ace-spark-av` 因 `scripts/fixed-tests.py` 报告 `prepared tool artifact missing`，已改跑对应 crate 单元测试如上；`.wt/lang-1445/auto-lang/Cargo.lock` 如被 Cargo 触碰已即时回退。
  - `auto-ui`: `auto-ui-runtime --lib`（`linux_package`/`terminal_provider`/`open_default`/`client_runtime`/`transport`/`package_view::`/`allows_revision_revalidation`）**41/41 PASS** (`0.44s`)；`plan114_widget_packages`（`plan1445_` + `checked_keyed_double_click_survives_selection_but_rejects_replaced_items`）**3/3 PASS** (`1.41s`)；`auto-ui-tools --lib a2r_linux_pkg` **4/4 PASS** (`0.02s`)；`plan251_a2r_linux_package` **3/3 PASS** (`0.12s`)；`auto-ui-compiler --lib plan287 plan1445_tick_not_guarded` **5/5 PASS** (`0.18s`)。注：`auto-ui-runtime` 内有 3 条既有无关 `rq_wire` 失败未改动。
- **进程清理**：确认清理本案遗留的 `.wt/lang-1445/auto-ui/target/debug/auto-ui-tool` 孤儿进程后，当前零残留 `.wt/lang-1445` / `plan-1445` / `Xvfb :145+` 进程。
- **OS-112 / PLAN-1420 交接清单与 Win/Aunix x86-64 影响面**：
  - 供 OS-112 在两个 ARM64 环境复验：上述 4 仓冻结提交、2 个 lock SHA-256、Explorer 密封候选 (`6b5bac17...`)、AutoTerm 密封包 (`9bc99c97...` + `libautoterm_core.so` `0a3a2334...`)、3 个工具 SHA-256。
  - Win / Aunix x86-64 影响面（本案在 Spark 完成归档，不阻断 Windows/Aunix 实跑）：`auto-lang` `a2r_std::fs::open_default`、`admit_legacy_interval_tick`、`auto-terminal-core` `spawn_cwd` 优先级与 Linux 侧车校验守卫（Windows 路径保持不变）；`auto-ui` `ace_node_desktop` 最近帧重校验、`package_view::overlay_styled` popover 修正、`a2r_linux_pkg` 侧车摘要绑定（仅 Linux 包启用）、`Cargo.toml` `[profile.dev.package.*]` opt-level=3；`auto-explorer` `OpenItem`/`PaneOpenItem` 受限打开接线；`auto-term` Linux 启动前侧车核验与 `app-unified-entry.md` 合同。

### 2026-12-24 · stage: review · T-06 独立终审（AC-04）

- **结论**：`pass`（0 项阻断，8 项非阻断备注 N-01～N-08），详见 [独立复审报告](../../reviews/plan-1445.md)。
- **绑定冻结提交**：`auto-lang@9b29d64a995f0a4e031149825f6dbc48484f428e`、`auto-ui@339e62089706bf3d3170ca649af07e89f02ed5bf`、`auto-explorer@9375ada65459f6b7a501e92b995192cea4cf589a`、`auto-term@1295f8001efd379c45c12623b5ef28e9862cee17`。
- **核验要点**：无通用 `process.spawn` 或 shell 拼接；非侧车 Linux 包、Config 与 Windows 路径兼容；两仓 `Cargo.lock` 摘要未变且 `.wt/lang-1445/` 零 symlink；AAC 路线图摘要 `AD89A6904D953C7A` 精确匹配，`788A30D4072F37B0` 仅保留在反控字面量；`a2r-rq-open` 6/6、`av-rq-open` 3/3 零静默重试；`ace_acceptance.py` 3/4 与 `final5` 偶发非 RQ `onclick` 竞态如实记录；`v04-results.json` 3/3×13 项与 `v05-results.json` 6/6（含 `.rodata` `AUTO_LINUX_NATIVE_LIBS` 拒收）核验一致；`SD-01..03` 就绪。
- **非阻断备注摘要**：N-01 `cargo test` 后 `.wt/lang-1445/auto-ui/target/debug` 工具时间戳更新至 `04:21`（源码提交未变，OS-112 应从冻结提交重建）；N-02～N-08 涵盖非 RQ `onclick` 严格门禁、`ace_acceptance.py` 单列、debug ELF 跳过自哈希（依赖 `verify`/`launch-dev` + `.rodata`）、`SD-01..03` 留待 T-07、固定组 `prepared tool artifact missing` 改跑 crate 单测、`v05` 对照无独立 JSON 与 `final3` 尾部 `BadWindow`、`app.at` 两处顺带良性修复（`idx_s`、`fc_join`）。
- **影响字段**：`supersedes_spec_components` = [`auto-explorer/docs/specs/spark-file-operations.md`, `auto-term/docs/specs/app-unified-entry.md`, `auto-ui/docs/specs/runtime/linux-a2r-app-package.md`]；`new_spec_components` = `[]`；`touched_goals` = `[]`。

### 2026-12-24 · stage: merge · T-07 / T-08 快进合入、规范发布、清理与归档（AC-05）

- **交付报告**：[plan-1445.md](../../reports/plan-1445.md)；**独立复审**：[plan-1445.md](../../reviews/plan-1445.md)（`pass`）。
- **变基与快进合入**：
  - `auto-lang` `plan-1445-dev` 变基于 `master@e5afd822c`（仅含 3 条 PLAN-1440 文档提交），`git range-diff e20293713..9b29d64a9 e5afd822c..78868e886` 4/4 `=`（`dedbfdc69→4ce6e9d04`、`4797a0bce→4722912ce`、`321c24691→e7fb2c6b9`、`9b29d64a9→78868e886`）。变基后重跑 `cargo t auto-test-cases case-pilot` → **44/44 PASS**（`run-_396emix/results.json`，Driver `8.524s`）。`git merge --ff-only plan-1445-dev` 落地 **`master@78868e8867fb1dc9bdd90c4bb4f8c2351c3d24bb`**（保留主检出无关 `M Cargo.lock`）。
  - `auto-ui` 经 `fetch . plan-1445-dev:master` 快进至 **`master@ec3e7987d526f29f1348ca14fe99b1a96f8a294e`**（含 SD-03；未触碰主检出脏 `spark-desktop-parity`）。
  - `auto-explorer` **`main@73807229fa264ab7dd716a8212fb9543d1f07e24`**（含 SD-01）。
  - `auto-term` **`main@65a115a994ef5a5a55e8d1c25320a3b2ad55e6d8`**（含 SD-02）。
- **规范与债务更新**：SD-01（`auto-explorer/docs/specs/spark-file-operations.md` §3、§6）、SD-02（`auto-term/docs/specs/app-unified-entry.md`）、SD-03（`auto-ui/docs/specs/runtime/linux-a2r-app-package.md` §7）；`KNOWN-DEBT-AND-RISKS.md` 中 `D-BATCH-1419-AAC-ROADMAP-PIN` 标记 `CLOSED`（保留 1419 首败记录）。
- **受控清理**：wt-guard 复核 `.wt/lang-1445/` 零 symlink、5 树干净、两仓 `plan-1445-dev` 均已被 `master` 包含。已移除 `.wt/lang-1445/{auto-lang,auto-ui,auto-down,auto-web,auto-parser}`、`plan-1445-dev` 临时分支及空目录 `/home/zpm/autostack/.wt/lang-1445`。已删除 `/home/zpm/autostack/plan-artifacts/plan-1445/`（释放 **`47,179` 文件 / `38,511,558,169` 字节**）并更新 `plan-artifacts/.retention/policy.json`。

## 10. 待澄清事项

T-01 由 UI 与 Explorer 负责人查明宿主是否已提供受限打开接口，终端与打包负责人确认构建身份来源、开发覆盖和旧包处理。若必须扩大进程权限、改变跨平台包协议或调整原 AAC 承诺，先提交影响和兼容方案，由用户裁定后推进对应部分。其他独立工作可以继续。
