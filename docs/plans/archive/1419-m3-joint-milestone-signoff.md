---
plan_id: PLAN-1419
status: archived
feature_name: M3 J03 · Aunix 首代发行与语言候选跨仓联签
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-23
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1419] M3 J03 · Aunix 首代发行与语言候选跨仓联签

## 0. 变更摘要

由 auto-lang 汇合 [J01 语言签收](1418-m3-language-candidate-acceptance.md)与 J02 安装态签收，回答同一组软件、应用和镜像能否共同通过 M3。本轮仅分配编号和起草。J01、J02 都依赖 D06，可并行取证，J03 最后给出联合结论。

## 1. 目标

让每一项承诺都能追到交付仓、实际采用版本、终态和复审结论。交 M4 一份可重建的候选清单、已验范围、保留边界及回退入口。任一必验项缺证时列明责任人与解除条件。

## 2. 架构方案

以 D06 冻结清单为基准，每个仓绑定独立 Git 提交、实际依赖锁和被消费的包摘要。用交付单元、应用、目标、执行后端、窗口方式、系统代际及检查身份关联证据。多个单元可以引用一次实跑，按实际身份去重。发行仓核镜像与代际，auto-os 和应用仓核安装态，UI 与 Man 核真实入口，Lang 核语言、工具及汇总。修复仍由原责任仓交付。

## 3. 技术栈

Windows 主检出负责计划和规定的批量窗口。拟用 `D:/autostack/.wt/lang-1419/auto-lang`、`plan-1419-dev` 和同组 auto-down。实施时登记 `D:/autostack/plan-artifacts/plan-1419/`。Aunix x86-64 由专用目标环境独立验证，Windows 不运行 Linux 或 WSL 用例。不得把 Spark ARM64、SSH 结果或 Live 预览当作已安装系统的现场记录。

## 4. 需求分析与背景调查

- 基面 `aec4456a87`。参见[仓库总览](../../specs/overview.md)、[Design 78 §7](../../design/78-v06-aace-and-product-architecture.md#m3-aunix)、[同版规则 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)及[M3 Wave 6](../../design/strategy/v06-m3-delivery-roadmap.md#wave-6)。按 [Design 83 的过渡分工](../../design/83-spark-native-linux-and-arm64.md#windows-acceptance)，沿用 J01、J02 的两端清单。M3.5 的 [S5d](../1420-m35-joint-milestone-signoff.md)独立验收，只有被 M3 采用的输入才参与本案版本核对。
- 本仓 A01～A09 和 B10 共 25 案已归档。[历史横审](../../reviews/m3-quality-2026-12-19.md)只覆盖 F1～F8。当前没有 D06、J01 和 J02 的同版终签。归档、分组通过和候选通过分别记账。
- [批量收据](../.last-batch-regression.json)当前覆盖 `f9486f370d`，34/35。S-07 及后续摘要修复的定向结果保留，正式联签须核后续真实批次。不得用历史分组总数替代当前发现或遗漏的消费者。

## 5. 详细设计

1. **清点交付。** 从[六波分工和外仓交接表](../../design/strategy/v06-m3-delivery-roadmap.md#windows-allocation)逐行核 A 24、B 10、C 7、D 6、J 3，共 50 主项。J03 自身记录本次复审与交付，不要求自己先归档。B10 只计一次。C01 首发 Notes、Explorer、AutoTerm、Launcher、Settings，Counter 独立作平台样本。C08～C10 只按批准的选版增列。拆成多份仓内计划时保留父项身份。
2. **核两份输入。** J01 给出 Windows 与 Aunix x64 的三端并集、标准库、P0/P1、未配对与批准例外。J02 按 D06 的 ISO、启动项、安装清单、系统代际与包摘要核 I01～I05、U01、R01～R03、F01～F02。复查空盘安装、脱离介质启动、登录与解锁、中文输入、业务保存重开、更新、两类回退、失败恢复和数据兼容。
3. **核实际消费。** 对 Counter、Notes 分核 AV 开发和 A2R 预编译各自的独立窗、RQHost。追到事件执行者、服务和回收。复核 Launcher → Explorer → AutoTerm 在指定目录完成文件操作，以及软件管理安装、更新、卸载用户范围软件并保护预装项。桌面直接 AC 按 B10 明列可比范围。若采用 Spark 制备的发行件，核 OS-100 H3 与 OS-102 H4 的同件关系。
4. **处理变化。** 对比冻结后各仓提交、未编号修复和实际锁。只有文档等不影响输入的变化可附依据复用。ABI、工具、运行库、程序包、宿主或镜像改变时，由 D06 更新清单并退回受影响的 A09、J01、J02 或应用检查。保留旧结果、首次失败、最小反例、修复与重放。承诺范围内的未决项不得转成批准差异。
5. **交付。** 报告记录实测提交与最终签收提交之间的差异、M4 接收对象和 M3 阶段标签的拟定目标。只在另获发布授权后按各仓流程建标签并回读。不得在本案提前发布正式 v0.6。

### 规范增量

本案核验已交付合同，无新增语言或运行时行为，SD 为空。交付后只更新 [M3 路线](../../design/strategy/v06-m3-delivery-roadmap.md#wave-6)、[版本路线](../../roadmap-v0.6.md#v06-m3)和本案报告的实际状态。

## 6. 测试设计

以下均为拟执行检查。负控只在材料副本进行，不改写原件、标签或系统代际。

| ID | 验证动作 | 应观察到的结果 |
|---|---|---|
| V-01 | 对每仓执行 `git rev-parse HEAD`、`git merge-base --is-ancestor <采用提交> <签收提交>`、`git diff --name-status <采用提交> <签收提交>`。用 `Get-FileHash -Algorithm SHA256` 核包与清单 | 记录实际基线及差异。换一个锁或同名包、删一个主项、重复计 B10 均被识别。重写历史须另核内容和依赖等价 |
| V-02 | 从 J01 逆查一条 AV、一条 AC 和一条 A2R 至原 oracle 和终态，复核全量键差。抽换目标或将 SKIP 写为通过 | 版本不符或虚报会阻止签收。批准范围外条目与未执行保持区分 |
| V-03 | 从 J02 追溯两款四格样本、两条业务链、更新及恢复前后版本。移除恢复结果，或用 Live、SSH 替换实机 | 必验记录缺失时拒收，重新提供相同候选实证后才可继续 |
| V-04 | 在 Windows 主检出核 `covered_commit`，按仓规单实例 `cargo t all`。核准备、真实执行、清理耗时、退出码、子校验、未跑项及原条件排除。按 J01 补查三端和 ACE 专组 | 只有适用检查及子项均通过的有效同版收据可复用。性能与图形全量按原独占安排，外仓结果由原仓复审 |
| V-05 | 模拟签收后替换一个依赖或撤掉一仓复审，回查变更传播与回退清单 | 受影响结论撤销，未变消费者有依据复用。真实阻断关闭后复查全部依赖 |

### 集中验收交接

接 J01/J02 同版结果，核 UI-261、OS-107 与 D06 的专项结果已映射到最终候选。T-04 核批量收据，T-05 复算 50 主项和已选增量。M3 不等 M3.5 终签。

按 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 复算适用键 **1413-W、B07-A、C03-A、C04-A、C05-A、C06-A、C07-A、B08-A、B09-A、D05-A**，只引用对应阶段的原始结果，归入既有分母。

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

- AC-01 · work · V-01。50 主项和已选增量逐一有主责、版本及状态，无同名错件或重复计数。
- AC-02 · work · V-02、03。J01、J02 与 D06 同版，签收和例外有具名依据，所有必做项有真实结果。核 §6 集中验收交接项及其适用范围。
- AC-03 · work · V-04、05。批量窗口和分仓复审完整，适用首败均已解决，未验及范围外条目单列。
- AC-04 · review · 独立复核 AC-01～03、关键反控和最终差额，没有漏项或未经批准的延后。
- AC-05 · merge · 冻结输入无未核变化，报告与 M4 接收清单可追溯，标签实际状态准确，完成归档和清理。

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

- [x] T-01 · work · 获执行授权后，按 §3 建树登记。核 C01 和六波分工，建立主项与仓内计划对照。V-01，AC-01。（2026-12-23，见 §9）
- [x] T-02 · work · 接 T-01、D06。逐仓锁定候选，核提交、锁、制品和恢复包。V-01，AC-01。（2026-12-23，见 §9）
- [x] T-03 · work · 接 T-02、J01、J02。核对两端清单、四格、两条业务链及安装恢复实证。V-02、03，AC-02。同步核本案集中验收交接项。（2026-12-23，见 §9）
- [x] T-04 · work · 接 T-03。核批量收据、各仓独立复审、首败及补验。V-04，AC-03。（2026-12-23，见 §9；`cargo t all` 34/35 + `D-BATCH-1419-AAC-ROADMAP-PIN`，`ace-syntax` 185/185 + `ace-source` 1449/1449 PASS）
- [x] T-05 · work · 接 T-04。重算差额并执行副本反控，形成联合结论及 M4 交接草稿。V-05，AC-03。（2026-12-23，见 §9）
- [x] T-06 · review · 接 T-05。独立复核并写入 `docs/reviews/plan-1419.md`。V-01～05，AC-04。（2026-12-23，final pass，`f6b7b158`）
- [x] T-07 · merge · 接独立复审通过。核最终提交差额，交付 `docs/reports/plan-1419.md`，更新两级路线，归档并按守卫清理。AC-05。（2026-12-23，见 §9）

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · PLAN-1419 r1 · outcome: pass · next: work（待执行授权）。用户授权在 Windows 统一取号并起草 M3、M3.5 遗漏计划。本案仍为 drafting，未执行、未签收、未发布。

**2026-12-20 · 排期核对**　[顺序 6 · Windows](../../design/strategy/v06-m3-m35-execution.md#windows)。J03 在 J01、J02 都交回同版结论后复核差额、批量回归和联合签收。 接 1418 与 OS-109，二者均须绑定 OS-108。 本次仅更新分工，未新增实测或签收。

### 2026-12-21 · stage: new · PLAN-1419 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-01）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `7b75c8372690623b8e0671bff020027e13c9877c836c7e116290164525f607ad`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W、B07-A、C03-A、C04-A、C05-A、C06-A、C07-A、B08-A、B09-A、D05-A。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

**2026-12-22 · [排期同步](../../design/strategy/v06-m3-m35-execution.md)**　Win 收 1418 与 OS-109 的同一 OS-108 候选后签 M3。五款首发范围不变，非首发 89 行交 M8 完成后。M3.5 的 OS-111 与 1420 独立，不要求 1419 和 1420 相互等待。 本次未执行，既有验收要求与进度不变。

### 2026-12-23 · stage: handoff · from PLAN-1418（J01 送交记录；1419 仍 `drafting`，非 J03 接收确认）

- **送交方与凭据**：PLAN-1418（J01 语言候选签收）已按其用户交付授权完成独立复审 final pass 并合入归档。可核验文件：`docs/reports/plan-1418.md`、`docs/reviews/plan-1418.md`（Review 文件 SHA-256 `46bed3f826554f5a21220e40c545ce3e4cb4c1fc1941d1138e5125b640897663`）、归档计划 `docs/plans/archive/1418-m3-language-candidate-acceptance.md`（frontmatter `status: archived`）。复审绑定 `reviewed_commit=efd7f857650f0276f248dafe572b8552cd0126e7`（Review 提交 `14923c75b37375a391a3d68ac06720a0388b1070`），经 `97e2fb4d0c5352cf2754506f7f468b0fc3a355e4` FF 落主为 master 祖先；被测代码提交 `e8fbe95a9e78b7f9b661f975b921f305cfa050dc`（Windows `source_state=89c59038b9646d2b5d79a7a0ac1f4767ebe65fd58bece0bfcbb8287e5a182cd0`）与 merge 并集提交 `97e2fb4d0c`（`source_state=115de8cc57128cb54c1b12006d069e9abb0163dce427924f47b44b52c230012b`）。依赖 auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。
- **供 1419 §5/§6 核收的 J01 结论与边界**：
  1. **分母与 Aunix 原生终态**：`language.suite.ad` 3,104 检查（AV RUN 753、AC `ac-direct` RUN 636 + SKIP 115、A2R RUN 670；A2PY/Gen1 不混入）。Aunix 同代 x86-64（代际 `/nix/store/rig5byqhf47sgywip89qxqxb13adjyc5-nixos-system-nixos-26.05.19800101.dirty`）12 语言批最终轮 **2059 PASS / 0 FAIL / 115 SKIP**（2,174 唯一键无漏无重）、stdlib **17/17 PASS**；`lang-12` round 1 一例 `torch-lr-computed` 冷 torch 墙钟首败原报告保留并经 round 2 同输入重放通过（官方 `compare` `verify_replay` 核验）。四项负控（错修订、错 manifest 摘要、运行库篡改 exit 2 拒于输出前；oracle 14→15 exit 1 真 FAIL）与 V-05 缺实测/换运行库摘要拒签门均实证有效。仅 W（Windows）单制方，未做 Spark S 双制方对照。
  2. **CG-02.1 · Windows AV 非整组全绿与范围裁定**：Windows AV 单次整组 `gate_passed=true` **未取得**（最佳整组 752 PASS + 1 ERROR；merge 并集轮 751 PASS + 2 ERROR），均撞 OPEN 债 `D-1129-04`（owner：AV 执行预算，墙钟预算含 torch 导入，预算/用例未改）。T-07 独立复审作出**范围裁定**：按同一 `source_state` 逐键 PASS 并集（AV **753/753**，隔离补足 1～2 键）认定 1418 AC-02 满足；原组 FAIL 与 `D-1129-04` 未转绿。请 1419 在其 AC-03 联签裁定时复核此边界。
  3. **CG-02.2 · D06 钉版与实测差额（CG-01 结论）**：D06 最新冻结为 `d06-r05`（`auto-os/docs/reports/plan-109-freeze.json` SHA `9bc0fa22…`），其 `sources` 与 `d06-r03` 完全相同，`auto-lang` 仍钉 `6766cd8286`（附注标签 `keep/d06-r03-source` 可解析）。`6766cd8286` 到实测 `e8fbe95a9e` 有 **14 个 `.rs`（10 非测试源码 + 4 测试源码）**差额，语料/`Cargo.lock`/`scripts` 零 diff；`ace-av` 2625 PASS 覆盖 AV 缓存差额、`ace-facade` 253 PASS 覆盖宿主脚本 `project_script.rs` 包。J01 未改 D06 冻结文件；D06 若需重钉新源，请 1419 会同 D06 责任方裁定并只补验受影响范围。
  4. **CG-02.3 · 到期批量回归**：`.last-batch-regression.json` `covered_commit=3d0aafb620`（PLAN-1400，`cargo t all` 35 invocation PASS / 1,674 executed / 14 excluded）距实测提交 **58** 提交、距 `97e2fb4d0c` 亦 **58** 提交（至本交接条目写定时 master 已更多，1419 执行前按实重算）。1418 非 10 倍数未跑 `cargo t all`，按 V-05 移交 1419 V-04 在主检出单实例核占用后执行。
  5. **CG-02.4 · J02 裁定移交项与持有材料**：已读用户 2026-12-23 在 OS-109 的具名裁定（`auto-os` `docs/plans/archive/109-m3-installed-system-acceptance.md` §9）：`OS109-CONFIG-THEME-READBACK`、`OS109-CONFIG-SYSTEM-INFO-EMPTY` 两 OPEN 债，及本机不可测/契约阻断/未验受阻项（`OS109-HANDOFF-OPEN-ITEMS`）具名转交 PLAN-1419，**J02 归档不等于安装态全绿**（`OS109` `d06-r05` 已闭环原 `OS109-CONFIG-FRESH-USER-NO-DEFAULTS`）。J02 另有约 5.0 GiB 具名持有材料原条款注明待 PLAN-1418/PLAN-1419 签收后释放：J01 本案签收现已完成，释放核对留 1419/J03 按其持有条款执行（本案不删他仓持有物）。
  6. **排期文件更新归属**：按用户 2026-12-23 裁定③，`docs/design/strategy/v06-m3-m35-execution.md` 本案未改动（该文件工作区另有他人未提交修改，其 1418 链接待 1419 统一更新）；M3 路线总表 J01 行与 `roadmap-v0.6.md` 的 J01 状态/归档链接已由本案更新，并明确保留「J03 联签待 PLAN-1419」。
- **接收状态说明**：本条为 J01 送入 1419 §9 的可核验交接记录，接收安排引用用户 2026-12-23 关于 J01/J02 汇入 1419 与 OS109 项转交 1419 裁定的既有裁定，以及本案用户「完成计划1418」交付授权。**1419 已于 2026-12-23 开工进入 `executing`**，以下为开工裁定与执行记录。

### 2026-12-23 · stage: work · PLAN-1419 r2 · 用户四项联签裁定与开工登记

- **用户裁定（2026-12-23，授权执行 PLAN-1419）**：
  1. **AV 记账口径（`D-1129-04`）**：接受 1418 同一 `source_state` 逐键 PASS 并集（Windows AV 753/753 + Aunix x86-64 终轮 753/753）作为联签口径；保留 Windows 单次整组原判 `FAIL`（最佳 752 PASS + 1 ERROR；merge 并集 751 PASS + 2 ERROR），`D-1129-04` 保持 OPEN，绝不改标整组绿。
  2. **D06 冻结源（14 个 `.rs` 差额）**：维持 `d06-r05`（`auto-os/docs/reports/plan-109-freeze.json`）不重冻；联签清单双列 D06 钉源 `auto-lang=6766cd8286`（`keep/d06-r03-source`）、J01 实测/落主 `e8fbe95a9e` / `97e2fb4d0c` 与 14 `.rs` 审计依据（10 非测试源码 + 4 测试源码；语料/`Cargo.lock`/`scripts/` 零 diff）。
  3. **OS-109 转交项**：有条件联签 M3。全部转交项（`OS109-CONFIG-THEME-READBACK`、`OS109-CONFIG-SYSTEM-INFO-EMPTY`、`OS109-HANDOFF-OPEN-ITEMS`、`OS109-RQ-EXPAND-CLOSES-WINDOW`、`OS109-EXPLORER-CWD-IGNORED`、`OS109-LAUNCHER-LIST-IGNORES-PACKAGES-ROOT`、`OS109-SECOND-ACTIVATION-NEW-INSTANCE`、`OS109-BARE-ROLLBACK-HOSTNAME`、`OS109-OBS` ①–⑬）保持 OPEN / UNVERIFIED / BLOCKED，绝不记通过或改称批准差异，带具名债务清单交 M4/各责任仓。
  4. **OS-109 持有材料（约 5.0 GiB）**：T-07 收尾仅保留 `d06-r05` 发行制品（`auto-os-distro/iso/936e5b7b…` 与 `auto-os-distro/r05`，约 4.3 GiB）作 M3 交付/回退基线，守卫核验后释放其余过程证据（`auto-os`、`tools`、`vm/shots`、空 `vm`）。
  5. **边界**：状态表 `v06-m3-m35-execution.md` 已单独提交于 `73cafd8f87`；不建 M3 阶段标签（报告仅列拟定目标，待另获授权）；不发布正式 `v0.6`；不 `git push`；保留主检出其余未提交文件。
- **专树与材料根**：`D:/autostack/.wt/lang-1419/auto-lang`（分支 `plan-1419-dev`，基面 `master@73cafd8f87`）、同组 `D:/autostack/.wt/lang-1419/auto-down`（detached）；材料登记 `D:/autostack/plan-artifacts/plan-1419/auto-lang/`（已写入 `.retention/policy.json`）。
- **T-01 · 50 主项清点（V-01，2026-12-23）**：`audit_t01_50_items.py` 实核 A 24 / B 10 / C 7 / D 6 / J 3 = **50 主项**，49 项前置计划全部 `status: archived`（文件存在且逐项记录 SHA-256），B10（PLAN-1378）仅计 1 次，C08～C10 未入选（M8 后），C01 范围 doc（`m3-release-app-scope.md`）核实首发五款（Notes、Explorer、AutoTerm、Launcher、Settings）及 Counter 平台样本。副本负控 5/5 通过（`intact` rc=0、删 C04 rc=1、重复 B10 rc=1、篡改 C03 摘要 rc=1、`restored` rc=0）。输出 `t01-inventory.json`、`t01-neg-controls.json`。注：`bash` 在本机指向 WSL，`new-wt-group.sh` 生成 `/mnt/d/...` gitdir 后已用 Windows `git worktree repair` 修正为 `D:/autostack/...`（`auto-lang` 分支 `plan-1419-dev@73cafd8f87`、`auto-down` detached `@63299e3fd2`）。
- **T-02 · 13 仓候选与 D06/D04 核验（V-01，2026-12-23）**：`audit_t02_repos_and_d06.py` 核 `plan-109-freeze.json`（SHA `9bc0fa22…5c16`）、`check_d06_candidate.py` 实测 `rc=0`（`apps: 6, payload_files: 35, index_sha256: bbbede5c…6db50, rollback: 22 D04 inputs match SHA256SUMS`）；`r03` 与 `r05` 的 `sources` 差异 `{}`。双列 `auto-lang`：`d06-r05` 钉 `6766cd8286`（`keep/d06-r03-source`），J01 实测 `e8fbe95a9e`（14 `.rs` = 10 非测试 + 4 测试；语料/`Cargo.lock`/`scripts/` 零 diff），J01 落主 `97e2fb4d0c` → 当前 `master` `73cafd8f87` 唯一代码 diff 为 `M crates/syntax-runtime/src/edit/mod.rs`（提交 `17617e9745`/`73492d8996`）。D06 权威发行仓 `D:/autostack/auto-os-distro@936e5b7b3d`（另注旧检出 `E:/AutoOS/src/auto-os-distro@1097f41c9e`）。副本负控 3/3 拒收（换 `flake.lock`/Counter ELF/pack 摘要均 `rc=1`）。输出 `t02-repos-and-d06.json`。
- **T-03 · J01/J02 逆查与 10 交接键（V-02/V-03，2026-12-23）**：`audit_t03_j01_j02.py` 核 `language.suite.ad` SHA（`93906970…c66cc`）、`plan-1418` 复审 SHA（`46bed3f8…7663`）、三端锚点源码（`1078`/`1085`/`1089` SKIP）及 `plan-109` 盘上收据 **25/25** 齐全（missing `[]`）。V-02 负控（换 ARM64/SKIP 改 PASS/错修订）与 V-03 负控（删 `R03`/Live ISO 替安装态/SSH 替 GUI）均全拒（rc=1）。10 交接键（`1413-W, B07-A, C03-A, C04-A, C05-A, C06-A, C07-A, B08-A, B09-A, D05-A`）逐键审计落盘 `t03-handoff-10-keys.json`，全部开放/未验/不可测/受阻项按裁定 #3 保持原态。
- **T-04 · 批量回归、ACE 增量与各仓复审（V-04，2026-12-23）**：
  - 主检出单实例 `cargo t all`（`master@73cafd8f87`，距 PLAN-1400 `3d0aafb620` **76** 提交；`source_state == prepared_source_state = 96ddd97e75…789c`）：prep **`1071.748s`**（exit 0，`prepared.json` SHA `0f9d3eef…93c0`），run **`133.182s`**（exit 1，`results.json` SHA `294642c5…1a5`，`gate_passed: false`）。**34/35 调用 PASS，1 FAIL，1,676 executed，14 excluded**。唯一失败为 `auto-test-cases+case-pilot`（37/43，6 项 `aac_baseline::tests::v01..v06`）：提交 `7fc2f7dd76` 更新 `docs/design/strategy/aac-delivery-roadmap.md` 后未同步 `crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv:4` 的 `sha16` 钉（`788A30D4072F37B0` → `ec482bccd7d5ba0dd768d994c3f8260ec5e8c5fb0e6c7b8bcead6cb088fddab9`）。零语言/运行时/产品代码回归；按 Option A（PLAN-1370 先例）保留零代码修改，在 `KNOWN-DEBT-AND-RISKS.md` 新立 OPEN 债 **`D-BATCH-1419-AAC-ROADMAP-PIN`** 并更新 `.last-batch-regression.json`（不冒充全绿）。
  - 专树 `lang-1419` 补跑 `97e2fb4d0c..73cafd8f87` 唯一代码差额 `crates/syntax-runtime/src/edit/mod.rs`（`17617e9745`/`73492d8996`）涉及的完整固定组：prep **`1368.913s`**（exit 0，SHA `e44b9a40…779`），run **`19.493s`**（exit 0，SHA `b95fa8b5…23d`，`gate_passed: true`，同一 `source_state` `96ddd97e75…789c`）：`ace-syntax` **185/185 PASS**（4.603s，excluded 0）、`ace-source` **1449/1449 PASS**（14.855s，excluded 1）。
  - 各仓独立复审审计（`audit_t04_reviews.py`）：22 项中 20 份独立复审文件在盘（`t04-reviews-audit.json`），其余 2 项（`OS-102`、`UI-261`）已核实内嵌于各自归档计划 §9 复审段。
  - Windows 未跑 Linux/WSL 或 `ace-perf` 压力档；未改任何测试期望、预算或夹具。
- **T-05 · stage: work · PLAN-1419 r2 · outcome: execution_done · next: review（T-06）**：
  - V-05 副本负控 `audit_t05_v05_controls.py` 5/5 通过（`intact` rc=0、换 `auto-os-config` 提交 rc=1 仅撤销 `J02-C07` 复用 6 项、换 `auto-os-distro` `flake.lock` rc=1 撤销 6 项复用 `J01`、撤 `auto-os` 复审 rc=1、`restored` rc=0；`t05-v05-controls.json`）。
  - 交付报告已提交于专树 `D:/autostack/.wt/lang-1419/auto-lang` 分支 `plan-1419-dev`，**`reviewed_commit = 95819227b73e1eaaede955b8c95283250ba358ba`**（工作区干净；基面 `master@73cafd8f87`，`auto-down` detached `@63299e3fd2`；零产品代码改动，仅新增 `docs/reports/plan-1419.md`）。
  - 验收覆盖：AC-01（T-01/T-02）、AC-02（T-03）、AC-03（T-04/T-05；batch 34/35 诚实记债 `D-BATCH-1419-AAC-ROADMAP-PIN`，`ace-syntax` 185/185 + `ace-source` 1449/1449 PASS）。阶段标签未创建、正式 `v0.6` 未发布、未 push。
  - 待办门禁：T-06 独立复审（AC-04）→ T-07 合入、路线更新、归档与守卫清理（含裁定 #4 `plan-109` 部分释放并复跑 `check_d06_candidate.py`）。
- **T-06 · stage: review · PLAN-1419 r2 · outcome: final pass · next: merge（T-07）**：
  - 独立复审子代理 `plan-1419-reviewer`（新上下文，未参与实现/报告）在冻结 `reviewed_commit = 95819227b73e1eaaede955b8c95283250ba358ba` 完成 `/auto-plan:review`（`review_scope: final`）：正式复审 [plan-1419.md](../../reviews/plan-1419.md)（SHA-256 `7f2fc16c043163b85810713cdb7265e1451bcb5ae00922f4ec1bd5937ad82677`），文档提交 `review_record_commit = f6b7b158521739a26116413ea8f11eea1a86b0ab`（零代码改动）。
  - Approved semantic baseline（§§0～8，纯 LF，9,077 B UTF-8）SHA-256：`6c983a2148a23d09f149f3f6432d2860e6d8780d19ce3f250eb240fe6ffa89d7`。三项规范字段均 `[]`（SD: none）。
  - 非阻断注记 F-01：`plan-109/auto-os-distro/{iso/936e5b7b…, r05}` 实际盘上体积为 **`5,105,283,195 B`（`4.755 GiB`）** 而非报告估计的 `~4.3 GiB`；F-02：`audit_t05_v05_controls.py` `replace_digest_auto_os_distro` 错误文本打印 commit 而非 digest（rc=1 与传播范围均正确）。
- **T-07 · stage: merge / archived / cleaned（2026-12-23）**：
  - `master` 已 FF 合入 `plan-1419-dev`（`73cafd8f87..f6b7b15852`：`docs/reports/plan-1419.md` + `docs/reviews/plan-1419.md`），归档提交 `148bdb1c27`。三项规范字段 `[]`（SD 为空）。已更新 `v06-m3-delivery-roadmap.md`、`roadmap-v0.6.md`、`v06-m3-m35-execution.md`、`KNOWN-DEBT-AND-RISKS.md`（新增 `D-BATCH-1419-AAC-ROADMAP-PIN`）、`.last-batch-regression.json`（34/35）。未创建任何 `v0.6-M3*` 阶段标签、未发正式 `v0.6`、未 push。
  - **守卫清理（6 个目标 `wt-guard.ps1` 全 `clean` / `rc=0`）**：已移除 `D:/autostack/.wt/lang-1419/{auto-lang,auto-down}`、空组目录 `lang-1419` 及分支 `plan-1419-dev`（`f6b7b15852`）；已全删 `D:/autostack/plan-artifacts/plan-1419/`（**475 文件 / 213,202,819 B**）。
  - **裁定 #4 `plan-109` 部分释放**：已删 `auto-os`（112 文件 / 878,893 B）、`tools`（56 文件 / 86,913 B）、`vm/shots`（345 文件 / 229,280,279 B）及空 `vm/`，共释放 **513 文件 / 230,246,085 B**；仅保留 `d06-r05` 发行制品 `iso/936e5b7b…`（3 文件 / 4,426,298,294 B）与 `r05`（43 文件 / 678,984,901 B），合计 **46 文件 / 5,105,283,195 B（4.755 GiB）**。清理后复跑 `check_d06_candidate.py` → **`rc=0`**（`22 D04 inputs match SHA256SUMS`）。`.retention/policy.json` 已刷新。

## 10. 待澄清事项

发行仓与 auto-os 交 D06、J02 的正式编号和同版收据后，分别解除 T-02、T-03 的输入限制。若 C01 范围变化，由选版负责人明确取舍并重算分母。阶段标签名称与操作授权由发布负责人确认。
