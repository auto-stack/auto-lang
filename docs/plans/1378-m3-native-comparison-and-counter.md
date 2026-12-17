---
plan_id: PLAN-1378
status: drafting
feature_name: M3 W5 B10 · 直接 AC 同源对照与 Counter 桌面调查
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 0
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

Windows 交叉构建、原生 Aunix Linux x86-64、COSMIC/Wayland、计时与进程资源统计。外仓 AutoUI、AutoMan、AutoOS 只读取证。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[B10 主排期](../design/strategy/v06-m3-wave45.md#b10)、[规范总览](../specs/overview.md)及[B01 §7](../../../auto-ui/docs/specs/runtime/linux-entry-and-packaging-decision.md)、[B05](../../../auto-os/docs/specs/release/linux-app-launch.md)、[首批路径](../design/strategy/v06-m3-wave3.md#acceptance)。规划基面 `bd3845a36f`，实测另记采用提交。

B01 留有静态 musl 控制台与动态 GNU 桌面的差异。`../auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs` 的 `BridgeEngine::Ac` 受 Windows 条件限制，受检入口有 `guest requires Windows` 分支。`ace_ac_guest.rs` 使用 acmod_load 和 .acmod.dll。开工时在实际采用版本复核是否已有后继路径。

**前置与分工**　样本盘点可先做。控制台接 1377 早交的制备修复，用本案干净专树重制。最终复验采用 A09 同版输入。桌面接 B07、C02、C03 与同版宿主、包和服务证据，缺 W3 产品结果时保留待验，不得把调度延误报为 AC 技术阻断。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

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

按 [Design 83](../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。原 Aunix x86-64 的控制台三端与桌面调查保留。在 §9 复制一张独立的 Spark ARM64 表，记录宿主、同源哈希、实际 CPU、ABI、缓存、窗口后端与工具。已具备的 AV/A2R 路径先接 1383。若同版直接 AC 已由 S3e 提供，按 §5 在同一 Spark 上重验三端。未具备时交 S3e 原样本、测量边界和未验栏，由 S3e 在 M3.5 内闭合。X11 和 COSMIC/Wayland 分开，禁止把环境差异解释为单一后端加速。缺 Spark 不阻断 M3 的 x86 对照。

**合入交接**　供 J01 复核语言成本、M5/M6 接装载与宿主边界，M8 重测应用。只记录证实的桌面能力，不签发桌面 AC 发布。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../design/strategy/v06-m3-wave45.md#b10)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 给出同源静态样本、执行身份和成本范围 | 分开制备和运行 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/language-native-lane.md` | 补当前可比较入口和桌面第一阻断或已达能力 | 避免外推 GUI 支持 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～06 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 同源 hello 三路与非零标量例 | hello 退出 0，stdout 为 Hello, world! 加 LF，stderr 空，AV guest 成功。另核 14 和 42 | AC-01 |
| V-02 | 源或二进制替换副本与改值 17 | 错误包身份在执行前拒绝，合法重制输入的原 14 预期不能误过 | AC-01 |
| V-03 | 同机重复、轮换顺序与独立工具输出 | 启动、端到端、进程峰值、体积和构建边界有单位、原始样本与环境 | AC-02 |
| V-04 | Counter 原应用、已有变体及两类窗口 | 核实际引擎、事件变化、回收。AC 若阻断则只签到首个可证实层 | AC-03 |
| V-05 | 将 A2R 产物或控制台记录放入 AC 桌面比较副本 | 身份或场景检查必须拒绝错误归属，缺实证不得报桌面耗时 | AC-03 |
| V-06 | 将 Spark 的 A2R 记录配对 Aunix 的 AC 时间，再换回同机三端 | 跨机比值不得作为后端结论。两平台独立列值或保持未验 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1378` 和独立新轮次 `$P`。取 1377 确认的 `$zig` 和 `$elfLinker`，在本案独立目录重制。UI 代码从实际采用检出只读核对，预设 `$uiRoot` 为该绝对路径。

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

- [ ] T-01 · work · 取 B01、A01、A09 与公开入口现状，列三端样本和 GUI 候选身份（V-01、04，AC-01、03）。
- [ ] T-02 · work · 接 T-01、1377 的小包路径，制备并在原生目标机做三端正负控（V-01、02，AC-01）。
- [ ] T-03 · work · 接 T-02，在互斥窗口采集成本原数并复算中位数，核工具开销（V-03，AC-02）。
- [ ] T-04 · work · 接 T-01、B07、C02、C03，验证桌面调用链，保留具体阻断或 GUI 数据，做错误归属控制（V-04、05，AC-03）。
- [ ] T-05 · work · 接 T-03、04，按最终候选复核输入变化，整理对照与重验条件（V-01～05，AC-01～03）。另按 §5.4 提交双表与缺口接收人，保留 B10 x86 原门（V-06，AC-06）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1378 r1 · outcome: pass · next: work（可先核样本与宿主来源，实测分阶段接件）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1378 r2 · outcome: pass · next: work（样本可先准备，ARM 数据可分阶段加入）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

## 10. 待澄清事项

Aunix GUI 加载器或宿主 ABI 的新增实现交 M5/M6 和 UI 负责人裁定。本案只做对照与调查。缺图形窗口或缺 W3 交接属于尚未验收，不能计为已证明阻断。
