---
plan_id: PLAN-1371
status: archived
feature_name: M3 W4 A08b · 生成器挂起、移交与关闭
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-av/language-parity.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1371] M3 W4 A08b · 生成器挂起、移交与关闭

## 0. 变更摘要

对生成器的创建、产出、移交、关闭与异常做可复验的生命周期检查。逐行复证 D-1163-02 的三条 1089 记录，另查直接 AC 的 close-finally-once 跳过。

## 1. 目标

生成器停止后不再推进。已交出的拥有值归调用方，未交出的资源随最后一个合法持有者回收。正常耗尽、提前退出与关闭失败都有可区分的观察。

## 2. 架构方案

从 `crates/core/src/source/agg_lower.rs` 的 `build_all_generator_fns`、`clear_generator_fields` 查状态分支、保存字段、移动和清理。将生成的迭代器行为与 AV、直接 AC、A2R 真正消费结果配对。先判绑定或降层错误，再查单端运行库。

## 3. 技术栈

Auto ~Iter、Rust、Typed MIR、AV、Windows x64 PE、A2R。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08b 主排期](../../design/strategy/v06-m3-wave45.md#a08b)、[规范总览](../../specs/overview.md)及[数据资源合同](../../specs/auto-ac/data-resource-contract.md)、[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)、[1364](1364-m3-generic-constraint-composition.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad` 有 29 例，AV/A2R 各 29 启用，直接 AC 28 启用、1 跳过。三条历史 trap 现在均声明 `ac/mir-native-language-v1` 和 exit 42。检查原始 PE 回执后再更新台账。

**前置与分工**　可独立开始，主写 14_generators、`crates/av/tests/cases/aggregates_m2_965.rs` 与生成器降层。1372 核通用错误写回，1370 核调度取消，提前交关闭失败的最小样本。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 建立状态表

从 `m2_v03_generator_lazy_suspend_finally_and_idempotent_close` 取原样本。构造完成时事件表为空。首次 next 后只有 1，前两个值 0、10。显式 close 两次，随后 next 取缺省 -1，事件只有 [1,99]。另一个循环在 20 处 break，已累加 10，第二份事件同为 [1,99]。原程序返回 20。

拟增交错对照。并存两个迭代器 A、B，分别持有两个列表。A 产出一个值后停住，B 耗尽，回读 A 的第一个值，再关闭 A。确认两个列表及清理次数互不影响。若需要观察释放，参照原测试宿主拿到真实资源计数或分配/释放记录，独立观察调用方持有期间与最终销毁后。仅看到 finally 标记无法证明对象已释放。

### 5.2 三条必须逐项复查的历史差异

在原作者中按 `av.parity.1089.` 加下列后缀检索。分别跑 AV、AC、A2R，已有 A2PY 行受共享降层影响时一同重放。保存每条检查的原始退出、stdout、对应预期与实际产物身份。

| 后缀 | 关键区分 |
|---|---|
| `owned-list-items` | 两次 next 移出不同列表，后两次 None，close 后再从 a、b 取出 twenty 和 twenty-two。返回 42。若值失效先查移出后清字段顺序。 |
| `payload-owner-early-stop` | 按顺序消费 Row(first)、Row(second)，恰好两次后退出，40+2。第三步的 fail 必须不可达。 |
| `cancel-during-suspension` | 只打印前两个文本然后 break，返回 42，严禁出现 unexpected-after-cancel。这里实际覆盖循环提前退出，外部任务取消另由 1370 取证。 |

### 5.3 关闭失败和降层边界

复用 `close-throws-then-terminal`、`closed-before-first-next` 与 `crates/native/tests/cases/control_effects_965.rs` 的三类关闭路径。区分关闭异常首次传播、重复关闭不重放、初始化前关闭不运行主体。对 `close-finally-once` 单独用原模块全局计数器重现绑定问题，核 `source.nested-fn-no-capture` 的来源。用显式事件表做合法对照，不能用它替换原例。若消除根因，先在隔离副本验证原输入，再更新原跳过和分母。保留 `borrow-crosses-yield` 等拒绝。

**合入交接**　给 1372 交关闭中失败的顺序，给 1375 交三行复证以及独立 SKIP 的身份和处置。D-1163-02 的脚本行由 1372 签。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../../design/strategy/v06-m3-wave45.md#a08b)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 补充迭代器交错与调用方持有的关闭轨迹 | 区别事件与资源证据 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 更新 LFM-11 的三行差异和单条跳过 | 按后端保留适用性 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～05 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 965 的 lazy/next/close 与新双实例 | §5.1 返回 20。交错消费不互改，A 的值在关闭后仍可读 | AC-01 |
| V-02 | 1089 三个原始 Case | 分别核真实 42、完整文本与终态。历史 70 必须有新证据才能改记 | AC-02 |
| V-03 | 关闭前未启动、显式重复关闭、break、drain 失败 | 每条按原样本查清理次序与错误次数，禁止吞错或再推进 | AC-01 |
| V-04 | 全局 closed 与事件表对照、悬挂借用 | 支持例关闭一次。若原生仍拒绝须定位原阶段，非法借用仍拒绝 | AC-03 |
| V-05 | 改变一个产出文本或 break 次数的隔离对照 | 原 oracle 应识别错误值或第三次 fail，恢复后原例通过，核资源归零 | AC-02 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1371` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../../guides/m3-wave45-execution.md#probe)。

```powershell
cargo t ace-av --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-av --test-name m2_v03_generator_lazy_suspend_finally_and_idempotent_close --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-av --test-name m2_v08_close_fail_on_break_and_explicit_close --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
Invoke-M3LanguageProbe 'av.parity.1089.owned-list-items' ac
```

沿用上述函数，切换 `av`、`a2r` 和其他两个完整 Case ID。直接 AC 核 `mn-probe-receipt.json` 和产物退出。另跑 `ace-av`、`ace-native`、`ace-a2x` 的适用完整职责组，独立准备 `case-ace-m2-control-effects-965`。若改共享降层，补 `ace-source`、`ace-lowering` 和 `case-a2py-language-parity`。

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、03 给出状态次序、每实例独立回收和错误终态。 |
| AC-02 | work | V-02、05 三条逐端实跑，移交和误推进均有反例。 |
| AC-03 | work | V-04 原始全局输入与借用边界可复验，更新有事实依据。 |
| AC-04 | review | 复核首个 next 前后、关闭后的读及异常路径，查重复释放和错误跳过。 |
| AC-05 | merge | 冻结变更的消费者全验，三条债务逐行交接，无未经批准的缺口。 |

## 8. 执行步骤

预定 `plan-1371-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1371/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1371/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 清点 29 例，复跑三条直接 AC 与 AV/A2R，核实际产物（V-02，AC-02）。
- [x] T-02 · work · 接 T-01，在 aggregates_m2_965.rs 补双实例与最终持有者断言（V-01，AC-01）。
- [x] T-03 · work · 接 T-02，沿 agg_lower.rs 修已证实的移交或关闭问题，核第三次推进负控（V-03、05，AC-01、02）。
- [x] T-04 · work · 接 T-01，隔离重放全局与借用样本，记录绑定根因及跳过处置（V-04，AC-03）。
- [x] T-05 · work · 接 T-03、04，按影响重测全部相关组，提交给 1372 和 1375 的逐行记录（V-01～05，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1371 r1 · outcome: pass · next: work（T-01 对照三个历史 ID）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: work · PLAN-1371 r1 · outcome: in-progress · worktree `D:/autostack/.wt/lang-1371/auto-lang` branch `plan-1371-dev`，基线 `f47feff871`，首笔工作提交 `939463bb4a`。`auto-case identity-inventory`（`test-case-inventory/2`，3088 checks）确认生成器 29 例：AV 29 RUN、A2R 29 RUN、A2PY 29 RUN、直接 AC 28 RUN + 1 SKIP；唯一 SKIP 为 `av.parity.1089.close-finally-once`（`source.nested-fn-no-capture`），`legacy-reference` 1 SKIP、`vm-stdout` 4 SKIP 保持。T-02 在 `crates/av/tests/cases/aggregates_m2_965.rs` 增双实例交错与最终持有人断言：A 首值挂起、B 耗尽、A 值在关闭前后可读，两清理表各一次；另由返回值 `ListHandle` 与 `StrArena` 实际事件证明关闭/耗尽后载荷仍存活，宿主丢弃最后句柄才记 free 且 `live()==0`。V-05 负控用原 `250-payload-owner-early-stop` 改首项文本得 -1、删 break 得 `Error("third-next-must-not-run")`，两次均 `live()==0` 且 allocs==frees。定向 `cargo test -p ace-av --test conformance --features ace-av/test-case-batch m3_generator_`：2 passed / 0 failed，libtest 0.11s；同文件 `aggregates_m2_965::`：17 passed / 0 failed，libtest 0.16s。尚未证明 `agg_lower.rs` 有缺陷，本提交不改语言实现。待 T-01 原语料逐端探针、T-04 原全局与借用边界复证、完整职责组和后续独立复审/合并。

2026-12-17 · stage: work · PLAN-1371 r1 · outcome: in-progress（T-01～T-04 已取证，T-05 待补完整 `ace-av` 等组）· 文档提交 `95edde0a5b`。

- **V-02 / T-01**：`round-03/prepare` 的清单 `fixed-test-prepared/1` 由 `939463bb4a` 源树生成，`cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only` 退出 0，403.86s；suite SHA-256 `939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc`。三条历史正例逐端单例九格均 PASS（`probe-summary.json`）：① `1089.owned-list-items`：AV receipt `step.value=42`、stdout/stderr 空；直接 AC `mn-probe-receipt.json` 原始 PE `exit_code=42`，`MN-COLL live=0 allocs=28 frees=28 arena_live=0 invalid=0`；A2R 实产 `a2x_lang_run.exe` 重跑 exit 0、stdout `value:42`。② `1089.payload-owner-early-stop`：AV 42；AC PE 42，`live=0 31/31 arena_live=0 invalid=0`；A2R exe stdout `value:42`。③ `1089.cancel-during-suspension`：AV 42，stdout 解码 `twenty\ntwenty-two\n`；AC PE 42，`live=0 19/19 arena_live=0 invalid=0`；A2R exe stdout `twenty\ntwenty-two\nvalue:42`。工具身份：AV worker SHA-256 `81e21799ef3830685d38f012ae892ad87327a556cac5884115fa654abf4499b5`（avworker/1.0、av.closures/1、mir-lowering 10）；AC mn-worker SHA-256 `28efa3abbd6171d85a58e7468edd5b6867f5b06bb9b17fa9b79f4513888f6647`（mir-lowering 6）；A2R 实产 `manifest.json` 的 `source_sha256` 是落盘源材料的独立哈希轴（owned 例 `9fc288b610d6057c49a6c7567675fb4670d508689464b4620467f4a5f5591848`，不同于报告清单 `identity.source` 的 `77f2e5…`；例中 `source_files[0]` 对应清单源文件身份），不能把两轴写成同一哈希；三例产物 `a2x_lang_run.exe` 重跑 stdout 分别为 `value:42`/`value:42`/`twenty\ntwenty-two\nvalue:42`，报告 identity source 为 `77f2e5…`/`65f88e…`/`fbac88…`。三次 AC 首次分别含 `runtime_prepare` 5707ms，之后 57/66ms；原样产物保留到收尾。
- **V-03 / T-03**：同步复证 `1089.closed-before-first-next`、`1089.close-throws-then-terminal`、`1089.drain-finally-once` 共九格 PASS：AV 值 42、A2R 实产 exe stdout `value:42`；直接 AC 原始 PE 均 42，`MN-COLL live=0 invalid=0 arena_live=0`，allocs/frees 分别 13/13、33/33、27/27。结合本树 `aggregates_m2_965::{m2_v03…,m2_v08_close_fail_during_drain…,m2_v08_close_fail_on_break_and_explicit_close}` 17/17 通过，未发现需要修改 `agg_lower.rs` 的缺陷，语言实现未改；不是以新增测试替代原预算或原 oracle。新 Rust 用例直接二进制墙钟：交错测试 0.183s（libtest 0.14s），变异负控 0.068s（libtest 0.06s），均 <10s。
- **V-04 / T-04**：公有 `1089.close-finally-once` 的 `ac-direct` 仍是 SKIP；`auto-case run --case … --target ac` 因跳过项不在可选中集而返回契约错误 2（`matches no declared check`），identity-inventory 仍保留 SKIP 行。`scratch-close` 隔离套件（Auto 源字节不改；仅把该 `ac-direct` 块从 skip 改为活行 recipe `ac/mir-native-language-v1` 并去掉 `#ignore`/skip 元数据）直接 AC 首败：`mn.unsupported.frontend: Bind/source.nested-fn-no-capture: nested fn __nested_main_values cannot capture outer local closed`（`frontend_reject=1`，exit_code=null）。显式 `List<int>` 事件表合法对照 PASS、原始 PE 42。对照探针只加 `ac.source.modules.packages/v1` 后走包路由，绑定通过但运行转 `mn.trap.global-moved`；故现路径有两层边界：`ac_mn.rs` 仅在多文件或有包能力时发送 project，单源脚本投影将顶层 `var closed` 后的 `fn values` 当嵌套函数；而包路由仍死在生成器 finally 改写标量全局的原生表示。`1089.borrow-crosses-yield` 直接 AC 仍按原 oracle PASS（预期 `resolve/source.generator-borrow-param`）。保留原 SKIP 与分母，不改资格范围；根因、双路线证据与关闭条件登记为 `D-1371-01`，交 1375 复核。
- **完整视图首轮（T-05 部分）**：`cargo t @groups --run-prepared round-03/prepare/prepared.json --out round-03/final` 共 294.046s、driver 290.783s、退出 1。`case-ac-language-parity` PASS：633 PASS、346 SKIP、2109 NOT_RUN，invocation 91.597s；`case-a2r-language-parity` PASS：665 PASS、346 SKIP、2077 NOT_RUN，80.122s；`case-av-language-parity` FAIL：746 PASS、2 ERROR、346 SKIP、1994 NOT_RUN，115.546s。两项 ERROR 是无关的 Python/torch 用例 `py.slicing.1127.numpy-torch` 与 `py.float-args.1129.torch-lr-computed` 的 `av.resource.execution-wall`（foreign call exceeded wall budget / console preparation exceeded wall budget），不是生成器失败；用同一 prepared 清单隔离重放均 PASS（selected duration 2009ms / 2500ms，包装墙钟 11.272s / 11.337s）。按首次失败、隔离重放、未执行分开记录；未把 746/748 冒作全绿，AV 整组仍待空闲机器重验或由复审裁定归因。
- **文档沉淀（已提交 95edde0a5b）**：`docs/specs/auto-av/language-parity.md` 在 PLAN-1089 段补 PLAN-1371 的并存实例、调用方 List 持有与最终释放合同；`docs/specs/auto-test-case/language-feature-matrix.md` 更新 LFM-11 与 `D-1163-02`（现 1 OPEN，仅余 1084；三条 1089 关闭）及 `D-1144-01` 的 residual 处置；`docs/plans/KNOWN-DEBT-AND-RISKS.md` 记 `D-1163-02` 三行关闭、增加 `D-1371-01`。文档提交后 `git -c core.whitespace=cr-at-eol diff --check` 为 0；`spec-lint.py` 退出 1 仅因既存 4 个缺 `project.md` 的 ERROR，新改三文档无新增断链（已去掉新加的锚点避免该脚本不剥离 fragment 的告警）。待补：`ace-av` 完整组、`ace-native`、`ace-a2x`、`case-ace-m2-control-effects-965` 与后续独立复审/合并。
- **work→1372 关闭中失败次序**：`av.parity.1089.close-throws-then-terminal` 原输入在 AV/AC/A2R 三端均 PASS（AV 42；AC PE 42、`live=0 allocs=frees=33/33 invalid=0`；A2R 实产 exe `value:42`）：`next()` 先给 40，首次 `close()` 的 finally 只把事件表推到 1 个 2 并抛出 `"close!"`；外层 catch 收到该错误后第二次 `close()` 不再重放或抛出，随后 `next()` 为 None，程序以 42 结束。此顺序供 1372 对照跨帧错误/写回；本计划不改异常 lowering。
- **work→1375 逐行对账**：`D-1163-02` 的 `1089.owned-list-items`（source `77f2e54b…`，AV 42、AC PE 42 28/28、A2R `value:42`）、`1089.payload-owner-early-stop`（`65f88ef5…`，42、PE 42 31/31、A2R 42）、`1089.cancel-during-suspension`（`fbac889a…`，42、PE 42 19/19、A2R `twenty\ntwenty-two\nvalue:42`）三条均由 OPEN 转复证 PASS；`close-finally-once` 仍为直接 AC 具名 SKIP（直接源路由 `source.nested-fn-no-capture`，包路由对照 `mn.trap.global-moved`；identity issue `D-1144-01` + 新登记 `D-1371-01`），AV/A2R/A2PY 行仍 RUN，分母不变（29 生成器 Case；AC 28 RUN+1 SKIP）。请 1375 用本轮 suite SHA `939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc` 与 `probe-summary.json` 重建键；本段是 work 交接，最终以复审签核与归档后计划为准。

- **ace-av 完整组（work，round-05）**：首次 `cargo t ace-av --prepare-only --out round-04/prepare` 因 D 盘不足 2 GiB 被固定测试脚本前置拒绝（exit 2，618.604s，未启动测试）；已核验仅删除自己专树的可重建 `target/debug/incremental`（11.14 GiB 标题大小，5.482s），释放后 D 盘 13.826 GiB 空闲。重试 prepared 清单退出 0（12.312s，`fixed-test-prepared/1`、1 invocation、source_state `b13dbcf59b15e271118209f94e023f96a06637f43a1a758201681dc3dce3773b`）；`cargo t ace-av --run-prepared … --out round-05/run` 执行 2605 tests：**2598 passed、7 failed、35 skipped**，nextest 397.304s、driver 413.309s、exit 1。7 个失败全部是既有 signal/taskgroup/thread 测试的**10s wall-time 断言**，其 stdout 先声明功能 PASS：`process_signal_tty_1233` 3 例（36.9–38.4s）、`reactor_taskgroup_1234` 2 例（36.7–36.8s）、`thread_atomic_1241` 2 例（18.995s、30.266s）。用同一 prepared 清单逐个 `--run-prepared --test-name` 隔离重放：**7/7 PASS**，exec_time 0.509–1.640s，driver wall 13.893–20.095s（gate=true）；据此保留首轮失败并按并发计时边界记录，不改这些既有测试的 10s 预算、不计为新增测试超时、不把 2605 中的 7 红当作绿。`ace-av` 整组单次全绿仍在后续空闲窗口复核。

- **冻结源态 b13dbc… 的语料视图全绿（work，round-06/07）**：提交文档后 `round-03` 旧清单因 `source/input state changed since preparation` 被拒绝（exit 2、1.562s、无测试），故在当前 HEAD `95edde0a5b` 同源态重准备。`round-06`：`cargo t case-av-language-parity --prepare-only` 10.878s；`--run-prepared` exit 0、gate true、driver 142.963s、invocation 135.967s，748 PASS / 346 SKIP / 1994 NOT_RUN（全部选中执行 748）。`round-07`：`case-ac-language-parity case-a2r-language-parity --prepare-only` 21.95s；`--run-prepared` exit 0、gate true、driver 237.251s：AC 633 PASS / 346 SKIP / 2109 NOT_RUN、invocation 147.271s；A2R 665 PASS / 346 SKIP / 2077 NOT_RUN、invocation 82.813s；`prepared_source_state=source_state=b13dbcf59b15e271118209f94e023f96a06637f43a1a758201681dc3dce3773b`。这样首轮 AV 两例 Python/torch wall-budget ERROR 经单独重放已 PASS，且 AV 全视图在冻结源态单独重跑整组 PASS；未改变预算/样本/排除。

- **case-ace-m2-control-effects-965（work，round-08）**：该固定组配置无 `target`，`cargo t case-ace-m2-control-effects-965 --prepare-only` 生成空 `tool_env` 的 1 invocation 清单（0.004s）；`--run-prepared` 按设计报 `PREPARATION_REQUIRED: missing or ambiguous case-parent`（exit 2、未运行，非产品失败，记录为测试包装器边界）。改用 `round-06` 同提交、同源态 `b13dbc…` prepared 清单中的 `case-parent`/AV 工具与环境，直接 `auto-case run --suite …/control_effects.suite.ad --out round-08/run-direct`：**15 PASS、0 FAIL/SKIP、load_errors=0、coverage_gaps=0**，exit 0，1.669s。原 `av-control` 生成器/控制流例全部实跑通过（其中值正例原始输出 42；诊断例保持原 oracle）。未改该组配置或预算。

- **ace-native 与 ace-a2x 完整组（work，round-09）**：`cargo t ace-native ace-a2x --prepare-only --out round-09/prepare` exit 0、68.133s；`--run-prepared` exit 0、gate true、driver 177.967s，`prepared_source_state=source_state=b13dbcf59b15e271118209f94e023f96a06637f43a1a758201681dc3dce3773b`。`ace-native` PASS：540 executed/PASS、0 excluded、errors=[]、invocation 84.863s；`ace-a2x` PASS：713 executed/PASS、15 条原有 excluded（`::performance::` 等）、errors=[]、invocation 93.066s。未放宽原排除。至此计划点名的 `ace-av`/`ace-native`/`ace-a2x` 完整职责组、三类语料视图与控制流套件均有执行收据；`ace-av` 的 7 条并发计时首败见上条并已全部隔离重放绿，待空闲窗口复核整组。

- **ace-av 空闲窗口整组重放 PASS（work，round-05 run-alone）**：确认机器无其他 Cargo/rustc/cargo-nextest 作业后，用同一 prepared 清单（source_state/prepared_source_state=`b13dbcf59b15e271118209f94e023f96a06637f43a1a758201681dc3dce3773b`）在新输出目录 `round-05/run-alone` 重跑 `cargo t ace-av --run-prepared …`：exit 0、gate true、driver 222.420s、invocation 222.384s、**2605 executed/PASS、0 failed、errors=[]、excluded=1（既有 ignored `publish_1147::pub_1147_race_helper`）**。首轮的 7 条计时红与隔离重放都保留在记录中，本组最终以这次无竞争的整组 PASS 作收据；不改测试预算或排除。

2026-12-17 · stage: work · PLAN-1371 r1 · outcome: pass · next: review（T-06）· worktree `D:/autostack/.wt/lang-1371/auto-lang` branch `plan-1371-dev` clean，候选 HEAD `95edde0a5b`（父 `939463bb4a`；基线 `f47feff871`），无未提交实现改动。work-owned AC-01/02/03 与 V-01～V-05 已有上列实测：新增双实例/最终持有人/负控测试 2/2 且单例墙钟 <0.2s、`aggregates_m2_965` 原模块 17/17、三条 `D-1163-02` 九格 42、关闭路径九格、`close-finally-once` 双击跳过根因与显式对照、三类完整语料视图、`ace-av`/`ace-native`/`ace-a2x` 完整组、control-effects 15/15。计划无实现缺陷需修；SD-01/SD-02 草案已在候选提交，待复审签核；AC-04/AC-05 留 review/merge。依赖：同仓无新增外部依赖变更，工具链与本轮双提交绑定；首败、重放、未执行和原有排除均保持分离。

2026-12-17 · stage: review · PLAN-1371 r1 · review_scope: final · outcome: pass · next: merge（T-07）· reviewer `reviewer-1371 independent subagent`（独立上下文，只读复审；正式记录 [Review](../../reviews/plan-1371.md)，reviewed_commit `95edde0a5b2cc8bf0e10e5b0c62cfc7514c88088`，reviewer 报告 SHA-256 `2ff6b2e9d7354dc7c152e55eaa76b47ab75367e00127eee25a88df3474a92b60`，催收 docs-only `17ce559109` 落盘）。AC-01～AC-04 经独立重算原始回执/差异并只读重放新增 2 测试（0.219s）与模块 17/17（0.191s）确认通过；无阻断发现，N-01～N-06 为非阻断措辞/包装器/既有排除/归档链接记录。N-01/N-02 已随 docs-only `55fa0178f6` 收窄（三端显式对照措辞、错误路径按计数相等；代码字节不变）。`supersedes_spec_components`=两项 SD、`new_spec_components=[]`、`touched_goals=[GOAL-001,GOAL-003]`。AC-05（冻结并集、落主线、归档、复核/清理）仍归 merge。

2026-12-18 · stage: merge · PLAN-1371 r1 · outcome: pass · landed `e361073e5a7f2ea48c71fce73117535268181970`（`master` 由 `e8461517c22d816629cc48c04edaba3b7c52ebd9` 经 `git merge --ff-only plan-1371-dev` fast-forward；无 merge commit）。Review 原绑定 `95edde0a5b…`；评审文档 docs-only `17ce559109`、N-01/N-02 收窄 `55fa0178f6`；随后为保留并行交付两次 rebase 到最新 master，最终四提交映射为 `939463bb4a→34de6a1cb9`（测试，等价）、`95edde0a5b→19820db465`（证据文档）、`17ce559109→0d246896f5`（正式 Review）、`55fa0178f6→e361073e5a`（措辞）；`git range-diff d690e58dc4..3cffbc99a9 e8461517c2..e361073e5a` 四项全 `=`。并行冲突仅在矩阵 `D-1145-05/06` 行，保留 PLAN-1370 的 CLOSED 事实与本案三行/RESIDUAL 更新。确认最新 `master` 后准备 `round-16`（6 invocations、prep 512.909s、`source_state=prepared_source_state=65f786d6c581e06d9d94ed06991edcc0d214608357a1a47cfc5a591d1ee01cf4`），同一 prepared 清单 `cargo t ace-av ace-native ace-a2x case-av-language-parity case-ac-language-parity case-a2r-language-parity --run-prepared … --out round-16/run`：exit 0、gate true、driver 741.863s；`ace-av` **2613 executed/PASS**、excluded=1（既有 ignored race helper）、errors=[]、invocation 307.595s；`ace-native` **540 PASS**、excluded=0、invocation 92.387s；`ace-a2x` **713 PASS**、excluded=15（既有）、invocation 67.043s；AV 语料 **752 PASS / 348 SKIP / 2000 NOT_RUN**（121.301s）；AC **635 PASS / 348 SKIP / 2117 NOT_RUN**（75.208s）；A2R **669 PASS / 348 SKIP / 2083 NOT_RUN**（72.517s）。同源工具另直跑控制流套件 `control_effects.suite.ad`：**15 PASS / 0 FAIL/SKIP**、load_errors=0、coverage_gaps=0、1.546s（固定组仍无 target/tools 的包装器边界）。中间 rebase/并发窗口的已知计时类首败（PyTorch 墙钟、HTTP framing 偶发缺请求）逐轮保留，HTTP 单例已隔离重放 PASS；最终无障碍冻结并集全绿，未改预算、样本或原排除。AC-05 交付/冻结并集/归档链接核验通过。清理：fresh `wt-guard.ps1` **clean**（exit 0），移除已合入的 worktree、分支 `plan-1371-dev` 与空组目录；删除本计划唯一材料 scope `D:/autostack/plan-artifacts/plan-1371`（**40619 files / 25224 dirs / 8,566,524,030 logical bytes**），保留登记置 `deleted-at-merge (no holds)`，无其它 plan-1371 残留。未触发本计划新增 `cargo t all`（1371 非 10 倍数、非具名里程碑）；PLAN-1370 的到期批次与外部 S-07 pin 红各自归其记录，本报告不冒领全量批次绿。

## 10. 待澄清事项

生成器原有关闭语义已定。扩大直接 AC 的全局捕获范围须由前端与原生负责人确认，既有承诺内的缺陷回原实现，不得自行增加跳过。
