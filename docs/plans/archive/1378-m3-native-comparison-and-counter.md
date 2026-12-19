---
plan_id: PLAN-1378
status: archived
feature_name: M3 W5 B10 · 直接 AC 同源对照与 Counter 桌面调查
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/auto-ac/language-native-lane.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1378] M3 W5 B10 · 直接 AC 同源对照与 Counter 桌面调查

## 0. 变更摘要

按 x86-64、ARM64 分表。用同一源程序在专用 Aunix 对照 AV、直接 AC 和 A2R 的功能与成本，再调查 Counter 桌面直接 AC 能到哪一步。交付可复建的比较记录与桌面边界。

## 1. 目标

控制台三端均有真机结果和成本数据。桌面能运行时用真实事件比较，缺能力时交第一处可复现阻断、所需接口和复验方法。M3 产品发布仍采用预编译 A2R。

## 2. 架构方案

复用 1377 的 Windows 制备与 Aunix 验包。用 `scripts/ace_linux_suite.py::run_hello` 中真实参数跑 ABC runner 与两个 ELF，再用语言 Case 核业务值。桌面沿受检选择、guest 装载、宿主 ABI、业务 dispatch、界面反馈逐级核实。

## 3. 技术栈

Windows 交叉构建、原生 Aunix Linux x86-64、COSMIC/Wayland、计时与进程资源统计。外仓 AutoUI、AutoMan、AutoOS 只读取证。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[B10 主排期](../../design/strategy/v06-m3-wave45.md#b10)、[规范总览](../../specs/overview.md)及[B01 §7](../../../../auto-ui/docs/specs/runtime/linux-entry-and-packaging-decision.md)、[B05](../../../../auto-os/docs/specs/release/linux-app-launch.md)、[首批路径](../../design/strategy/v06-m3-wave3.md#acceptance)。规划基面 `bd3845a36f`，实测另记采用提交。

B01 留有静态 musl 控制台与动态 GNU 桌面的差异。`../auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs` 的 `BridgeEngine::Ac` 受 Windows 条件限制，受检入口有 `guest requires Windows` 分支。`ace_ac_guest.rs` 使用 acmod_load 和 .acmod.dll。开工时在实际采用版本复核是否已有后继路径。

**前置与分工**　样本盘点可先做。控制台接 1377 早交的制备修复，用本案干净专树重制。最终复验采用 A09 同版输入。桌面接 B07、C02、C03 与同版宿主、包和服务证据，缺 W3 产品结果时保留待验，不得把调度延误报为 AC 技术阻断。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先判同源，再采成本

1. 核 `crates/native/tests/cases/linux_hello.at` 到包内 hello.at 的字节。AV 绑定 hello.abc、av-owner.txt、mn-linux-av-runner 和 guest 身份。AC 绑定 hello-ac.elf，A2R 绑定实际生成 Rust、rustc 命令及 hello-a2r.elf。逐项核 manifest.generated 的 ready 状态与完整摘要。已有 A2C 行保留来源，单列。
2. 补 `av.parity.1078.baseline-value` 和 `av.parity.1085.multifile-call`，核 14 和 42。前者可用 2+3×5=17 的独立副本确认输入敏感性。后者要追踪 lib.at。使用原三端入口分别判定，不能把退出 0 当 42。若 1377 已有同版语义记录可复用，实际成本须在本轮同一环境量取。
3. 对制备命令按公共工具、AV 编译、AC 生成与链接、A2R 发射与 rustc 列耗时。核 `manifest.json` 的 commands 及同级准备目录。若某工具合并多个阶段无法拆分，报告实际可量边界并单列共享时间，不把同一总时长复制三份。区分清洁构建、工具缓存与热运行，禁止清除他人缓存。

### 5.2 建议的可复验测量

采用独占窗口，记录机器、CPU、内存、内核、虚拟化、负载与缓存状态。以 hello 为必测成本样本。建议每端保留首次和五次热运行，轮换 AV→AC→A2R、AC→A2R→AV、A2R→AV→AC，逐次留原数、中位数和范围。样本方案可随环境说明调整，不设新的性能门槛。

| 指标 | 测量边界与防误判 |
|---|---|
| 启动和执行 | 再用验过的真实子命令，单调钟从生成进程前到首个业务输出、到退出收尾。分别记两项。无可观察首输出只报端到端。排除传输和验包脚本外层开销。 |
| 内存 | 在目标机用可用的进程统计工具核单个子进程峰值 RSS 与单位，例如 GNU time 的 %M。AV 含 runner。若量全进程树另列方法和共享进程，不将各进程峰值相加。 |
| 体积 | 文件字节数独立列 ABC/ELF、必须的运行器、provider、资源、共享依赖和完整交付总量，按路径与内容去重。排除测试框架和日志，保留是否 strip 等差异。 |
| 可信性 | 每次均核真实业务结果、退出和双流。计时工具输出独立文件。失败样本保留原始数值和原因，不能纳入成功分布。 |

拟在本案材料目录写小型测量夹具，复刻 `run_hello` 的 argv、cwd、环境、截止和回收约定。先用故意错值确认判定器有效。若统计工具缺失，采用可验证的等价观测并说明局限。最终在 §9 保留可复建方法、原数与汇总。

### 5.3 Counter 桌面调查

查 `../auto-ui/examples/ui/002-counter/src/front/app.at`，冻结真实输入、主题依赖、工具、包摘要和宿主类型。独立窗、独立 RQ 分列。在相同图形会话从 0 开始，ArrowUp 得 1，点击加号得 2，重开回 0。若有只改 Inc 的变体，核键盘和按钮分别为 2、3。由事件处理者与可见结果共同证明执行后端。

从 B07/C02 已验证入口确认选择请求实际到达目标。顺查显式 AC 选择、模块生成、Linux 载入、ABI 表、挂载与 dispatch。遇阻先留入口参数、源条件、原始拒绝或构建诊断和最早不能通过的层，列尚未到达的层与修复后复验条件。没有公开入口时从调用链和构建条件证明可达边界，禁止编造 CLI 参数。可达 GUI 时量首次可见帧和同一事件到可见状态的时间，核关闭、失联与旧实例回收。

### 5.4 双架构同源对照（r2）

按 [Design 83](../../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。原 Aunix x86-64 的控制台三端与桌面调查保留。在 §9 复制一张独立的 Spark ARM64 表，记录宿主、同源哈希、实际 CPU、ABI、缓存、窗口后端与工具。已具备的 AV/A2R 路径先接 1383。若同版直接 AC 已由 S3e 提供，按 §5 在同一 Spark 上重验三端。未具备时交 S3e 原样本、测量边界和未验栏，由 S3e 在 M3.5 内闭合。X11 和 COSMIC/Wayland 分开，禁止把环境差异解释为单一后端加速。缺 Spark 不阻断 M3 的 x86 对照。

**合入交接**　供 J01 复核语言成本、M5/M6 接装载与宿主边界，M8 重测应用。只记录证实的桌面能力，不签发桌面 AC 发布。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../../design/strategy/v06-m3-wave45.md#b10)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 给出同源静态样本、执行身份和成本范围 | 分开制备和运行 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/language-native-lane.md` | 补当前可比较入口和桌面第一阻断或已达能力 | 避免外推 GUI 支持 | AC-03 |

## 6. 测试设计

**work 已执行 T-01～T-05；T-06/T-07 待办。** 2026-12-19 的 V-01、V-02、V-03 是实跑证据；V-04、V-05
是静态调用链与合成副本负控，GUI 正控仍待验；V-06 的 ARM 未验栏与 S3e 交接已列，A09 最终采用候选未定。
review 独立复核，merge 核冻结输入与适用并集；§5 的完整路径及精确值仍是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 同源 hello 三路与非零标量例 | hello 退出 0，stdout 为 Hello, world! 加 LF，stderr 空，AV guest 成功。另核 14 和 42 | AC-01 |
| V-02 | 源或二进制替换副本与改值 17 | 错误包身份在执行前拒绝，合法重制输入的原 14 预期不能误过 | AC-01 |
| V-03 | 同机重复、轮换顺序与独立工具输出 | 启动、端到端、进程峰值、体积和构建边界有单位、原始样本与环境 | AC-02 |
| V-04 | Counter 原应用、已有变体及两类窗口 | 核实际引擎、事件变化、回收。AC 若阻断则只签到首个可证实层 | AC-03 |
| V-05 | 将 A2R 产物或控制台记录放入 AC 桌面比较副本 | 身份或场景检查必须拒绝错误归属，缺实证不得报桌面耗时 | AC-03 |
| V-06 | 将 Spark 的 A2R 记录配对 Aunix 的 AC 时间，再换回同机三端 | 跨机比值不得作为后端结论。两平台独立列值或保持未验 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1378` 和独立新轮次 `$P`。取 1377 确认的 `$zig` 和 `$elfLinker`，在本案独立目录重制。UI 代码从实际采用检出只读核对，预设 `$uiRoot` 为该绝对路径。

```powershell
git rev-parse HEAD
git -C $uiRoot rev-parse HEAD
rg -n 'guest requires Windows|AcGuestEngine|acmod_load' "$uiRoot/crates/auto-ui-runtime/src/ui"
rg -n 'ArrowUp|Inc|onclick' "$uiRoot/examples/ui/002-counter/src/front/app.at"
python -B scripts/prepare_ace_linux.py --out "$P/compare" --zig $zig --elf-linker $elfLinker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
if ($LASTEXITCODE) { throw 'return preparation finding to 1377' }
Get-FileHash -Algorithm SHA256 "$P/compare/manifest.json"
```

获准的原生目标机先验证包。`SCOPE` 为本案远端绝对路径，`REV` 和 `SHA` 来自独立制备记录。业务计时另跑 §5.2。

```bash
set -eu
b="$SCOPE/compare"
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$SHA" --out "$SCOPE/check-hello" --stage hello
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$SHA" --out "$SCOPE/check-language" --stage language
```

桌面先核 W3 实际入口，A2R 安装态沿 `ui-desktop --launch-installed counter --render-mode independent`，再用 `--render-mode rq` 和独立 RQHost。AV 用已验证的同版开发入口。Windows 禁跑 Linux/WSL。对照工作无产品代码修改时按实测和来源核验。制备、应用或宿主问题回责任案。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 三端真实业务来源明确，正负控有效。 |
| AC-02 | work | V-03 可按原始样本复算，成本差异有测量边界。 |
| AC-03 | work | V-04、05 桌面证据可定位到真实业务或首个阻断，准确区分未验。 |
| AC-04 | review | 独立核一轮原始命令、结果、成本计算和一次错误归属负控。 |
| AC-05 | merge | 采用提交与 A09 一致，交 J01 和 M5/M6，未签超出证据的能力。 |
| AC-06 | work | 已有 x86 三端结果与 ARM 对照各有来源，缺口已交 S3e，桌面和控制台边界清楚。 |

## 8. 执行步骤

预定 `plan-1378-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1378/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1378/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 取 B01、A01、A09 与公开入口现状，列三端样本和 GUI 候选身份（V-01、04，AC-01、03）。
- [x] T-02 · work · 接 T-01、1377 的小包路径，制备并在原生目标机做三端正负控（V-01、02，AC-01）。
- [x] T-03 · work · 接 T-02，在互斥窗口采集成本原数并复算中位数，核工具开销（V-03，AC-02）。
- [x] T-04 · work · 接 T-01、B07、C02、C03，验证桌面调用链，保留具体阻断或 GUI 数据，做错误归属控制（V-04、05，AC-03）。
- [x] T-05 · work · 接 T-03、04，按最终候选复核输入变化，整理对照与重验条件（V-01～05，AC-01～03）。另按 §5.4 提交双表与缺口接收人，保留 B10 x86 原门（V-06，AC-06）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1378 r1 · outcome: pass · next: work（可先核样本与宿主来源，实测分阶段接件）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1378 r2 · outcome: pass · next: work（样本可先准备，ARM 数据可分阶段加入）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-19 · stage: work · PLAN-1378 r2 · outcome: T-01～T-04 work evidence complete; T-05 partial · worked in `D:/autostack/.wt/lang-1378/auto-lang` / `plan-1378-dev` (doc HEAD `5f67cc1b58`; test-code freeze `12b0d32d6128e77fc8a72d7fa91de1e137d0e555`) · evidence root `D:/autostack/plan-artifacts/plan-1378/auto-lang/r1/`.

**T-01 / 样本与身份**　1377 T-05 handoff `.../plan-1377/auto-lang/t05/handoff-to-1378.json` SHA-256 `7e086aee0a6bcb4ef2a5466abdcf108248334e9cf1e616ec3bcbb631253a2714` 已接收（回执 `r1/derived/receipt-to-1377.json`, SHA-256 `d1cb847a1a5c692d73d1f36353cb42fac9a7f25eefb4105025146cd51d25b62e`）：其 tested candidate 为 `9dc0f8c675`，带后置 admission 修复的 workspace head 是 `12b0d32d61`；`git diff --name-status 9dc0f8c675 12b0d32d61` 只有 `scripts/ace_linux_suite.py` 与 `scripts/tests/test_fixed_groups.py`，没有运行库、语料或预期变化。故在本案干净新树 @ `12b0d32d61` 由既有冻结工具重制小包：`python -B scripts/prepare_ace_linux.py --zig D:/soft/zig/zig.exe --elf-linker .../plan-1377/auto-lang/before-01/tools/elf-linker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call --out .../r1/compare`；exit 0，外层 388.652671 s，产出 `/3` 包、20 文件 / 487,372,410 B，`manifest.json` SHA-256 `715116bf46b760d3e655a8d05cab7f2aae5378a5bcaebfd10bede14aad09827d`，全部 20 项文件摘要匹配；锁 `f5eecabe…24c1`；rustc/cargo `1.98.0`、Zig `0.15.1`（`6b48a3a3…34b5`）。`hello.at` 与 `crates/native/tests/cases/linux_hello.at` 均 46 B / SHA-256 `b29d31de6b066fec63858623e53343cf9eb66d0353188ad281a55f74cf192721`；`generated` 中 AV/AC/A2R/A2C 均 ready；A2R fileset manifest `e5134ebe…446` 与 A2C `002958f0…553` 实算相等。A2R 生成 Rust 的 `generated.rs` 明示同源 `b29d…`，3 个 fileset 成员逐一匹配；实际编译命令为 command[12] `rustc --edition 2021 --target x86_64-unknown-linux-musl ... -o hello-a2r.elf .../a2r/main.rs`，exit 0 / 0.472201 s，ELF SHA-256 `c24c3758…a414`；AC ELF `hello-ac.elf` 2,376 B / `11877c66…`；AV `hello.abc` 305 B / `130a2b85…`、owner `m_src`、runner 26,266,480 B；A2C ELF 2,622,992 B / `ded6c29d…` 单列。身份汇总 `r1/derived/identity.json` SHA-256 `7f235a89…457`。

**T-02 / 正控与 V-02**　整包 SCP 至 Aunix `/home/visus/plan-artifacts/plan-1378/auto-lang/r1/compare`（13.712044 s；远端 manifest 摘要 `715116bf…827d` 相同）。以目标机 Python 3.13.15 执行 plan §6：`--stage hello` exit 0，4/4 PASS（av/ac/a2r/a2c；每路 exit 0、stdout 精确 14 B `Hello, world!\n`、stderr 空，AV guest outcome success/entry 0；`work_leftovers=[]`）；`--stage language` exit 0，6/6 PASS（1078：AV=14、AC exit=14、A2R exit 0/stdout `value:14\n`；1085：AV=42、AC exit=42、A2R exit 0/stdout `value:42\n`，lib.at 同在行内；0 FAIL/SKIP，`work_leftovers=[]`）。主要原始输出在 `r1/remote-evidence/check-hello/result.json` 与 `check-language/result.json`。V-02（`r1/remote-evidence/controls/controls-report.json`）：错 revision、错 manifest SHA、未重绑改源 `hello.at`、未重绑换有效 ELF `hello-ac.elf` 均 exit 2、输出目录不存在、stderr 分别为 `revision/ABI/profile mismatch`、`missing or changed Linux bundle manifest`、`missing or changed hello.at`、`missing or changed hello-ac.elf`；合法重绑 17 值副本——AV source_text `2+3*4→2+3*5`（新 manifest `7ece3082…`）与 AC 静态 ELF 哨兵替换（803,808 B / `8da35678…`，新 manifest `94a425cc…`，注明不是生产 AC 编译）——均被准入并执行后 exit 1 FAIL，`exit mismatch: expected 14, actual 17`，其它 PASS 不混入；原 manifest `715116bf…827d` 全哈希复核未变且重新 admitted。`r1/tools/run_controls.py` SHA-256 `9f5f5c07…`。

**T-03 / V-03 成本原数与边界**　无其它编译/重负载进程，Aunix NixOS 26.05 / Linux 6.18.57 x86_64 / VMware；报告 CPU `13th Gen Intel(R) Core(TM) i5-13600KF`（可见 4 逻辑 CPU），MemTotal 8,133,764 KiB，观测前 load 0.03/0.08/0.05，uptime 86,455.52 s，XDG 用户会话存在但无 Wayland 显示。因先做过正控，首次样属于热页缓存，不称冷缓存、未清缓存。每端 1 首样 + 5 热样；热序依 AV→AC→A2R、AC→A2R→AV、A2R→AV→AC、AV→AC→A2R、AC→A2R→AV。首次（`first_stdout_ms/e2e_ms` ms；RSS KiB）AV `0.820685/1.158117;4744`，AC `0.234391/0.252671;392`，A2R `0.251087/0.279741;392`；全部 18 个计时样与 18 个 GNU time 样均真业务正确（每样 `expected_stdout_ms` 与 `first_stdout_ms` 相同，原字段见 `measure.json`）。五次热样 first_stdout_ms：AV `[0.543530,0.747802,0.557718,0.545044,0.954563]`→中位 `0.557718` 范围 `[0.543530,0.954563]`；AC `[0.228888,0.243430,0.220482,0.273267,0.379372]`→`0.243430 [0.220482,0.379372]`；A2R `[0.252694,0.274629,0.267468,0.358445,0.427271]`→`0.274629 [0.252694,0.427271]`。五次热样 e2e_ms：AV `[0.704819,0.975218,0.715528,0.705081,1.239450]`→`0.715528 [0.704819,1.239450]`；AC `[0.247319,0.298037,0.238058,0.296044,0.410163]`→`0.296044 [0.238058,0.410163]`；A2R `[0.278593,0.302651,0.295426,0.396377,0.467149]`→`0.302651 [0.278593,0.467149]`。每样独立跑 GNU Time 1.10 `%M`（`/nix/store/02b6…-time-1.10/bin/time`, SHA-256 `2502b468…58ce`，单独 `-o` 文件）：AV 热 RSS `[4744,4744,4744,4872,4872]` KiB 中位 `4744`；AC/A2R 各五样均 `392` KiB（392×1024=401,408 B）；AV 含 runner，未加总进程树。方法首败已保留：`r1/remote-evidence/cost/measure.json` 的 Python `os.wait4().ru_maxrss` 对每端都返回 27,452 KiB（对 2,376 B AC ELF 显然非其自身峰值），已在 `r1/derived/rss-method-correction.json`（`603fc247…`）排除且未进入任何分布；判别探针 `r1/derived/rss-method-probe.json`（`6824f57c…`）显示 wait4 对三命令同为 15,280 KiB 而 GNU time 为 11,748（Python）/392/392，故以 GNU time 为准。计时脚本、原数及环境在 `r1/remote-evidence/cost-v2/measure.json`，汇总 `r1/derived/cost-summary.json` `8b71155e…`。体积：AV 闭包 26,266,790 B（ABC 305 + owner 5 + runner 26,266,480）；AC 2,376 B；A2R 6,122,920 B；A2C 单列 2,622,992 B；主三端路径去重并集 5 文件 / 32,392,086 B，含 A2C 为 6 / 35,015,078 B，20 个文件 SHA 各异故内容去重同值；完整 prepared manifest（非 delivery）20 / 487,372,410 B。四个可执行体 ELF64 x86-64 `EXEC`、无 `PT_INTERP`/动态段（静态 musl，无共享依赖）；均有 `.symtab`，A2R/A2C/AV runner 另有 `.debug_*`，AC 无 debug 段；未宣称 strip。完整 `r1/derived/sizes.json` `36a8feff…`。制备命令（`manifest.commands` 29 条，和 386.777296 s，外层 388.652671 s，差 1.875375 s）：公共工具/身份 1.966519；AV runner 编译 27.525432；AV+AC 共享 hello 生成（`linux-text.o`+构建/执行 `ace-linux-hello` 同产 ABC/owner/AC ELF）67.651966；A2R emit 0.167567 + rustc 0.472201；A2C 附加 0.137458；共享 `a2x-worker` 构建 47.961320；`av-repl` 47.672658；语言语料/测试工具 193.222175。共享命令不复制给多端；顺序命令在已有 target 缓存上，不称清洁 per-lane。`r1/derived/build-scope.json` `809e18bb…`。

**T-04 / V-04 桌面第一阻断（静态，未签 GUI）**　只读冻结 `auto-ui@354983f877501c55335c2d0c9824d74d5348ed27`、`auto-os@0d30af3bbcd8a3ac718106f919935a143f9c2728` 与语言候选 `12b0d32d61`，反证表 `r1/derived/desktop-finding.json` SHA-256 `52cd6fc6…`。Counter 真实输入 `examples/ui/002-counter/src/front/app.at` 2816 B / `02a29bf0…c038`，`pac.at` 343 B / `4eb18e85…ef51`，主题包 `packages/themes` 的三个文件 `2e66212b…`/`329c2d56…`/`d691c961…`，五文件树 `7e0aaa4f…0d8b`；当前检出未找到只改 Inc 的变体（未找到 `count += 2/3`；普通 `+=1` 还见于 theme-lab 与测试夹具）。实际目标机观察（`r1/desktop-prereq-observation.txt`）：用户无 `WAYLAND_DISPLAY`/`DISPLAY`，`/run/user/1000/wayland-1` 不存在（用户 bus 存在；loginctl 有 visus user/manager 会话但没有活动图形/Wayland 显示），无 `ui-desktop`/`auto` 命令；当前检出无可引用同版 B07/C02/C03 结果（主检出 `67ddc6ab8f` 的 `docs/design/strategy/v06-m3-wave45.md` line 5 仍记它们需责任仓提供同版结果）。这些是未验环境/产品前置，不记 AC 技术阻断。静态链：B05 安装态 `ui-desktop --launch-installed` 仅接受 `engine=="a2r"` 和 `independent|rq`（`auto-os/host/desktop/src/linux_pkg.rs:16,19,253-257,683-687,930,993-1080`），无 AC 选择；候选 ACE `ui-desktop --ace-launch --ace-engine ac` 接受 `ac`（`ace_host.rs:41,50-67,175-198,208-253`, `main.rs:171-205`）后要求 `auto-ui-tool.exe`，给 `auto-ui-tool --internal-vm-exec-ace` 设 `AUTO_UI_ENGINE=ac`。选择后的首个技术阻断在 AutoUI：Linux 构建以 `cfg(all(windows, feature="ace-bridge"))` 排除 `ace_ac_guest`（`ui/mod.rs:158-161`），`BridgeEngine::Ac` 仅 `cfg(windows)`（`ace_node_desktop.rs:67-80`）；`require_guest_platform` 对非 Windows 的 `AUTO_UI_ENGINE=ac` 返回 `ace.desktop: ac guest requires Windows`（`ace_node_desktop.rs:3563-3571,3583,4540,4859`）。未到达的更远层：`acmod_load::LoadedModule` 为 `#[cfg(windows)]`，用 `LoadLibraryExW/GetProcAddress/FreeLibrary` 和 KERNEL32/BCRYPT PE 导入（`auto-lang/crates/native/src/acmod_load.rs:29,1268-1314,1362-1370`）；`ace_ac_guest.rs:4-8,429` 绑定 `.acmod.dll`；`acmod.rs:356-392,1104-1116` 写 `.acmod.dll`，无 Linux ELF64 `.so` 装载器、ABI 表、挂载/dispatch。**未运行** GUI，未观测到产品运行期拒绝；未签任何桌面 AC 耗时。V-05 `r1/derived/desktop-attribution-controls.json` SHA-256 `67b528db…`：把实际 A2R 控制台产物、实际 AC 控制台记录，以及把 A2R ELF 冒充 `.acmod` 的三份合成比较副本均被身份/场景校验拒绝（`all_negative_controls_rejected=true`, `desktop_ac_measurements_recorded=false`）；不得把控制台测量报告为桌面耗时。需要 M5/M6+UI 补 Linux AC 装载/ABI/宿主与 B07/C02 同版入口，随后对原 Counter（0→ArrowUp 1→点击+ 2→重开 0）与（若提供）Inc-only 变体（2/3），独立窗与 RQ 分列并用真实 COSMIC/Wayland 量首帧/事件到可见延迟和回收。

**T-05 / V-06 ARM64 未验栏**　x86 三端已由本案 `12b0d32d61`、manifest `715116bf…827d` 直接重测。ARM 只复用有来源的既成记录：`docs/reports/plan-1379.md`（DGX Spark, NVIDIA GB10 GPU, 20 logical CPU, Ubuntu 24.04.3, Linux 6.11.0-1014-nvidia aarch64, glibc 2.39, rustc 1.100.1, ld/readelf 2.42, X11 会话可用而 Wayland 未设, sccache 0.17.0）与 `docs/reports/plan-1383.md` / `docs/plans/archive/1383-m35-arm64-av-a2r-parity.md`（合入 `76526aa08`；AArch64 `e_machine=183`；1078 的 AV/A2R 14→17→14，1085 42→43；缺失/错件拒绝；明确不含直接 AC ARM64、GUI 和整套语料）。未得到 Spark 的同口径 hello 时间/RSS/体积原数，不能把 1383 功能 PASS 当成本；也不能把 1383/Spark 记录与 Aunix AC 时间配成跨机比值。`r1/derived/platform-and-arm64.json`（SHA-256 `a5e50cb2…b57f`）的验证器拒绝 Spark A2R + Aunix AC 的跨平台组合（platform/arch/host/source/target 混合等），接受换回同机 x86 的 AV/AC/A2R 三行（hello 同源哈希 `b29d31de…2721`，已修正早先误用的 1078 哈希）；列出 AV/A2R 功能已验但同口径成本未验、ARM 直接 AC 未交付（1390/1391/ S3e 接力）、X11/Wayland 分列和桌面未验，接收人为 S3e · Lang（`v06-m35-delivery-roadmap.md` 第 102 行）。缺 Spark 不减 x86 B10 原门；S3e 复验用同一 hello.at/1078/1085 源与预期、直接 Popen first-stdout/e2e、GNU time %M、产物大小及 ABI，并记录实际 CPU/缓存/窗口后端。该轮回执时 T-05 尚未勾；最终采用边界与 work complete 回执见紧随的本日条。SD-01/SD-02 已在 `5f67cc1b58` 以仅文档提交写入 `ace-linux-suite.md`（`7871ab1d…`）与 `language-native-lane.md`（`cf603796…`）；测试代码/行为冻结仍为 `12b0d32d61`。T-06 独立复审与 T-07 合并/采用身份/清理未做，AC-04/05 保留待验。J01/M5/M6 的交接草稿在 `r1/derived/handoff-to-j01-m5-m6.json`（SHA-256 `2e1b572b…47ac`），只汇总上述已证范围、首个阻断和所需接口；正式交付须待 T-05 最终候选同版核对及独立复审通过。

### V-06 Spark ARM64 独立表（T-05 未验栏）

| 项 | Aunix x86-64（本案实测） | Spark ARM64（只引用 PLAN-1379/1380/1383） |
|---|---|---|
| 宿主/内核 | NixOS 26.05, Linux 6.18.57 x86_64, VMware | DGX Spark, Ubuntu 24.04.3, Linux 6.11.0-1014-nvidia aarch64 |
| 实际 CPU | 13th Gen Intel Core i5-13600KF, 4 可见逻辑 CPU（报告值） | AArch64, 20 逻辑 CPU; 1379 未记 CPU 型号, GPU 为 NVIDIA GB10, 不充作 CPU |
| 同源哈希 | hello.at `b29d31de…2721`; 1078 `b7e5f25e…c6`; 1085 `fd31cfec…41a` | 未验: 1379/1383 报告未记源码 SHA-256, 只记 1078/1085 与 14→17→14 / 42→43, 不补造 |
| ABI/产物 | x86_64-unknown-linux-musl 静态 ELF64 EXEC; 四个 hello 产物 | ELF64 AArch64 `e_machine=183`; rustc host aarch64-unknown-linux-gnu; 未提供直接 AC ARM64 产物 |
| 缓存 | target 缓存已热; 正控后页缓存热; 首样非冷缓存, 未清页缓存 | 共享 target/cargo 缓存; sccache 已装但 1380 计量用 RUSTC_WRAPPER unset, build.jobs=12; 无本案口径的 per-lane 页面/RSS 成本 |
| 窗口后端 | 仅控制台; 无活动用户 Wayland/DISPLAY, 桌面上游未验 | 1379 记录 X11 会话可用、DISPLAY 设、WAYLAND 未设; 1383 仅控制台; GUI 未验 |
| 工具 | rustc/cargo 1.98.0, Zig 0.15.1, GNU ld 2.46, GNU time 1.10 | rustc/cargo 1.100.1, GNU ld/readelf 2.42, sccache 0.17.0; Zig 在 1379 缺失(交 1386) |
| 已验/未验 | hello 4/4, language 6/6 PASS; V-03 成本原数已量 | AV/A2R 子集功能 PASS(76526aa08); 直接 AC ARM64 未交付; AV/A2R 同口径成本、GUI 与整个语料均未验 |


2026-12-19 · stage: work · PLAN-1378 r2 · outcome: **T-01～T-05 work complete → execution_done；待 T-06 独立复审** · candidate `12b0d32d6128e77fc8a72d7fa91de1e137d0e555`。

T-05 的最终对照版本取 1377 T-05 `handoff-to-1378.json` 声明的同版边界：tested candidate `9dc0f8c675` + post-candidate admission fix `12b0d32d61`（1377 workspace head 在交接时为 `12b`；`9dc→12b` 只有两个脚本）。本案已在干净专属树用该提交重制、执行和复核，未改写或另选替代源码，满足与 A09 交接候选的同版输入；上述通用 1078/1085 两例为 6/6 PASS，且已在 `receipt-to-1377.json` 记录实际接收。1377 于 2026-12-19 新增 r5 Phase B 修复范围并仍为 `executing`（其 §5.7 明确 1378 接收、成本/桌面工作可并行，不要求整案归档；新候选若改变小包、worker、oracle、入口或制备，需传递差异并更新 1378 接收范围）；因此本结论只绑定已交接的 `12b0d32d61` 该候选，不声明 1377 r5 的新增失败已修复，也不把任何 A09 未来采用提交冒充已测。若后续 1377 最终候选改变本包/worker/oracle/入口，原“同版复核”覆盖范围按其 delta 重开受影响项；AC-05 在合并时按实际采用身份再核。

最终候选复核无输入变化：`hello.at` 与 1078/1085 源 hash、工具与 manifest 均已绑定（见 T-01/T-02）；V-01～V-06 完成，未解项保持具名（直接 AC 桌面第一阻断、GUI 未验、Spark AV/A2R 同口径成本未验、S3e 接收待回签）。J01/M5/M6 交接草稿见 `r1/derived/handoff-to-j01-m5-m6.json`（`2e1b572b…47ac`），正式交付由 T-06/T-07 复核后转入报告。T-06 当时可接 T-01～T-05；AC-04/AC-05 与 T-06/T-07 随后由下条 review 与 T-07 继续。

2026-12-19 · stage: review · PLAN-1378 r2 · **review_scope: final · outcome: pass（无阻塞 finding）** · reviewer `reviewer-1378`（fresh 独立 subagent 上下文，只读，未写实现/规范/证据）在 `reviewed_commit=5f67cc1b585daa5064c730ce600f71dde459a3c7`（clean `plan-1378-dev`）复审，正式记录 [docs/reviews/plan-1378.md](../../reviews/plan-1378.md)。审查基线 main `101fc7dbf1` 的 `execution_done` Plan；实现只比 `12b0d32d61` 多两份文档（+64 行）；`9dc→12b` 仅两个脚本；手递 `7e086aee…2714` 同版。独立复核 AC-01/02/03/04/06 通过：重算 V-01/02 身份与 6 个负控、V-03 原数/中位数/GNU-time RSS 方法纠正与 build-size 算术、V-04 冻结源静态首阻断与 V-05 三个错误归属拒绝、V-06 同机/跨机控制及 ARM 未验栏；确认 SD-01/02 只补证据/测量边界、未扩能力、链接与 diff-check 通过。无阻塞 finding；非阻塞：合成 `counter_input_freeze.source_tree_sha256` 只可还原五个成员文件（汇总拼接规则未录；合并摘要不引该聚合）、SD-01 的“至少 5 热”较 Plan“建议”更强但无产品合同变化、合并时必须保留 master 后来加的 Spark 节与本 SD-01 节。**AC-05/T-07 仍 pending（merge-owned，不在复审签）**：A09/1377 当时仍 executing r5，未有新的采用提交；1378 结论只绑其 handoff `12b0d32d61`，若日后其候选改变本小包/worker/oracle/入口须按 §1377 5.7 传差并重验受影响项。合并仍需核当时 A09 采用身份、同步路线表/归档链接、折叠并清理材料与专树。独立复审未重跑 Aunix/GUI（只读证据与源码身份）；待 T-07。

2026-12-19 · stage: merge（T-07） · PLAN-1378 r2 · **prepared / landed / canonical_verified / archived / cleaned** · **归档交付提交 `44f2a0a9c50fa6059ade76642e90fb2736d2bc14`**（main fast-forward `1154c48c0d → 44f2a0a9c5`，随后回执 `b98a87d2e8`）。

- **prepared**：T-06 final pass 绑 `reviewed_commit=5f67cc1b58`；在 `plan-1378-dev` 上将该仅文档提交 `rebase --onto master 12b0d32d61`，得到等价文档提交 `e618251a76`（父 `1154c48c0d`）；冲突解只合并主线后来追加的 Spark 探针节与 SD-01 新节，未改 SD-01 语义；`git range-diff` 显示文档增量一致、仅上下文位置随主线迁移。无源代码、测试、依赖或锁改动。
- **landed**：main `1154c48c0d` fast-forward 到 `44f2a0a9c5`；交付提交包含 `e618251a76`（SD-01/SD-02）与 `44f2a0a9c5`（归档、报告、两张路线表 B10 行）。`git show --stat 44f2` 仅 4 个 docs 文件；`git merge-base --is-ancestor` 与主线 HEAD 均核实。主线其它未提交 WIP 在落地前后保留（临时 stash 后恢复；两路线表冲突只保留其 A09c r5 行与本 B10 行）。
- **AC-05 / A09 采用身份**：合并时再核 `D:/autostack/.wt/lang-1377/auto-lang` HEAD 仍为 `12b0d32d6128e77fc8a72d7fa91de1e137d0e555`（与 1377 T-05 `handoff-to-1378.json` 及本案测试候选一致；其 r5 仍 executing，尚无新代码候选）；故本次采用/对照提交与 A09 当前 handoff 候选一致。若 1377 后续产生新采用提交并改变本小包/worker/oracle/入口，按其 §5.7 传差、确认影响并重验受影响项；不冒签 1377 r5 新增修复。
- **canonical_verified**：合并解决后 `docs/specs/auto-test-case/ace-linux-suite.md` SHA-256 `ed08805b…42d0`，`docs/specs/auto-ac/language-native-lane.md` SHA-256 `cf603796…1234`；[正式复审](../../reviews/plan-1378.md)与 [交付报告](../../reports/plan-1378.md)均在库；两张路线表 B10 行改归档链接/状态（后续补记为实际交付提交 `44f2a0a9c5`）；Plan 归档在 `docs/plans/archive/1378-m3-native-comparison-and-counter.md`，状态 `archived`、T-01～T-07 全勾。所有 15 个相对链接在归档路径下重算通过（两外仓链接在 canonical main 路径核实）。
- **cleaned**：`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1378/auto-lang` 报告 clean（0 reparse point），随后 `git worktree remove` 成功、`plan-1378-dev` 分支 `-d` 成功、空组目录 `D:/autostack/.wt/lang-1378` 删除。清理前本地 `plan-artifacts/plan-1378` 为 3,906 文件 / 1,479 目录 / 592,359,506 B / 0 reparse，整目录删除后不存在；远端 `/home/visus/plan-artifacts/plan-1378` 为 212 文件 / 87 目录 / du 488,428,031 B / 0 symlink，`rm -rf` 后不存在。证据已折叠进本计划、复审与报告；retention `policy.json` 的 `plan-1378` 条目改为 `deleted-at-merge (no holds)` 并登记本地/远端删除量。没有其它由本案创建的外部输出或缓存路径；worktree 的 `target/` 随树删除。无具名 hold。1378 非 10 的倍数、非新里程碑，主台账无 due batch。

## 10. 待澄清事项

Aunix GUI 加载器或宿主 ABI 的新增实现交 M5/M6 和 UI 负责人裁定。本案只做对照与调查。缺图形窗口或缺 W3 交接属于尚未验收，不能计为已证明阻断。
