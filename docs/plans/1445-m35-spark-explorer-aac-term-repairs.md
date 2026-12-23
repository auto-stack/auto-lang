---
plan_id: PLAN-1445
status: drafting
feature_name: M3.5 · Spark 首发修复与 AAC 基线校正
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-av, auto-ui/runtime, auto-explorer/files, auto-term]
current_step: 0
total_steps: 8
---

# [PLAN-1445] M3.5 · Spark 首发修复与 AAC 基线校正

## 0. 变更摘要

用户于 2026-12-23 指定将 Explorer、AAC 和 AutoTerm 三项修复合为一案。由 auto-lang 统筹，按各仓归属交付可复验版本。本轮仅授权规划。未启动开发、测试、推送或平台操作。

## 1. 目标

在 Spark Linux/ARM64 闭合三个有明确反例的缺口。让 AV 和 A2R 的 Explorer 真窗能可靠地请求打开文件，恢复 AAC 1044 的来源校验，确保终端按指定目录启动且仅加载与产品候选匹配的核心库。交付各仓的采用提交、影响面、拒绝和恢复证据，供 [OS-112](../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 复验与 [1420](1420-m35-joint-milestone-signoff.md) 签收。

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

依据 [Design 83 §1、§2](../design/83-spark-native-linux-and-arm64.md)、[M3 有条件签收](../reports/plan-1419.md)、[M3.5 S5b](../design/strategy/v06-m35-delivery-roadmap.md#s5b)、[联合排期](../design/strategy/v06-m3-m35-execution.md#spark)与[规范总览](../specs/overview.md)。以下为规划快照，T-01 重新核定。

- [Explorer-018 §2–3](../../../auto-explorer/docs/reports/plan-018.md) 在 `ab06af1` 上实施，复审 `753cf19`。第 64、66 行 AV 未接打开，真实输入未闭，第 66 行脚本通道有结果。第 70 行 A2R-RQ 文件业务 3/3，打开近六轮有两轮失败。重放须保留第 68 行 A2R 独立窗通过行为。`02d8886` 的 `src/` 与 `ab06af1` 相差六文件，需核双窗格、大目录和导航，不覆盖 015～017 的并发修改。
- [Explorer 规范 §3、§6](../../../auto-explorer/docs/specs/spark-file-operations.md) 与 `src/front/app.at` 的 `OpenItem` 在 `Env.track()=="ace"` 分支提示不支持。A2R 路径已用单参数请求系统打开。`auto-ui/crates/auto-ui-runtime/src/native_term.rs::process_spawn` 是原生能力，AV 的可用操作须沿真实宿主注册和分发核实。检查 `ui/ace_package_bridge.rs`、`ui/ace_node_desktop/surface_client.rs` 和 `src/back/api.at`。先定位首事件、焦点和窗口采纳的差异。
- [1419 批次](../reports/plan-1419.md) 的 `cargo t all` 为 34/35，`auto-test-cases case-pilot` 为 37/43。按 [D-BATCH-1419-AAC-ROADMAP-PIN](KNOWN-DEBT-AND-RISKS.md) 核 `7fc2f7dd76` 及后续变化。[contract-profile.tsv 第 4 行](../../crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv) 钉 `788A30D4072F37B0`，[路线图](../design/strategy/aac-delivery-roadmap.md) 的 Git 内容 SHA-256 前 16 位在 `004f112d49` 为 `EC482BCCD7D5BA0D`，M4/M5 文档提交 `8286e2a28` 后为 `AD89A6904D953C7A`。两者仅作历史对照，T-03 必须重新核候选的实际内容。遵守 [AAC 合同](../specs/auto-ac/aac-baseline-and-subject.md) 和[阶段验证规范](../specs/auto-test-case/ace-m2-stage-verification.md)。
- [OS-110 §3 及交接](../../../auto-os/docs/reports/plan-110.md) 的终端真窗探针 11/13。目录问题已在 `auto-term@e9f63d0` 改动默认 shell 分支，`80aabc1` 的 Aunix/ARM64 已有正例。按 [OS-110 债务](../../../auto-os/docs/plans/DEBTS.md) 在 Linux 原三窗定向核验。当前[终端合同](../../../auto-term/docs/specs/app-unified-entry.md)要求单独核库，[打包合同 §7](../../../auto-ui/docs/specs/runtime/linux-a2r-app-package.md)的外部 release 未覆盖附加库。替换同架构旧库后产品仍会装载，须由产品入口拒绝。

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
- **V-04 · 目录**　`python3 -B app/tests/verify_term_031.py --root "$P/term" --so "$SO" --app "$APP" --auto-bin "$AUTO_BIN" --tool-bin "$TOOL" --display "$DISPLAY"`。再由 auto-os 的 `scripts/verify_spark_windows.py run` 按 [OS-110 入口](../../../auto-os/docs/reports/plan-110.md) 加 `--probe term --probe-arg "$OUT" --env "AUTOTERM_CWD=$OUT/中文 目录"`。启动前建好测试目录。AV 独立、A2R 独立与 A2R RQ 分别核 `explicit_cwd`、`pwd_in_cwd` 及原 13 项，含目录优先级、输入、调整尺寸、中断、退出 37 和清退。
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

- [ ] T-01 · work · 按 §4 固定来源和业务输入，核本案与 1420 的候选差异、各仓在途写入者和原失败。在 §9 记录三线基准。V-01，AC-01～03。
- [ ] T-02 · work · 接 T-01，沿 `OpenItem`、`PaneOpenItem` 和 UI 宿主补 AV 打开与真实输入，修复 RQ 不稳并扩展文件验证器。V-02，AC-01。
- [ ] T-03 · work · 接 T-01，审查 AAC 路线差额，按 §5.2 修正 `contract-profile.tsv` 身份与必要断言。V-03，AC-02。
- [ ] T-04 · work · 接 T-01，核已有目录修复，沿 `app/term.rs` 与 `a2r_linux_pkg.rs` 绑定侧车版本并检查 Config。V-04、05，AC-03。
- [ ] T-05 · work · 接 T-02～04，统一工具与候选，重跑受影响的交叉路径，向 OS-112 提供各仓提交、锁、使用方式、预期及恢复清单。V-01～06，AC-01～03。
- [ ] T-06 · review · 接 T-05，独立复核三线证据、回退与规范增量，在 §9 记录处理结论及影响字段。V-01～06，AC-04。
- [ ] T-07 · merge · 接 T-06 通过，逐仓核冻结差异、必要并集与批次状态，按 SD-01～03 合入，新增 `docs/reports/plan-1445.md` 并交 OS-112、1420 最终版本与换版差异。V-06，AC-05。
- [ ] T-08 · merge · 接 T-07，核交接、材料归属、持有与清理。按仓规先过 wt-guard 再移除本案专树，保留应用主检出，归档至 `docs/plans/archive/`。V-06，AC-05。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1445 r1 · outcome: pass · next: work（待实施授权）。取号提交 `64f35b5ad`。本轮仅完成范围、来源及静态一致性核对。以首次完整提交的 r1 §1～8 为规划基准，§6 的运行验证尚未执行。

## 10. 待澄清事项

T-01 由 UI 与 Explorer 负责人查明宿主是否已提供受限打开接口，终端与打包负责人确认构建身份来源、开发覆盖和旧包处理。若必须扩大进程权限、改变跨平台包协议或调整原 AAC 承诺，先提交影响和兼容方案，由用户裁定后推进对应部分。其他独立工作可以继续。
