---
plan_id: PLAN-1376
status: archived
feature_name: M3 W5 A09b · Windows 三端同版复验
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1376] M3 W5 A09b · Windows 三端同版复验

## 0. 变更摘要

在与 Aunix 相同的候选上完成 Windows x64 的 AV、直接 AC、A2R 公共语料和标准库复验。按真实检查而非父命令绿灯签收。

## 1. 目标

每个适用检查能从冻结的作者输入追到实际执行或约定拒绝。未决缺口必须有负责人。预期变化需有依据，禁止用试跑代替完整组或自行新增跳过。向 D06 和 J01 交可重建的 Windows 结果。

## 2. 架构方案

用 1375 的身份表建立应跑集合，核 `scripts/fixed-tests.py` 中各调用的 suite、target 和工具，再对 `crates/auto-test-case/src/report.rs` 定义的报告逐键关联。额外核 1338 的适用安全回归、A08 资源测试、1368/1369 的库消费者。与 1377 分开保存平台结果。

## 3. 技术栈

Windows x86-64 MSVC、PowerShell、固定组、nextest、AV worker、直接 AC PE、rustc 与 AutoDown。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[A09b 主排期](../../design/strategy/v06-m3-wave45.md#a09b)、[规范总览](../../specs/overview.md)及[矩阵](../../specs/auto-test-case/language-feature-matrix.md)、[直接 AC](../../specs/auto-ac/language-native-lane.md)、[内存验收](../archive/1338-ace-memory-safety-acceptance.md)。规划基面 `bd3845a36f`，实测另记采用提交。

W3 末静态启用数 AV 748、直接 AC 633、A2R 665。各案测过不同提交，不能拼为这一版全绿。三个组在 test-groups.toml 中均为 `all = false`。AV 的历史 PyTorch 墙钟首败和隔离重放均需保留。

**前置与分工**　可先读 1375 预清单。最终轮需要 A08、1377 的候选工具及 1375 同版键。与 1377 同时推进，互不等待对方最终签字。主写 Windows 结论，未获确认不改产品语义或公共预期。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 选版及报告对账

1. 按[冻结顺序](../../design/strategy/v06-m3-wave45.md#freeze)取得完整 Git SHA、Cargo.lock、suite、作者、工具和依赖摘要。用 1375 §6 前两条 inventory 重建，校验工作树无待交实现。清单上的输入或工具若变化，回到选版步骤。
2. 从 `prepared.json` 的 invocations 取三条语言视图，分别确认 av、ac、a2r。直接 AC 只接受 `ac/mir-native-language-v1` 与 `ac/mir-native-scalar-v1`。拒绝把 gen1 或 ac-native 名称当作直接 AC。
3. 每组以该视图的 RUN 集合为分母，把 `results.json` 的子调用指向对应 `report.json`，按 suite、case、check、平台连接。核逐行状态与源、oracle 身份。单列其他视图的 NOT_RUN、原 SKIP 与缺声明，不把三份报告里的相同排除重复累加。应跑集合有漏项、重复、ERROR、BLOCKED 或 FAIL 时先定位。保留首败。若某报告负例原预期是拒绝，核实际阶段和码，通过后才算符合预期。

### 5.2 抽核不能只看计数的地方

| 输入 | 应读取的独立证据 |
|---|---|
| `av.parity.1078.baseline-value` | AV 与真实 PE 的业务退出 14，A2R 子进程退出 0 且输出 value:14。改预期成 15 的副本要被识别。 |
| `av.parity.1365.real-cte-call-changed-input` 与 `av.parity.1365.branch-selected-ct-io-denied` | 前者 43，后者 cte.capability/denied 且无禁止的输出。保留后端原阶段。 |
| 1367 模块与回滚 | 依 1375 的 69 格和当前增量逐格对照。另核 `packages_1367_v04_generation_a_b_c_owned_failure_rollback_and_restore`。 |
| 1370～1374 | 每案选一个合法及一个对照，核等待与取消、关闭后读取、跨帧写回、时钟和旧回调、迟到操作。沿用同输入有效原始证据，无法证明身份时重放。 |
| 1368、1369 | 核 JSON/CSV、真实 NUL 文件和原子替换、HTTP 分帧/截断/超时及权限恢复。`ace-stdlib` 与 `ace-stdlib-full` 覆盖不同，另查 1369 在 ace-av 的实编路径。 |

### 5.3 一条失败如何处理

先分清制备、加载、编译、运行、观察和清理。保存具体 ID、实际输出、诊断、预期和退出码。相同提交与工具下空闲隔离重放，不延时放宽预算。只重放一行时保留原组失败，若要签完整组通过须有有效完整结果。产品差异交对应实现负责方，修复纳入新候选后通知 1375、1377、1378 核影响。对账或入口自身的错误在本案修并做反控。

### 5.4 Windows 专属签收（r2）

按 [Design 83](../../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。沿用 Windows x64 三组与标准库的全部义务。接 1375 新表，对进程、直接 AC PE、A2R 目标和运行时查实际 Windows 身份。跨平台源和预期可复用，执行结果不可转记。跨机器复核分别列失败阶段和差异。若 Windows 任务已卸载到 Spark 运行 Linux 副本，在 Windows 栏保留未验，补实测后再签。

**合入交接**　向 D06、J01 和 1377 交三端按域汇总、原始失败和例外逐键表、候选指纹与重建命令。单独注明尚缺 Linux、安装或联验的部分。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../../design/strategy/v06-m3-wave45.md#a09b)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 新增 Windows 冻结候选实测和逐端分母 | 防止合并不同提交的数字 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/feature-organized-corpus.md` | 核对端选择、迁移义务和已确认的边界变化 | 保留未声明与跳过的差别 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～06 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 三端 manifest 与 1375 的逐键连接 | 各视图对应一个真实入口。缺行、重复、错后端或换 oracle 必须有具体错误键 | AC-01 |
| V-02 | 公共三组全量与 §5.2 的 14、43、拒绝例 | 每个适用检查有实测，合法错误按原阶段验证，未执行单列 | AC-02 |
| V-03 | 标准库两组、1369 专测和 A08 交接 | 核文件真实回读、HTTP 服务端计数、内存释放、原 23 项及后续增量 | AC-02 |
| V-04 | 副本将 14 改为 15，或替换一项工具摘要 | 前者必须在真实判定中失败，后者在使用前拒绝。原件复验通过 | AC-01 |
| V-05 | 异常首轮重放与接收方复算 | 原始结果留存，未解释失败阻断，已批准差异有规范依据及负责人 | AC-03 |
| V-06 | 在结果副本把 1078 的 Windows ac-direct 行换成同值的 AArch64 ELF 行 | 即使都返回 14 也应报告平台错配。恢复同版 Windows 记录后接受 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1376` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../../guides/m3-wave45-execution.md#probe)。

```powershell
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
Invoke-M3LanguageProbe 'av.parity.1078.baseline-value' ac
```

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行完整三组。单例只用于先验入口或失败重放。再用独立准备目录核标准库，避免混用清单。

```powershell
$libs = @('ace-stdlib','ace-stdlib-full')
cargo t @libs --prepare-only --out "$P/lib-prepare"
if ($LASTEXITCODE) { throw 'stdlib preparation failed' }
cargo t @libs --run-prepared "$P/lib-prepare/prepared.json" --out "$P/lib-final"
if ($LASTEXITCODE) { throw 'inspect stdlib child results' }
```

对缺同版证据的专测，单独准备 `ace-av` 后用 `--test-name plan1369_` 核四个命名测试，按 1370～1374 §6 补对应组和 1338 适用的安全用例。若修报告或固定组，分别补 `auto-test-case`、`auto-test-cases` 或 `infra-fixed` 的受影响检查。正式压力和主检出批次另约。Windows 不跑 Linux/WSL。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、04 检查身份与真实预期敏感，错误版本不可被接纳。 |
| AC-02 | work | V-02、03 每端适用承诺覆盖与资源终态有同源证据。 |
| AC-03 | work | V-05 差异、首败、重放、未验与排除互不冒用，报告可复算。 |
| AC-04 | review | 独立核一个成功、一个合法拒绝、一个跳过和一个未声明，复查三组实际入口。 |
| AC-05 | merge | 签收候选与主线采用一致，未验项不越权签字，交接可重建。 |
| AC-06 | work | Windows 结论可脱离 ARM 进度独立复算，错误平台不能补行。 |

## 8. 执行步骤

预定 `plan-1376-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1376/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1376/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 取得 1375 预清单与同版提交，重建检查身份、核三个入口（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，做清单与错误预期的副本负控，再复原正控（V-04，AC-01）。
- [x] T-03 · work · 接 T-02，错峰完成 AV、直接 AC、A2R 三组，保留首轮报告（V-02，AC-02）。
- [x] T-04 · work · 接 T-01，补两组标准库、1369 文件网络、A08 与安全用例的未覆盖部分（V-03，AC-02）。
- [x] T-05 · work · 接 T-03、04，分端复算并定位全部分歧，交 1377 和 D06 候选记录（V-05，AC-03）。另按 §5.4 核实际执行机与 PE 身份，交 Windows 专表（V-06，AC-06）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1376 r1 · outcome: pass · next: work（先核预清单，T-01 选版等待 1375）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1376 r2 · outcome: pass · next: work（等 1375 同版清单，提前准备错平台负控）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-18 · stage: handoff · from PLAN-1374 r2（交付 `546491ea83` / 合入 `8e550884fe`，正式复审 final pass）· outcome: received. Windows-only 终态证据与平台归属控制可复用：`ffi_3b_slice_async_parity_1310` V03 的 AV 受控 Win32-event provider（正常 42、重复完成、取消后 cancel flag 仍可读、A/B 迟到 999 vs 44 两种次序、提交拒绝、受理后 -7 非 catch）与 V06 的直接 AC PE C harness（256 槽、generation 复用、15ms `-2147483641`、abort_submit、重复完成、完成优先于 cancel）；平台 receipt 将 Win64 x64 PE/COFF `conformance-3780aa350e123ff0.exe` 与 final `results.json platform=win32` 绑定，改成 Linux/AArch64 后 validator exit1，恢复后 exit0（见 [正式复审](../../reviews/plan-1374.md) 与 [归档计划](../archive/1374-m3-async-ffi-terminal-states.md)）。这些证据只在 Win64 x64 成立；Linux/AArch64 未实测、不计 PASS。L-06 未交范围与分端能力表见 [FFI 能力表 §5.3](../../specs/auto-abi/ffi-capability-gap-audit.md#53-plan-1374-分端异步终态实测表win64-x64)。

2026-12-18 · stage: work · PLAN-1376 r2 · outcome: started · next: T-01（用 1375 归档同版候选重建 Windows 三端身份）。工作树 `D:/autostack/.wt/lang-1376/auto-lang` / branch `plan-1376-dev` @ `32f5ee69c8b508f4d59671cab0f7de1f651b31c0`（1375 归档后的主线；代码候选 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf`）；组内 auto-down 只读 detached @ `48cd962`（其主检出不改）；材料独占 `D:/autostack/plan-artifacts/plan-1376/`（OWNER.md）。T-01..T-07 尚未完成，不继承 1375 的执行结果作为 Windows 实跑；仅用其归档同版键作应跑集合。

2026-12-18 · stage: work · PLAN-1376 r2 · **T-01 pass（V-01 身份/入口）**。在专树 `plan-1376-dev@32f5ee69c8`（9dc0→32f5 仅 docs 8 文件，无代码差异；suite SHA `939069704eed…66cc`、Cargo.lock `f5eecabe…24c1` 与 1375 同）重编 `auto-case` exit0 / 54.407s，工具 SHA `069bddbfff2873ff2fdcdf3f83fe19bb491159707411446ba397375e65e01c4f`；`identity-inventory` + `migration-inventory` exit0 / 10.428s，identity SHA `5bb9273e…f4c0`、migration SHA `82fac9bc…5db5`：47 文件 / 821 Case / 3104 检查、RUN2756+SKIP348，与 1375 归档同版。三入口：AV 753（752 language-source+1 collections；753 RUN）、直接 AC 753（627+1 language，9 RUN+116 SKIP scalar；总636 RUN+117 SKIP，仅这俩 recipe，拒绝 gen1/ac-native）、A2R 670 RUN；A2PY/Gen1/legacy 不混入三组分母。`t01/t01-summary.json`。下一步 T-02 负控并复用候选身份做 Windows 实跑。

2026-12-18 · stage: work · PLAN-1376 r2 · **T-02 pass（V-04 负控，AC-01）**。三组 `--prepare-only` exit0 / 558.765s，`prepared.json` 3 invocations：`source_state=6a60c6f41c15c924c4d0210ef82759e85162ba100a87b3918aae593f73d819db`、`config_sha256=4b98a603667be78cc6b8824ef55af3cbc426576780682aec05d040b6b19be052`、prepared_seconds558.0958；真实入口分别 `target=av`/`ac`/`a2r`，suite 均 `crates/auto-lang/test/cases/language.suite.ad`。（1）实际单例 AV `av.parity.1078.baseline-value` 原件 PASS（duration 853ms，exit0；另配 NOT_RUN/SKIP 行不混入）→ 只把整 tree 副本 `expressions.case.ad` 中该例 AV oracle `exit:14`→15 → 真实判定 exit1/FAIL、`exit[exit] mismatch: expected "15", actual "Some(14)"`（773ms）→ 原件 SHA `b3c3cf6f…5d42` 未变，复跑 PASS（755ms）。（2）prepared 副本篡改 `invocations[0].tool_identity.av.config_sha256`→0×64；`--run-prepared` exit2 / 0.339s，`PREPARATION_REQUIRED: tool configuration changed: av`，out 目录未创建，证明使用前拒绝。证据 `t02/{positive-av-before,negative-av-expect15,positive-av-after,v04-oracle-control.json,prepared-tool-tamper.json,tamper-tool-digest.log}`、`t03/prepare/prepared.json`；原件/manifest未改。下一步 T-03 完整三组。

2026-12-18 · stage: work · PLAN-1376 r2 · **T-03 pass（V-02 三组完整实跑；AC-02，保留首败）**。`cargo t @groups --run-prepared t03/prepare/prepared.json --out t03/final`：driver279.298s / 总280.876s，exit1。`prepared_source_state=source_state=6a60c6f41c15c924c4d0210ef82759e85162ba100a87b3918aae593f73d819db`。**AV** executed753：752 PASS +1 ERROR +348 SKIP +2003 NOT_RUN；唯一 ERROR `py.float-args.1129.torch-lr-computed` duration3077ms：`worker[infra] mismatch ... av.resource.execution-wall: console preparation exceeded wall budget` → 同 prepared AV 工具/同 suite 空闲单例重放（`t03/isolated-torch`）exit0/PASS、duration2618ms、actual run success/channel value；保留完整组 AV FAIL 和原始 ERROR，不充绿。**直接 AC** executed636：636 PASS+348 SKIP+2120 NOT_RUN，outcome PASS（only language/scalar recipes）；**A2R** executed670：670 PASS+348 SKIP+2086 NOT_RUN，outcome PASS。每个 child report 与 final results 的 3104 行/状态/身份同版；三组同一 PASS 分母合计 2058（752+636+670；AV单例补证不并入）。证据 `t03/{prepare/prepared.json,final/results.json,t03-summary.json,isolated-torch-summary.json}`；下一步 T-04 标准库/1369/A08。

2026-12-18 · stage: work · PLAN-1376 r2 · **T-04 pass（V-03，AC-02；标准库、A08 与安全专测同候选 Windows 实跑）**。① `ace-stdlib ace-stdlib-full` 独立清单 prepare253.912s / source_state同6a60c6…；首跑 `t04/lib-final` exit1 / 38.197s：ace-stdlib 2/2 PASS，ace-stdlib-full 23 executed **21 PASS/2 FAIL**（`ace-abi::avc_1219_v01_avc_contract_faces_and_fs_process_time_dll`、`stdlib_autodown_ffi_1293_exec`，均 0.028s，panic `missing built provider dll ace_std_sqlite.dll`）→ 不是断言失败，独立清单 `tools=[]` 未预建 provider；保留首跑失败。② 准备 `ace-av`（`t04/av-prepare` exit0 / 479.834s，构建 sqlite/tls providers）后，用原 `lib-prepare` 清单重跑 `lib-final-02` exit0 / 29.535s，`ace-stdlib` **2 PASS**、`ace-stdlib-full` **23 PASS**（2+23，0 excluded/errors）；首红未抹。③ `ace-av --run-prepared av-prepare --test-name plan1369_` exit0 / 18.89s，**4 selected/4 PASS**（file/path NUL/reopen、HTTP framing/errors/recovery、unauthorized 两测；18.141s invocation）。④ `ace-av` 完整组 exit0 / 219.324s，**2624 PASS** /1 原 ignored excluded /0 errors（覆盖 plan1338 安全回归与1370–1372 AV专测）；`ace-abi` prep167.846s，完整组 exit0 / 82.545s，**454 PASS**/0 errors（1373 callbacks/clock、1374 async FFI terminal states）。⑤ 剩余 A08 并集 `core-prepare` exit0 / 407.984s（7 invocation）→ `core-final` exit0 / 184.854s：`ace-native` **540 PASS**、`ace-a2x` **713 PASS**（15 原 excluded）、`ace-lowering` **12 PASS**、`ace-source` **1431 PASS**（1 excluded）、`ace-adapters` **130 PASS**（6 excluded）、`ace-foreign-contract` **70 PASS**、`auto-bindgen` **48 PASS**；0 errors。证据 `t04/{lib-prepare,lib-final,lib-final-02,av-prepare,av-plan1369,av-final,abi-prepare,abi-final,core-prepare,core-final}`；全部同 candidate/同 source_state，不借用其他提交。下一步 T-05 分端复算 + V-06 Windows 平台专表。

2026-12-18 · stage: work · PLAN-1376 r2 · **T-05 pass（V-05/V-06，AC-03/AC-06）**。逐行复核对 `t01/identity.json`（3104 键）与三份 child report：AV expected RUN753 = actual752 PASS+1 ERROR，选中=753、无漏/额外选中/源oracle/contract/case_file SHA错配/0 load_errors/0 coverage_gaps；AC expected RUN636=636 PASS，A2R expected RUN670=670 PASS；三组均无漏选、无额外选中或身份错配，shared 348 SKIP 是同一批声明跳过，不跨组重复累计。分端差异仅 AV torch 墙钟 ERROR（full保留、隔离 PASS），标准库首跑 provider DLL 缺失（同一 source_state 补 provider 后 23/23 PASS、首红保留）；剩余 exclusions 原样保留；不把未验当PASS。**V-06 Windows 专表**：actual ac-direct PE `mn8-out-16648.exe` 2560 B/SHA `d441270d…b428`，读取 MZ、PE\0\0、COFF machine `0x8664`、optional magic `0x20b`，receipt exit14、expected_exit14、result PASS；host `win32/AMD64/Windows 11`（`timing_environment.platform=win32`）。结果副本改 AArch64/ELF字段但保留同一 exit14 → **8 个 PLATFORM_MISMATCH**（host/target/ABI/format/arch/run host/os/platform），原件/恢复后均 valid=true。Windows候选交接 `t05/{reconciliation.json,v06-windows-platform-record.json,v06-platform-controls.json,windows-candidate-handoff.json}`；范围仅 Windows x64，不含 Gen2/Gen3、Linux/AArch64/Spark、16平台；1377/D06 接收依据本表但外部握手未冒称完成。下一步 T-06 独立复审。

2026-12-18 · stage: work · PLAN-1376 r2 · **work handoff（SD-01/SD-02，待 T-06）**。work 证据文档提交=`30e09822fa`（`docs/specs/auto-test-case/language-feature-matrix.md` 新增 §3.2 Windows x64 同候选实测；`feature-organized-corpus.md` 追加 Windows 同候选复验、无新增/改语料、迁移与端选择不变），父 `32f5ee69c8`，工作树 clean；status=`execution_done`，T-01..T-05 全勾，T-06/T-07 待办。证据根 `plan-artifacts/plan-1376/`，同候选代码 `9dc0…`、identity `5bb9273e…`、三组/标准库/A08/V-06 结果见上。spec-lint exit1 仅既有 4 errors/484warnings（新增段无引用错误）；审查/复核前不宣称 reviewed。

2026-12-18 · stage: review（final） · PLAN-1376 r2 · reviewer_identity: `review-1376` 独立子代理 · reviewed_commit: `30e09822fa1952383ca9e5a22fc506b1aeb9a77d` · **outcome: final pass** · next: T-07 merge。正式复审 [plan-1376.md](../../reviews/plan-1376.md)（docs-only commit `f09d3116c40788aab381f698b091504d92effd0d`）无 blocking findings：独立重算 821 Case/3104、AV 753→752 PASS+1保留 ERROR、AC636、A2R670、0漏/额外/hash mismatch；stdlib 21/23首红保留→23/23同源重跑；plan1369 4/4、ace-av2624、ace-abi454、A08七组数字吻合；V04负控和V06 PE SHA/架构/同exit14错配均复现；1367格47/13/9；SD-01/SD-02为证据增量并保留四OPEN debt及Windows-only边界。非阻断备注：prepared manifest绑定32f5，源态检查先于工具摘要校验；V06/V01负控仅有summary记录。AC-05/T-07、land/archive/cleanup/recipient handoff待 merge。

2026-12-18 · stage: merge（T-07） · PLAN-1376 r2 · **prepared/landed/canonical_verified**。最终 pass 绑定 reviewed commit `30e09822fa1952383ca9e5a22fc506b1aeb9a77d`（review commit `f09d3116c40788aab381f698b091504d92effd0d`；代码候选仍 `9dc0f8c675…`）。合并提交 **`9b0293f67ab7e47199a72afb63b3178299eaf69b`**（parents `5de13ccfb9…` + `f09d3116c4…`），reviewed commit 为祖先、隔离 merge-stage 与主线 fast-forward 后 HEAD 相同。主线无关 WIP 未入提交。SD-01 落在 `docs/specs/auto-test-case/language-feature-matrix.md` §3.2 Windows 同候选实测，SD-02 落在 `docs/specs/auto-test-case/feature-organized-corpus.md` 同候选复验；`docs/reviews/plan-1376.md`、`docs/reports/plan-1376.md` 入库；A09b 总表/排期改归档链接和交付事实。
- 2026-12-18 · stage: merge closeout · PLAN-1376 r2 · **cleaned**。清理前 `plan-artifacts/plan-1376` scope 实测 24,454 文件 / 6,935 目录 / 2,353,165,862 B、0 reparse point；先 `git worktree remove` 临时 merge-stage（差额 14,774 文件 / 2,333 目录 / 550,605,722 B），再 `wt-guard.ps1` 两处 clean 后移除 1376 auto-lang、auto-down 两个 worktree，删 `plan-1376-dev` 分支与空组目录；`Remove-Item` 删除剩余 plan-artifacts/plan-1376（9,680 文件 / 4,602 目录 / 1,802,560,140 B），总删除量与清理前对账一致（24,454 / 6,935 / 2,353,165,862 B），目录不存在。无 holds；retention 外置 policy 刷新为 deleted-at-merge（no holds）。1376 非 10 倍数、非新里程碑，不触发 `cargo t all`。1377 独立平台结果仍未由本案冒签；四个 OPEN debt 保留，未宣称三代或 Linux/ARM 认证。

## 10. 待澄清事项

若某行缺已批准的差异依据，交语义或平台负责人裁定，先完成独立组。未经确认不降级为 SKIP。产品修复另由责任案提交，重新核候选后才能签收。
