---
plan_id: PLAN-1140
status: archived
feature_name: "共享语言语料两级编号与控制流试点"
author: [Codex]
created_at: 2026-11-25
updated_at: 2026-11-26
plan_revision: 1
depends_on: [PLAN-1078, PLAN-1096, PLAN-1139]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: ["GOAL-016: 测试语料组织与门禁基础设施（类别/标题编号规则）"]
affects: [auto-test-case, auto-av]
current_step: 6
total_steps: 6
---

# [PLAN-1140] 共享语言语料两级编号与控制流试点

## 0. 变更摘要

2026-11-25 起草。采用类别编号和类别内用例编号，先验证 `01_controls`，试点通过后扩展到 `language.suite.ad` 的全部共享用例。

## 1. 目标

读者可以按语言特性找到用例，并在同一类别中从基础行为读到边界、错误及组合行为。旧 Case ID 和各后端 check 保持可定位。一个用例只登记一个主类别，同一份 Auto 源或工程闭包继续供多个后端选择。

## 2. 架构方案

在现有 `language/` 作者根以 `01_controls` 形式命名类别。文件可按子主题组织，用例标题用 `010_if_true` 形式，类别和标题合在一起就是可读编号 `01_controls_010_if_true`。现有 `id` 保持稳定。未来新用例的 `id` 使用可通过现有校验的 `lang.01_controls_010_if_true` 形状。使用现有 suite 的显式路径和文件内声明顺序进行编排，各后端按原目标和 recipe 选择检查。

## 3. 技术栈

`crates/auto-lang/test/cases/language.suite.ad`、现有 `language/` 作者文件、`language/migration/legacy-map.tsv`、`crates/auto-lang-core/src/legacy_doc_for_trans.rs` 及 TestCase 固定组。标准实施树为 `D:/autostack/.wt/lang-1140/auto-lang`，分支 `plan-1140-dev`，需要时同组准备 `auto-down`。

## 4. 需求分析与背景调查

主检出基线 `3cca8d352`。取材于[规范总览](../../specs/overview.md)、[共享语料规范](../../specs/auto-test-case/feature-organized-corpus.md)和[原设计](../../design/testing/ace-feature-organized-autodown-corpus.md)。用户授权先实施控制流试点，验证通过后推广到全部共享语言用例。

当前总 suite（2026-11-25 起草时点）引用 35 份作者文档、含 598 个 Case；PLAN-1137 随后追加 1 文件 19 例，实施基线实测 36 份 / 617 例（见 §9）。基本 `if` 与 `for` 有样本放在 `errors/catch-finally.case.ad`，短路样本放在 `basics/expressions.case.ad`。`valid_case_id` 要求 ID 小写字母起首。`CanonicalVmCases` 只接纳原 ID 与新 ID 相同、状态为 `mapped` 的兼容项。AAC 测试还直接以文档路径和标题读取 `basics/expressions.case.ad` 的 `baseline-value`。全量迁移前须枚举同类直接读者，逐项切换并复验。

## 5. 详细设计

- 编号顺序在每类内留空号。按主要断言归类，若还覆盖其他特性，沿现有标签标注。完成后的排序用于浏览和发现，运行继续使用各固定组的调度与平台规则。
- 试点移动原 Case 块至 `language/01_controls/branches-loops.case.ad`，按下表改标题，完整保留标题以外的字节、源码、逻辑虚拟路径、Case ID、后端检查、oracle 和 `#ignore`。新增 suite 引用，移除原作者里的对应块。保留直接读取的 `baseline-value`。

| 新标题 | 现有 Case ID |
| --- | --- |
| `010_if_true` | `legacy.04_control_flow.001_if_true` |
| `020_if_false` | `legacy.04_control_flow.002_if_false` |
| `030_if_else_if` | `legacy.04_control_flow.003_if_else_if` |
| `040_if_with_bool` | `legacy.04_control_flow.004_if_with_bool` |
| `050_for_range` | `legacy.05_loops.001_for_range` |
| `060_short_circuit` | `av.parity.1078.short-circuit` |
| `070_if_in_array` | `legacy.04_control_flow.005_if_in_array` |
| `080_conditional_list_effects` | `av.parity.1087.conditional-list-effects` |

> 2026-11-26 实施修正（T-02）：标题分隔符改用 `-`（`010-if-true`，编号不变）。真实读取器
> `crates/auto-test-case/src/author.rs` 的 `## Case:` 名称只接受 `[a-z0-9-]`（author.rs
> 668-680），`010_if_true` 的 `_` 会被 `用例名 ... 只能由 ASCII 小写字母、数字和连字符组成`
> 拒绝（实测 lint exit 2）。Case ID 不变；SD-01 按 `NNN-slug` 记录编号规则。


- V-01/V-02 通过后按主断言为剩余 Case 定类别和编号。在试点已保留的空号中按需插入；先识别直接引用，再调整文件与 suite 顺序。阶段完成条件包括每个 Case 恰有一个作者、选择集与源/预期身份对账、全部受影响消费者按新路径读取。历史归档收据仍以原源码提交为其身份依据。

| 规范增量 | 目标 | 变化与验收 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 增补编号、主类别和旧 ID 兼容规则。以 AC-01～AC-03 的实验证据为准。 |

## 6. 测试设计

| ID | 对应验收 | 验证方式 |
| --- | --- | --- |
| V-01 | AC-01 | 试点前后以真实 TestCase 读取器对账 `(case_id, check_id, target, recipe, ignore)` 集及源码/预期摘要。8 个 Case 只变标题和作者位置，套件仍为 617 个 Case（起草时 598；PLAN-1137 追加 19 例）且无重复引用。 |
| V-02 | AC-02 | 从 AV 入口实跑试点 8 例。核 5 条既有 A2R 检查的选择及基线结果，复跑其中可稳定执行的对照。通过旧 VM 读取路径验证迁移项和至少一个原预期。 |
| V-03 | AC-03 | 全量完成后按基线逐项核选中集合、源码、预期、表项和直接读取的路径/标题；重放发生路径变化的受影响读者。在冻结提交运行实际受影响固定组。 |

优先使用 `cargo t case-av-language-parity case-a2r-language-parity`，旧读取器和语料治理按实际触面接 `vm`、`corpus`。全量阶段若涉及 A2PY、AC 或 AAC 直接读者，同步核其常规组及共享视图。执行结果与各后端原基线区分。Linux/WSL 腿遵守现有平台规则。1140 交付后的到期批量回归按仓规另行记账。

## 7. 验收标准

- [x] AC-01 · owner_stage=`work`。V-01 通过，编号、作者位置和 ID 解析的关系可复核。
  - 2026-11-26：基线 36 文件 / 617 Case / 1003 检查（规范 §4 的 598 是 PLAN-1137 追加前的起草值（已含 1136），按实测基线对账）；迁移后 37 文件 / 617 Case，1003 条检查的 `(case, check)` 集与 `source_sha256`/`oracle_sha256`/`expected_exit`/`recipe`/`state` 零差异，仅 8 个 Case 的 `case_file` 变化。见 §9。
- [x] AC-02 · owner_stage=`work`。V-02 通过，真实运行和旧读取器具备试点证据。
  - 2026-11-26：AV 入口实跑 8/8 PASS（单例 2.96–5.83s，含父进程启动；每条报告 `1003 条 = PASS 1 / SKIP 178 / NOT_RUN 824`）；A2R 选择 5/5 命中且 source/oracle 与基线一致；旧 VM 读取路径 6/6 解析到新作者并保留原 oracle。A2R 实跑重放待工具准备（`a2x` release），见 §9 遗留项。
- [x] AC-03 · owner_stage=`work`。仅在试点通过后推进 V-03，所有共享用例得到唯一类别和有序编号，兼容读者逐项复验。
  - 2026-11-26 修复 review r2 的文档侧 findings（F-01 断链、F-02 散文误改、F-03 注释残留）后重开完成；复验结果见 §9 work 修复记录，待定向复审确认。
  - 2026-11-26：617 例全部落入 23 个编号类别并有 `NNN-slug` 标题；21 例按主断言迁移；读者逐项复验见 §9（AAC 1046 语料 8/8、AV 语料读者 27/27、A2X/A2PY 51/51、ABI 30/30、bridge 语料 2/2 等），冻结提交 AV 视图 599 PASS + 1 条隔离复跑 PASS 的环境 ERROR。
- [x] AC-04 · owner_stage=`review`。从实际差异和结果独立核验 AC-01～03，检查无遗漏或新增未选行，冻结规范增量。
  - 2026-11-26：独立复审 r3 在 `22ce814b3` 给 `pass`，F-1140-R2-01..07 全闭、无新增 finding。
- [x] AC-05 · owner_stage=`merge`。冻结验证、归档和清理完成。
  - 2026-11-26：见本节 merge/cleaned 回执；批量回归按 due check 交 regress。

## 8. 执行步骤

- [x] T-01 准备工作树与试点基线。owner_stage=`work`。核实施树和选中检查身份。
  - 2026-11-26：`D:/autostack/.wt/lang-1140/auto-lang` @ `plan-1140-dev` 从 master `45d427e0d` 建立（上一轮 `git worktree add` 的 refs 锁权限问题已不存在，实测 refs/heads 可写）；材料目录 `D:/autostack/plan-artifacts/plan-1140/`。基线 `auto-case lint` 36 文件/617 Case、inventory 1003 检查、suite sha256 `7943fa80b689…`。
- [x] T-02 迁移八个控制流用例。owner_stage=`work`。按 §5 修改现有作者和 suite，完成 V-01。
  - 2026-11-26：8 个 Case 块整块移至 `language/01_controls/branches-loops.case.ad`（37 文件/617 Case），仅标题改为 `010-if-true`～`080-conditional-list-effects`；块体（标题行以外字节）SHA16 8/8 与原块相同；源作者 `catch-finally` 36 例、`expressions` 2 例，其余块字节零变化；suite 首行新增唯一引用。V-01 见 §9。
- [x] T-03 验证试点能否推广。owner_stage=`work`。执行 V-02，按 AC-01/02 做阶段判断。
  - 2026-11-26：V-02 通过（AV 8/8、旧 VM 6/6、A2R 选择 5/5），判定试点可推广。
- [x] T-04 推广至全部共享语言用例。owner_stage=`work`。试点通过后按 §5 整理剩余作者，完成 V-03。
  - 2026-11-26：review r2 的 F-01～F-06 已在 `3969361d5` 修复（文档断链/误改、注释残留、SD-01 精度、计划簿记、scratch 登记）。
  - 2026-11-26：语料与读者切换提交 `0b8979352`、标题前缀读者 `12ab5eb11`、参考夹具键 `6dc0abe41`；V-03 的冻结 AV 视图、A2R 定向重放与读者重放全部记录在 §9。
- [x] T-05 独立复审。owner_stage=`review`。核试点、全量映射和规范候选。
  - 2026-11-26：独立复审子代理 final pass（reviewed_commit `22ce814b3`），见 §9。
- [x] T-06 冻结验证与归档。owner_stage=`merge`。验证有效结果，按仓规落地与清理。
  - 2026-11-26：ff-only 落地 `b92de0193`、规范落地校验、归档 `52aa03ae4`、worktree/分支/组目录与 scratch 清理、登记表刷新。

## 9. 复审记录

2026-11-25 · `stage: new` · `PLAN-1140 r1`。内存预演把上述八个 Case 挪到第 36 份文档。598 个 Case ID 和全部标题以外的 Case 块字节逐一相同，8 条 AV 和 5 条 A2R probe 随原 Case 移动，全套各 recipe 的计数保持，7 条依原 ID 定位的旧 VM 映射仍能找到原检查。这是静态预演，真实 TestCase 装载和后端执行待 T-02/T-03。

T-01 阻塞。`git worktree add -b plan-1140-dev D:/autostack/.wt/lang-1140/auto-lang master` 返回 255，Git 无法创建 `.git/refs/heads/plan-1140-dev.lock`（`Permission denied`）。实施树未登记。已有开工授权，待具备 Git 元数据及标准实施目录写权限的执行环境继续 T-01。

2026-11-26 · `stage: work` · `PLAN-1140 r1` · `T-01/T-02` · `outcome: pass（阶段内）` · `worktree: D:/autostack/.wt/lang-1140/auto-lang` · `branch: plan-1140-dev` · `base_commit: 45d427e0d`。

- 上一轮 T-01 的 refs 锁权限阻塞已消失（`refs/heads` 实测可写）。工作树按仓规建立，材料只在 `D:/autostack/plan-artifacts/plan-1140/`。
- 基线（真实读取器 `auto-case`，debug 构建 1m55s）：`lint` = 36 文件 / 617 Case / 全引用准入通过，exit 0；`inventory` = 1003 条检查，suite sha256 `7943fa80b6892167…`；`list` 55785 B。规范 §4 的"598 Case"为 PLAN-1136/1137 追加前旧值，本次按 617 实测基线对账，不缩分母。
- 试点迁移：8 个 Case 块从 `errors/catch-finally.case.ad`（7）与 `basics/expressions.case.ad`（1）整块移到 `language/01_controls/branches-loops.case.ad`；仅标题按 §5 改名，块体（标题行外全部字节）SHA16 8/8 与原块相同（`c2b5dfaf…`/`dd09df1c…`/`0c3765bd…`/`a8ec36bb…`/`e416790d…`/`dc811623…`/`69794e1e…`/`7d74eb24…`）。原文件其余块的标题序列与字节零变化（keep 36+2）。
- 迁移后 `lint` = 37 文件 / 617 Case / 准入通过，exit 0；`inventory` 1003 条检查，与基线逐键对账：`(case, check)` 集完全相同，`source_sha256`/`oracle_sha256`/`expected_exit`/`adapter`/`action`/`recipe`/`profile`/`state`/`skip_reason`/`tier` 零差异；仅 8 个 Case 的 `case_file` 变为新作者路径，Case ID 617/617 不变，无重复引用。suite 首行新增唯一 include。
- 实施修正（见 §5 表下注）：`## Case:` 名称只接受 `[a-z0-9-]`，§5 的下划线标题形状不可装载；改用 `010-if-true` 形状（编号/ID/作者位置不变）。这是读取器既有准入，不属放宽。
- 证据材料（本地 scratch，merge 时折叠后删除）：`baseline/{lint.txt,inventory.json,list.tsv}`、`after-pilot/{inventory.json,list.tsv}`、`pilot_move.py`、`verify_pilot.py`；inventory SHA16 `f22d13fa0d384937`（baseline）/`e7ce91ff0504d853`（after）。
- `next: work（T-03/V-02：AV 入口实跑试点 8 例 + A2R 选择核对 + 旧 VM 读取路径）`。

2026-11-26 · `stage: work` · `PLAN-1140 r1` · `T-03` 在途（AV 实跑待机器空闲）。

- A2R 选择核对（真实读取器 `auto-case inventory`）：8 个试点 Case 中有 5 条 `ac-a2r/hir-language-run-v1` probe/run 被选中（`if_true`/`if_false`/`if_else_if`/`for_range`/`short-circuit`），state 全 `RUN`，source/oracle 摘要与基线一致（与 V-01 零差异一致）；`if_with_bool`/`if_in_array`/`conditional-list-effects` 无 A2R 检查，符合原声明。
- 旧 VM 读取路径（真实 `CanonicalVmCases::find`，临时探针源码留 scratch、已从工作树删除）：6 条 identity-preserving 迁移（if_true/2、if_false/2、if_else_if/3、if_with_bool/`I won!`+`succ`、if_in_array/`["osal", "al"]`、for_range/45）从 `test/vm/**` 旧路径解析到新作者 `01_controls/branches-loops.case.ad`，check 集与原 oracle 文本不变；short-circuit 的 3 条旧行按既有 old_id≠new_id 规则跳过。
- AV 实跑（V-02 剩余项）需先准备 `av-worker`/providers 构建；07:47–07:50 同机有其他会话的 4 个 cargo 作业（auto-ui-runtime、ace-av、av-worker release 等，20 个 rustc），按测试纪律未启动竞争构建。机器空闲后执行 `cargo t case-av-language-parity --out <scope>`（全 AV 视图 superset，含试点 8 例），记录逐例结果与耗时。
- T-04 编排预演（scratch `t04-copy`，未改工作树）：23 个编号类别目录（`01_controls`…`23_stdlib`）、617 例 `<NNN>-slug` 标题、21 例按主断言迁移（5 控制流→controls、3 `is` 模式→patterns、2 数值转换→numbers、2 文本转换→text、8 变量+1 赋值→basics）。scratch 套件 lint 37 文件/617 Case 通过；inventory 1003 检查的 `(case,check)`、source/oracle 摘要、expected、state 与基线零差异；617 个 Case 块体（标题行外字节）逐一相同。直接读者已枚举：18 个 Rust 文件（include_str 路径 + 标题字面量）、15 个 docs/vm 文件（路径链接）。
- 阻塞与止损：T-04 尚未落到工作树（等 V-02 阶段判断）；读者更新脚本 `update_consumers.py`/`update_docs.py` 已预演，仅按"包含该语料文件的读者 + 该文件标题集"精确替换，避免 `closure`/`module` 等通用词误改。

2026-11-26 · `stage: work` · `PLAN-1140 r1` · `T-03/V-02` · `outcome: pass`。

- AV 入口实跑（prepared tool set `case-parent`/`av`/`av-providers`；`AC_AV_CASE_WORKER` 指向 `experimental/ace/target/test-groups/prepared/8b073ea1e20d6913/tools/av/av-worker.exe`）：8 个试点 Case 逐个 `auto-case run --case <id> --target av`，全部 `PASS`。每条报告 `1003 条 = PASS 1 / SKIP 178 / NOT_RUN 824`，父 exit 0。整命令墙钟（含 auto-case 启动与 worker spawn）：if_true 3.60s 与 if_false 3.60s、if_else_if 4.05s、if_with_bool 2.96s、for_range 3.11s、short-circuit 5.83s、if_in_array 3.20s、conditional-list-effects 3.12s（首次 if_true 单独运行 3.6s 级别），均在 10s 预算内。材料 `v02-av/<case>/report.json`。
- A2R 选择：真实 inventory 过滤 `ac-a2r/hir-language-run-v1` 得 5 条（if_true/if_false/if_else_if/for_range/short-circuit），state 全 RUN，source/oracle 摘要与基线一致；其余 3 例按声明无 A2R 检查。
- 旧 VM 读取路径（CanonicalVmCases）：6/6 identity-preserving 迁移从 `test/vm/**` 旧路径解析到新作者，check 集与原 oracle 保持（`1`/`2`/`3`/`I won!`+`succ`/`["osal", "al"]`/`45`）。

2026-11-26 · `stage: work` · `PLAN-1140 r1` · `T-04/V-03` 在途（读者重放）。

- 提交 `0b8979352`（语料/读者/文档切换）+ `12ab5eb11`（4 处 `## Case: <title>` 前缀读者与 5 个 ace-m2 README 链接）。
- 全量：23 个编号类别目录、37 文件、617 Case、1003 检查；617 个 Case 块体（标题行外字节）与迁移前逐一相同；`auto-case lint` 通过；inventory 1003/1003 的 `(case,check)`、source/oracle 摘要、expected、state 零差异；Case ID 617/617 不变。21 例按主断言迁移（见 SD-01）。
- 直接读者：18 个 Rust 文件（include_str 路径、标题字面量、4 处 `## Case:` 前缀）、16 个 docs/vm 文件与 5 个 ace-m2 README 切换；`cargo check --tests` 覆盖 8 个受影响 ACE 包 exit 0（54.42s）；静态对账脚本确认 18 个读者引用的编号标题/路径全部存在于被引用语料（0 问题）。
- AV 视图（prepared av worker）：`auto-case run --target av` 149.17s，1003 行 = PASS 598 / SKIP 178 / NOT_RUN 225 / ERROR 2。两条 ERROR 都是 `av.resource.execution-wall`（torch 导入超 2s 墙钟，PLAN-1129 已记环境边界）；`py.slicing.1127.numpy-torch` 隔离重放 PASS，`py.float-args.1129.torch-lr-computed` 隔离仍 ERROR，其 source/oracle 摘要与基线相同（`65084b75…`/`8a26ebf5…`），非本次变更面，无新增红。
- AAC 1046 语料读者：`prepare-native` + `AAC1046_NATIVE_DIR` 后 `aac1046_corpus` 8/8 PASS（10.98s）；同组全量 39/51，12 条失败均为非语料 profile/symbol 测试（`aac1046_decode_all_profiles` 等，`ERR 3`），无本计划改动面。
- AAC 1047 semantic 车道本机系统性红：`AAC1047_NATIVE_DIR` 就绪后 67/67 仍失败（含非语料测试 `verifies_local_reads_and_writes_in_statement_order`，同一 `text.unexpected-char '.'` + `internal.grammar`），按环境归因，不充 PASS。
- 旧 VM 读取路径在 T-04 后复跑 6/6（canonical 路径指向新作者、原 oracle 不变）。

2026-11-26 · `stage: work` · `PLAN-1140 r1` · `T-04/V-03` · `outcome: pass`。

- 提交：`0b8979352`（23 类目录、617 标题、suite、读者路径、docs、spec SD-01）、`12ab5eb11`（4 处 `## Case: <title>` 前缀读者 + 5 个 ace-m2 README）、`6dc0abe41`（参考夹具键表：`tensor_ref.py` 3、`float_args_ref.py` 14、`reflected_ref.py` 17、`slicing_ref.py` 7；`abi py_binop_1137` 的 torch 判定改为编号无关的 `contains("torch-")`）。
- 冻结提交 `6dc0abe41` 的 AV 视图（prepared av worker，`auto-case run --target av`）：80.59s，1003 行 = PASS 599 / SKIP 178 / NOT_RUN 225 / ERROR 1。唯一 ERROR 为 `py.float-args.1129.torch-lr-computed` 的 `av.resource.execution-wall`（同机其他会话构建期间的 torch 导入墙钟，PLAN-1129 已记环境边界）；该例隔离复跑 PASS，其余 599 条选中检查全部 PASS。
- A2R 定向重放（debug `a2x-worker`，`AC_A2X_HIR_WORKER`）：5 条既有 A2R 检查（if_true/if_false/if_else_if/for_range/short-circuit）真实 rustc 构建并运行，5/5 PASS，单例 2.76–3.00s。
- 受影响读者逐一重放（真实执行）：
  - AAC 1046 语料读者：`aac1046_corpus` 8/8 PASS（10.98s，`AAC1046_NATIVE_DIR` 预建 driver）。
  - AV 语料读者：`plan1086_ownership` 10/10、`plan1090_tasks_actors` 5/5、`operator_methods_1136` 12/12 PASS（0.06–0.21s）。
  - A2X/A2PY：`ace-a2x-rust` operator 3/3；`ace-a2x-python` operator 7/7、slicing 7/7、libraries 5/5、float-args 23/23、binop 7/7、native-run 6/6。
  - ABI：`py_float_1129` 19/19、`py_binop_1137` 8/8、`operator_methods_1136` 3/3。
  - `ace-a2x-worker` python_mixed 1/1、`ace-m2-build` py_float 1/1、`ace-aac-bridge` 语料读者 2/2（`ACE_AAC_COLLECTIONS_LIB` 就绪）。
  - 编译覆盖：8 个受影响 ACE 包的 `cargo check --tests` exit 0（54.42s）；静态对账 18 个读者 0 问题。
- 环境归因（不充 PASS）：`semantic_conformance` 在本机 67/67 失败，含完全非语料的 `verifies_local_reads_and_writes_in_statement_order`（同一 `text.unexpected-char '.'` + `internal.grammar`），属 AAC semantic driver/grammar 环境问题；AAC 1046 同组 12 条非语料 profile 测试（`aac1046_decode_all_profiles` 等 `ERR 3`）同理，均无本计划改动面。`ace-aac-bridge hosted` 全量 8/18，失败项为其他环境变量依赖（sqlite/tcp 等），两条语料读者均 PASS。
- 未执行且具名说明：`case-aac-gen1-language-parity` 需 `AAC1053_GEN1_DIR`；`case-a2py-language-parity` 与 `case-aac-gen1` 的选择按 Case ID/recipe，不读标题/路径，且本次已用 A2PY 定向读者重放覆盖；A2R 全视图其余行与基线红集未重跑（selection 身份不变）。Linux/WSL 腿按仓规不在 Windows 执行。
- `next: review（T-05 独立复审）`。

2026-11-26 · `stage: review | review_scope: final | reviewer_identity: 独立复审子代理 reviewer（新上下文，未参与实现；限制：未重跑 8 个 ACE 包 cargo check、A2PY/Gen1 全视图、AAC 1047 semantic 全 67 条、全量 cargo t） | plan_id: PLAN-1140 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1140/auto-lang | branch: plan-1140-dev | reviewed_commit: 6dc0abe41 | base_commit: 45d427e0d | dependency_revisions: PLAN-1078/1096/1139 archived | spec_inputs: docs/specs/auto-test-case/feature-organized-corpus.md（SD-01 工作副本，未落主） | acceptance_results: AC-01 pass / AC-02 pass / AC-03 partial（文档侧 3 条 finding）/ AC-04 pending / AC-05 pending | pending_closeout_gates: 冻结固定组并集（merge 承接）、case-a2py-language-parity、case-aac-gen1-language-parity（缺 AAC1053_GEN1_DIR）、AAC 1047 semantic 全量、全量 cargo t all、Linux/WSL 腿 | findings: F-1140-R2-01..06 | evidence: review-r2/ + 下述独立复现 | next: work（修复 F-01..F-06 后定向复审）`。

- 独立复现（复审者在 `6dc0abe41` 上重跑）：`auto-case lint` exit 0，37 文件 / 617 Case（2.38s）；`inventory` 1003 检查，与基线逐键 0 差异（含 `source_files`/`source_ref`/`oracle_artifacts` 等扩展字段）；617 个 Case 块体（标题行外全部字节）与 base 逐一相同；试点 AV 4/4 PASS（2.88–2.99s）、A2R 2/2 PASS（2.82–3.13s）、旧 VM probe 6/6（1.30s）；AV 全视图 599 PASS / 178 SKIP / 225 NOT_RUN / 1 ERROR（`torch-lr-computed` 环境墙钟，隔离 5.09s PASS）；AAC 1046 语料 8/8 PASS；AV/A2PY/ABI 读者抽查 10/10、5/5、12/12、7/7、1/1 PASS；编号/目录/唯一作者检查通过；`legacy-map.tsv` sha256 与 base 相同。
- 结论要点：功能面全部复现，非 pass 原因是本次改动引入的文档缺陷与规范/簿记精度（均低危、修复面 ≤10 行）。
- F-1140-R2-01（medium-low）：`docs/specs/auto-av/language-parity.md:324` 链接仍指已删除的 `language/generics`，应为 `language/15_generics`（唯一断链）。
- F-1140-R2-02（medium-low）：`docs/design/55-...md:21`、`docs/design/strategy/av-autovm-language-parity.md:118` 的散文词 `language/stdlib/` 被误改为 `language/23_stdlib/`；应还原为 `language/stdlib`。
- F-1140-R2-03（low）：注释/散文中残留旧目录或旧标题（`ace-m2/python-1126/numpy_json_ref.py:4`、`experimental/.../py_libraries_1126.rs:5`、`plan1080/1081/1083/1095` 注释、`a2x-rust operator_methods_1136.rs:125`、3 个 ace-m2 README 散文）；功能消费者已全部切换。
- F-1140-R2-04（low）：SD-01 步长陈述不全（`01_controls`/`09_patterns` 也有 5 步插入号）；新 ID 示例 `lang.01_controls_010_if_true` 用 `_`，与标题 `NNN-slug` 分叉（示例本身通过 `valid_case_id`），建议改示例或明说 ID 分词。
- F-1140-R2-05（low）：§7 AC-01 注「598 为 1136/1137 前旧值」不准（598 = 1136 后 / 1137 前）；§4/§6 仍写 598；`touched_goals: [GOAL-002]` 格式/关联需定格（README §4 约定 `GOAL-NNN: 说明`）。
- F-1140-R2-06（info）：`.retention/policy.json` 无 `plan-1140` scope（仓级漂移，merge 收尾补登记并整目录删除）。
- 环境归因抽查：`semantic_conformance` 非语料测试同样失败（`text.unexpected-char '.'` + `internal.grammar`），「非本计划面」成立；「环境 vs 既有 grammar 缺陷」只能推断，不充 PASS。
- 2026-11-26 · stage: goal | plan_id: PLAN-1140 | plan_revision: r1 | round: 2 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1140/auto-lang | commit: 6dc0abe41 | next: work（F-1140-R2-01..06 修复后定向复审）。
2026-11-26 · `stage: work | plan_revision: r1 | outcome: pass（review r2 findings 修复） | worktree_path: D:/autostack/.wt/lang-1140/auto-lang | branch: plan-1140-dev | base_commit: 45d427e0d | code_commit: 3969361d5 | task_ids: T-04 | evidence: 见下 | blockers: 无 | next_responsible_role: review`。

- F-1140-R2-01 修复：`docs/specs/auto-av/language-parity.md:324` 链接改为 `language/15_generics`；docs/specs+docs/design 语料链接检查 22/22 可解析（0 broken），vm 语料交叉链接 8/8。
- F-1140-R2-02 修复：`docs/design/55-...md:21`、`docs/design/strategy/av-autovm-language-parity.md:118` 的领域词还原为 `language/stdlib`（非路径，不改写）。
- F-1140-R2-03 修复：`numpy_json_ref.py`、`py_libraries_1126.rs`、`plan1080/1081/1083/1095` 注释、`a2x-rust operator_methods_1136.rs` 注释、`python-1126/1129/1136` README 散文均改用新目录/`NNN-slug`；全仓旧目录扫描只剩上述两处有意保留的 `language/stdlib`。
- F-1140-R2-04 修复：SD-01 步长句改为“默认 10；`15_generics`（110 例）整体 5；`01_controls`/`09_patterns` 预留插入号也 5”，并明确“ID 内 `_`/`.` 分词、标题用 `-`”。
- F-1140-R2-05 修复：§4/§6/§7 的 598 归因改为“PLAN-1137 追加前（已含 1136）的起草值，实施基线 36 份/617 例”；`touched_goals` 改为 `GOAL-016: 测试语料组织与门禁基础设施（类别/标题编号规则）`。
- F-1140-R2-06 处理：主检出 `.retention/policy.json`（gitignored 本地登记表）已加入 `D:/autostack/plan-artifacts/plan-1140/`（owner/用途/in-flight/可删除缓存），merge 收尾按 2026-10-31 裁定整目录删除并更新状态。
- 复验：`auto-case lint` 37 文件/617 Case exit 0；`cargo check --tests -p ace-av -p ace-a2x-rust -p ace-a2x-python` exit 0（2.69s）。语料字节未变（本轮只改文档/注释），AV/A2R/AAC 既有证据继续有效，按 review 建议定向复审无需重跑全量。
- 2026-11-26 · stage: goal | plan_id: PLAN-1140 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1140/auto-lang | commit: 3969361d5 | next: review（定向复审）。
2026-11-26 · `stage: work | plan_revision: r1 | outcome: pass（F-1140-R2-07 关闭） | worktree_path: D:/autostack/.wt/lang-1140/auto-lang | branch: plan-1140-dev | code_commit: 22ce814b3 | task_ids: T-04 | evidence: 5 行散文改用完整 `NNN-slug`（`python-1126/README.md:27-28`、`numpy_shape_error_ref.py:1`、`json_decode_error_ref.py:1`、`python-1136/right_ref.py:1`）；`git grep` 三类旧简称只剩稳定 Case ID `py.libraries.1126.*`；`auto-case lint` 37/617 exit 0 | blockers: 无 | next_responsible_role: review`。
- 2026-11-26 · stage: goal | plan_id: PLAN-1140 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1140/auto-lang | commit: 22ce814b3 | next: review（F-07 后定向复审）。
2026-11-26 · `stage: review | review_scope: final | reviewer_identity: 独立复审子代理 reviewer（新上下文，未参与实现；限制：未重跑 8 个 ACE 包全量 check、A2PY/Gen1 全视图、AAC 1047 semantic 全量、全量 cargo t） | plan_id: PLAN-1140 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1140/auto-lang | branch: plan-1140-dev | reviewed_commit: 22ce814b3 | base_commit: 45d427e0d | dependency_revisions: PLAN-1078/1096/1139 archived | spec_inputs: docs/specs/auto-test-case/feature-organized-corpus.md（SD-01 工作副本，merge 落地） | acceptance_results: AC-01 pass / AC-02 pass / AC-03 pass / AC-04 pass / AC-05 pending（merge） | pending_closeout_gates: 冻结固定组并集、case-a2py-language-parity、case-aac-gen1-language-parity（缺 AAC1053_GEN1_DIR）、AAC 1047 semantic 全量、全量 cargo t all、Linux/WSL 腿、merge 收尾删除 scratch 并刷新 .retention | findings: F-1140-R2-01..07 全部 closed，无新增 | evidence: 见下 | next: merge（T-06）`。

- 定向复审（reviewed_commit `22ce814b3`）：`auto-case lint` 37 文件/617 Case exit 0（2.42s）；`inventory` 1003 条与 `3969361d5` 逐行 0 差异（suite sha256 `78c26d5e…`）；docs 语料链接 23 条 0 broken；旧目录路径扫描 0 命中；旧标题只剩稳定 Case ID `py.libraries.1126.*` 与已编号标题；工作树 clean、复审零改动。
- 最终修复提交 `22ce814b3` 仅 4 文件 / +5 −5（`python-1126/README.md:27-28`、`numpy_shape_error_ref.py:1`、`json_decode_error_ref.py:1`、`python-1136/right_ref.py:1`），无语料/读者/夹具键表改动。
- 功能证据沿用（语料与代码未变）：试点 AV 4/4（2.88–2.99s）、A2R 2/2（2.82–3.13s）、旧 VM 6/6、AV 全视图 599 PASS + 1 环境 ERROR（隔离复跑 PASS，≤10s 预算）、AAC 1046 语料 8/8、AV 读者 27/27、ABI 顺序规则 1/1、A2PY binop 7/7；617 块体字节与 base 逐一相同。
- 结论：AC-01～AC-04 pass；AC-05 与上述 merge-owned 门待 T-06。
- 2026-11-26 · stage: goal | plan_id: PLAN-1140 | plan_revision: r1 | round: 3 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1140/auto-lang | commit: 22ce814b3 | next: merge。
2026-11-26 · `PLAN-1140:r1 (merge)` · `stage: merge | outcome: pass（archived + cleaned 见下条） | delivery_commit: b92de0193 | base_master_at_merge: 4b5dd37c0`。

- `prepared`：reviewed baseline `22ce814b3`（final pass）；rebase 到 master `4b5dd37c0` 时与并发提交 `1298d46f9`（PLAN-1054 Gen1→Gen3）在 3 份语料冲突（`11_modules/imports-globals`、`12_ownership/borrows-moves`、`15_generics/spec-methods`，均是该提交新增的 `### Probe gen1` 块）。解决方式：保留其 probe 块、把块尾旧标题替换为本计划的编号标题；其余 6 份含 gen1 probe 的语料由 rename 自动合并。旧→新提交映射：`0b8979352→f7df8080f`、`12ab5eb11→26b047a8e`、`6dc0abe41→107d5e59a`、`3969361d5→d2488bf96`、`22ce814b3→b92de0193`。
- 递送等价性（range-diff 因并发内容不完全相等，改用内容级证明）：以 master 语料为基线跑 `auto-case inventory` 得 1031 检查，rebase 后同为 1031，`(case,check)` 集与 `source_sha256`/`oracle_sha256`/`expected_exit`/`adapter/action/recipe/profile/state/skip_reason/tier`/`source_files`/`oracle_artifacts`/`format` 零差异；617 个 Case 块体（标题行外字节）617/617 与 master 逐一相同；`### Probe gen1` 28/28 保留。
- `landed`：主检出 `git merge --ff-only plan-1140-dev` 成功，master tip = `b92de0193`（无 merge commit）。
- `canonical_verified`：`docs/specs/auto-test-case/feature-organized-corpus.md` 落地内容含 SD-01（§「两级编号与主类别」），文件 sha256 `58bbcc606fd62e86fca681e5ef791181d0a144a6090705aaee7f907cac704c1d`（与实施树同值）；落地语料 `auto-case lint` 37 文件/617 Case exit 0；suite sha256 `78c26d5ecacf9dfb70a8c02c59e0d4697c97893a59e8f4e3528d406b2b4750b1`，落地 inventory 1031 检查。

2026-11-26 · `PLAN-1140:r1 (merge closed)` · `stage: merge | outcome: pass（delivered） | delivery_commit: b92de0193 | archive: docs/plans/archive/1140-language-corpus-control-flow-numbering.md`。

- `archived`：`completion_kind: delivered`；计划经 `git mv` 进入 archive，`status: archived`（提交 `52aa03ae4`，含本节 merge 回执）；归档内容含全部 work/review 证据摘要。
- `cleaned`：worktree `D:/autostack/.wt/lang-1140/auto-lang` 删除前 `wt-guard.ps1` = clean；`git worktree remove` exit 0；分支 `plan-1140-dev`（tip `b92de0193`）已删；组目录 `D:/autostack/.wt/lang-1140` 空后删除。`D:/autostack/plan-artifacts/plan-1140/` 在证据折叠后整目录删除：**删除前 20,764 文件 / 129,979,407 B**；无具名 hold。登记表已刷新：`plan-artifacts/.retention/policy.json` 置 `deleted-at-merge / cleaned / remaining_bytes 0`；主检出 `.retention/policy.json` 同步为 deleted-at-merge。
- 折叠进本文件的证据摘要（删除前 SHA16 / 字节）：`baseline/inventory.json` `f22d13fa0d384937` / 1,418,869（36 文件/617 Case/1003 检查）；`after-pilot/inventory.json` `e7ce91ff0504d853` / 1,418,954（37/617，试点 8 例）；`after-t04/inventory.json` `642f735a91f0fa92` / 1,421,838（23 类/617）；`mapping.tsv` `ca1c74ce387e0777` / 80,372（617 标题、21 迁移）；`merge-master-inventory.json` `ff71f2d772a77e21`（master 1031 检查）与 `merge-rebased-inventory.json` `984f5c8db5721094`（rebase 后 1031，零差异）；`landed-inventory.json` `130d30be280d061d`（落地 1031）；`review-r2/head-inventory-r3.json` `72457c021c8caa3a`；`v02-av/case-if-true/report.json` `58cdd0c2f575ce1f`。原始材料随 scope 删除，后续核验按最新代码重跑。
- 落地检查：主检出 `auto-case lint` 37 文件/617 Case exit 0；`inventory` 1031 检查；规范 `docs/specs/auto-test-case/feature-organized-corpus.md` sha256 `58bbcc606fd62e86fca681e5ef791181d0a144a6090705aaee7f907cac704c1d`。本计划只改测试语料/文档/测试夹具注释，未改编译器或运行时源码，`auto.exe` 不受影响（未做发布构建；landing ≠ deployment，记录为 stale-artifact 观察：无生产面产物需刷新）。
- 批量回归 due check：最近收据 `covered_commit` = `b1835f26f`（PLAN-1126，2026-11-23）；窗口内新交付且 ID 为 10 的倍数者 = **PLAN-1140**（`52aa03ae4`），判 **due**，按 `/auto-plan-regress` 在主检出单实例执行 `cargo t all` 并写回执。
- 2026-11-26 · `stage: merge | document-only repair`：归档后按 archive 实父目录修正相对链接（`../specs/`→`../../specs/`、`../design/`→`../../design/`，与 1137/1139 归档件一致），内容与交付不变；归档 sha256 随之刷新。

## 10. 待澄清事项

全量分类的主断言归属在 T-04 编排时核定。试点通过后执行全量推广。
- 2026-11-26 · `stage: work | plan_id: PLAN-1140 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1140/auto-lang | branch: plan-1140-dev | base_commit: 45d427e0d | code_commit: 6dc0abe41 | dependency_revisions: PLAN-1078/1096/1139 archived | task_ids: T-01,T-02,T-03,T-04 | evidence: 见上四条 work 记录与 SD-01 | blockers: 无 | next_responsible_role: review`。
- 2026-11-26 · `stage: goal | plan_id: PLAN-1140 | plan_revision: r1 | round: 1 | from: drafting | to: review | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1140/auto-lang | commit: 6dc0abe41 | next: review`。





