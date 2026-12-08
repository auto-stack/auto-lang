---
plan_id: PLAN-1267
status: archived
feature_name: ACE Linux 异步、任务与 Actor 调度验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1264, PLAN-1262]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1267 · ACE Linux 异步、任务与 Actor 调度验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 异步、任务与 Actor 调度 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `experimental/ace/crates/sched-runtime/src/lib.rs`（Linux 路径候选）、`experimental/ace/crates/native/src/linux_lang.rs` 及现有 Windows `case-ace-m2-scheduler-968`。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1267/auto-lang` 与分支 `plan-1267-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1267/` 和 `/home/visus/plan-artifacts/plan-1267/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1264、PLAN-1262。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 42 个 Case，105 项启用、19 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 42、直接 AC 23、A2R 40。冻结现行作者清单、具体检查身份及预期。任何模块中缺少某个后端检查的 Case 须按原生产者合同判定适用性。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 任务、Actor、Future 与调度语义 | `17_async/tasks-actors.case.ad` | 42 | 105 / 19 | 参考 675 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

承接 `D-1181-01` 未完成的 `sched-runtime` Linux 臂。先从一正一负探明 ELF 目标、ABI、静态链接及 scheduler 实际轮转，再最小补齐 Linux 路由。区分 19 项现有 AC 跳过、两个未声明的 A2R 义务和 Windows 工具档债 `D-1129-06`。冻结各次工具档及同档证据。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-ac/linux-native-platform.md` | 记录 Linux `no_std` `ace-sched-runtime` 裸 syscall 原语层、`emit_language_sched_unit_elf_with`、`sched_callees_for_target`、`emit_sched_language_wrapper_elf` 与 `linux_lang.rs` `sched` 臂（关闭 `D-1181-01`）。对应 AC-03、AC-06 |
| SD-03 | `docs/specs/auto-test-case/ace-linux-suite.md` | 记录 `prepare_ace_linux.py` 构建 `libac_sched_runtime.a`、`judge_language_ac` `sched` 臂 `MN-LANG-EXIT` 认证与 `judge_language_a2r` 非零退出 → `run / a2x.program-exit`。对应 AC-03、AC-06 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1090.ask-reply` | 真实调度下发送、回复与收取按原顺序发生 |
| V-02 | `av.parity.1090.closed-send` | 关闭后发送观察原状态，区分新发与已在途 |
| V-03 | `av.parity.1145.future-await-resume` | 真实挂起后恢复，保留前后 trace、退出与资源终态 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `case-ace-m2-scheduler-968`、`ace-native`、`ace-abi`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

## 7. 验收标准

- **AC-01**（work）冻结来源、工具、平台及全部 Case/Check 义务。现行行数与缺项逐项对账，前置计划证据可定位。
- **AC-02**（work）第 6 节代表路径从原作者数据到目标执行或预期诊断贯通。正反控制按原检查互相区分。
- **AC-03**（work）明确最小修复和生产者。适用检查双平台通过，受影响的邻例有原生命令和回执。冻结前已知跳过、缺检查和旧 VM 义务均有逐项处置。
- **AC-04**（work）各包结果可复验且无漏选、重选。双平台验收回执绑定源与预期。范围内必验项不得以环境失败或未执行关闭。
- **AC-05**（work）实测各包成本并对账本批的跨批承接义务。给出回执、支持边界和剩余项的关闭条件。
- **AC-06**（review）独立核对原义务守恒、关键控制、修复路径、复跑记录和规范增量，结论绑定冻结修订。
- **AC-07**（merge）执行交付所需固定组，回读落地规范，更新路线并归档、清理已登记材料。

## 8. 执行步骤

- [x] T-01 冻结选择和工具。owner_stage `work`。核对依赖和 v2 投影，写出当前逐行身份、来源和 Windows 首跑。AC-01。
  - `[✅]` 专树 `D:/autostack/.wt/lang-1267/{auto-lang,auto-down,auto-ui}`（`plan-1267-dev` 基面 `master@61b499b931`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；`17_async/tasks-actors.case.ad` 投影为 **42 Case / 105 三端启用 / 19 具名跳过**（`av` 42、`ac-direct` 23 + 19 跳过 [`D-1144-01`/`D-1144-C1` owner `PLAN-1068`]、`a2r` 40 + 2 未声明 [`av.parity.1090.typed-handle-return`, `legacy.cookbook.asynchronous.002_timeout`]；另有 13 项历史 `vm-stdout` 维持 `AV-ONLY-1078-1096` owner `PLAN-1078`）。Windows 基线（`run-7uqnagmv`，221.54s）：`case-ac-language-parity` 528/528 PASS（本批 23 PASS / 19 SKIP）、`case-a2r-language-parity` 544/544 PASS（本批 40/40）、`case-ace-m2-scheduler-968` 11/11 PASS、`case-av-language-parity` 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR（本批 42/42 PASS）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seed`（V-01～V-03 3 Case / 9 检查；425.15 MiB，准备 184.63s，`tar | ssh` 29.33s，清单 `6a20686f...`）Aunix 实跑（0.436s）：**5 PASS / 3 FAIL / 1 SKIP**，精准复现两条根因：(a) `D-1181-01` 直接 AC 缺失 Linux `sched-runtime`（`ask-reply`/`closed-send` 报 `native.sched-unsupported`）；(b) `av.parity.1090.closed-send` `a2r` 缺非零退出 → `run / a2x.program-exit` 判定。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。先以代表行确认路径，再执行本批完整选择并修复实际失败。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 根因修复提交 `14b9f7b3cfc039e4ad7c2191fca06e4ff223e75f`：
    1. `experimental/ace/crates/sched-runtime/src/lib.rs`：新增 `#[cfg(all(target_os = "linux", target_arch = "x86_64"))]` 零 libc 裸 syscall 原语层（`SYS_MMAP`/`SYS_MUNMAP`、`FUTEX_WAIT_PRIVATE`/`FUTEX_WAKE_PRIVATE` `SrwLock`/`CondVar`、`SYS_CLONE` + `CLONE_CHILD_CLEARTID` 线程与共享 futex join、`SYS_NANOSLEEP`、`SYS_GETTID` 键控 TLS 槽位、`SYS_WRITE`/`SYS_EXIT_GROUP`、`mn_sched_net_drain`），Windows leg 保持原样。
    2. `experimental/ace/crates/native/src/{emit.rs,sched.rs,linux_lang.rs}` 与 `examples/ace-linux-ac-lang.rs` + `scripts/prepare_ace_linux.py`：新增 `emit_language_sched_unit_elf_with`、`sched_callees_for_target`（修复 SystemV `rdi` vs Win64 `rcx` 调用约定）、`emit_sched_language_wrapper_elf` 与 `linux_lang` `sched` 臂，交叉构建并链接 `libac_sched_runtime.a` 且全数通过零动态依赖审计。
    3. `scripts/ace_linux_suite.py` 与 `scripts/tests/test_fixed_groups.py`：对齐 `judge_language_a2r` 非零运行时退出 → `run / a2x.program-exit` 与 `judge_language_ac` 对 `arm == 'sched'` 的 `MN-LANG-EXIT <nonce>` 尾行认证。
  - `[✅]` `ace-native --lib` **42/42 PASS**、`test_fixed_groups.py -k linux_language` **6/6 PASS**。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结提交 `14b9f7b3cfc039e4ad7c2191fca06e4ff223e75f` Aunix 单包实跑（`t04/bundle-async`：42 Case / 124 检查；668.16 MiB，准备 70.74s，`tar | ssh` 50.85s，运行 4.012s，清单 `ddf2a60b57dae03fa4e5d41c9a675be146d2cda05e1edc83720b72495a8fc050`）：精确 **105 PASS / 0 FAIL / 19 SKIP**（`work_leftovers: []`，与 `t01/ledger.json` 124 项 1:1 一致）；`--stage hello`/`repl`/`tests` 全部 `exit 0`；负控 1 `exit 2`、负控 2 `exit 1`（`104 PASS / 1 FAIL / 19 SKIP`, `passed: false`）。
  - `[✅]` Windows 同冻结提交固定组（`run-o66s_z_d`，227.16s）：`case-ac-language-parity` 528/528 PASS（本批 23 PASS / 19 SKIP）、`case-a2r-language-parity` 544/544 PASS（本批 40/40）、`case-ace-m2-scheduler-968` 11/11 PASS、`infra-fixed` PASS、`case-av-language-parity` 本批 42/42 PASS（仅含 1 条范围外既有 `py.float-args.1129.torch-lr-computed` ERROR）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01～SD-03 已写入并在 `plan-1267-dev` 提交；`D-1181-01` 已具名关闭条件完备，待 T-07 合入时在 `KNOWN-DEBT-AND-RISKS.md` 标记 CLOSED；成本基线交下一批 `PLAN-1268`（`16_comptime`+`18_metadata`+`20_script`+`21_composition`，45 Case / 124 启用 / 5 跳过 / 2 仅旧 VM）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 独立核对代码提交 `14b9f7b3cf`、规范提交 `debec11fb6` 与 `master@61b499b931` 无冲突 `merge-tree` (`3708422f71`)；核对 `17_async` 42 Case / 124 检查 1:1 守恒、Aunix 105 PASS / 0 FAIL / 19 SKIP、正反控 `--stage hello`/`repl`/`tests` 全过、Windows 固定组与 `D-1181-01` 关闭条件全部满足。结论：PASS。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` 已通过 `git merge --no-ff plan-1267-dev` 合入 `master`（合并提交 `644d0344c3eabdb469b718d9503de04d9dd59fb0`）；主线落地验证 `python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language` 6/6 PASS；SD-01～SD-03 已落地；已更新路线文档、在 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 关闭 `D-1181-01`，并完成双端暂存删除与归档。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1267 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。

2026-12-08 · stage `review` · 绑定修订 `14b9f7b3cfc039e4ad7c2191fca06e4ff223e75f` / `debec11fb6b94b1e3173acd5f4120a18bef753ec` · outcome `pass` · next `merge`。独立复审核验 `ace-sched-runtime` Linux x86-64 `no_std` 原始系统调用层、`native` `sched` ELF 臂与 `CallConv::SystemV`、`judge_language_ac`/`judge_language_a2r`、SD-01～SD-03 规范增量与双平台冻结回执，无未批准延迟或 workaround。

2026-12-08 · stage `merge` · 合并提交 `644d0344c3eabdb469b718d9503de04d9dd59fb0` · outcome `archived`。
- 落地复验：`python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language` 6/6 PASS；SD-01～SD-03 均已落地 `master`。
- 债务关闭：已在 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 将 `D-1181-01` 标记 `CLOSED`。
- merge-time 清理与路径对账：Windows `D:/autostack/plan-artifacts/plan-1267/`（15,668 文件，2,757,760,458 B）与 Aunix `/home/visus/plan-artifacts/plan-1267/`（685 文件，2,295,997,593 B）已整目录删除，无任何遗留 `*1267*` 散落路径。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
