---
plan_id: PLAN-1139
status: archived
completion_kind: delivered
feature_name: "AV 稳定性收尾与存量回归修复"
author: [Codex]
created_at: 2026-11-25
updated_at: 2026-11-25
plan_revision: 1
depends_on: [PLAN-1124, PLAN-1132, PLAN-1133]
supersedes_spec_components: [docs/specs/auto-av/project.md, docs/specs/auto-av/language-parity.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/component-event-sessions.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-av, stdlib, auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1139] AV 稳定性收尾与存量回归修复

## 0. 变更摘要

2026-11-25 起草。将字符串视图索引、JSON 长字符串性能和 AV 存量回归纳入同一计划。先冻结当前基线，按根因恢复失败，再在同一冻结候选上核验三项结果。

## 1. 目标

- 恢复 `ace-av` 和 `case-av-language-parity` 的 Windows 适用检查。逐例核对 1133 收据中的 51 个执行侧失败、2 个语料断言失败和 2 个语料执行超时，更新当前仍能复现的清单，并按根因修复。
- 统一 AV 字符串视图的索引边界与 `slice` 的半开区间。越界索引触发已有 `StrIndex` 诊断。
- 移除 `std.json` 长字符串编码的重复工作，并定位解析耗时随输入规模超线性增长的原因。保留公开 JSON 语义及现有默认资源预算。

## 2. 架构方案

按根因保留可独立复验的改动。标准库装配经真实包入口验证，字符串边界沿现有受检 `StrView` 和 `StrCharAt` 执行，JSON 优化沿现有公共入口和标准库文本构造路径验证。涉及已在途的共享前端、MIR 或宿主改动时，和现有责任方协调并复用正式修复，在本计划复验其 AV 消费者。

## 3. 技术栈

`experimental/ace/crates/av-core/src/av.rs`、`stdlib/ace/asm/list.at`、`stdlib/ace/std/json.at`、`stdlib/ace/std/json_auto.at`、`experimental/ace/crates/av/tests/cases/plan1132_text_scan.rs`、`experimental/ace/crates/av/tests/cases/plan1124_json_csv.rs`、现有固定组与共享 AutoDown 语料。

实施树为 `D:/autostack/.wt/lang-1139/auto-lang`，分支 `plan-1139-dev`。

## 4. 需求分析与背景调查

取材基线 `d809e1d70`。背景来源为[规范总览](../../specs/overview.md)、[AV 文本规范](../../specs/auto-av/project.md)、[AV 语言规范](../../specs/auto-av/language-parity.md)、[标准库数据规范](../../specs/ace-migration/m2-stdlib-data.md) 和[已知债务](../KNOWN-DEBT-AND-RISKS.md)。[1133 冻结收据](1133-av-python-mixed-program-compatibility.md) 是逐例对账起点，T-01 重放当前基线。`std.list` 的私有 `join_into` 当前源码仍在，1125 首次冻结时有 38 个失败归于此因。此数是历史观察，同族在当前树上的分母由 T-01 核定。

[1132](1132-av-unicode-text-scan-performance.md) 保留了既有的视图外读取，并记录了 JSON 独立热点。长字符串编码实测 4,096 / 8,192 / 16,384 标量约耗 1,960 万 / 7,550 万 / 2.98 亿 AV 步。解析步数近线性，耗时从 4,096 标量的约 0.14 秒增至 16,384 标量的约 1.85 秒。编码和解析分别验收。

本轮按用户合并三项工作的意图在 auto-lang 创建草案。现行 [1108](../1108-batch-regression-gate-repair-after-1098.md) 承接整仓批量驱动治理，[982/EXEC](../982-ace-m2-man-gen.md) 承接旧图片抓取脚本整支迁移，[1063](../1063-ace-stdlib-linux-deferred-validation.md) 承接 Linux 实跑。Windows 现有排除规则适用。规模判据由 T-01 的基线实测支撑，原运行时资源上限仍有效。

**授权**（2026-11-25，`/goal 完成计划1139` 经 `/auto-plan-goal` 交付）：覆盖建树、work（含本轮修复）、review、有界修复与 merge 全链；不改目标、验收、范围、兼容承诺与预算。实施树 `D:/autostack/.wt/lang-1139/auto-lang`，分支 `plan-1139-dev`，基面 `8a9d68c57`（`d809e1d70` 的文档子提交，auto-down 兄弟 `456c86ac8`）。

## 5. 详细设计

- **基线台账。** 从真实固定组入口按用例名记录当前结果、失败阶段、根因与责任。拆分实现错误、已裁定语义下的旧期望、准备问题和真实超时。历史失败如当前已绿，须以同输入复验关闭。以官方组提供的准备闭包重放，避免把缺工件误判为产品缺陷。
- **回归恢复。** 先修复 `std.list` 装配，重放 972/973/1064 等受影响模块及 `join` 的真实行为。随后核 `[]` 字面量和动态 `nil` 捕获的现行语义，修正实现或依据已有正式裁定修正旧 oracle。对未归因的所有权、TextRecord、布局、资源、组件/worker 和 Python 超时逐类重放。Python 例区分进程准备、冷导入、实际外部调用与 console，重放原样本。保留现行限额、样本、断言和平台条件。已确认且属于本范围的失败应修复并复验。若根因涉及另一在途修改，记录正式交付依赖并在 AV 侧复验。仍失败的例若要留待他案，需有明确责任和关闭条件，经用户裁定后方可作为范围例外。
- **视图边界。** 按现有 Unicode 标量语义检查 `0 <= index < view.len`，通过后才将索引定位到原存储。覆盖原字符串、子视图、嵌套视图和既有游标扫描，保留 `StrIndex` 诊断类别。同步更新 1132 记录旧行为的用例、相关规范和 AV 入口的反例。若命中共享源码合同，核相应后端的观察结果与责任范围。
- **JSON 性能。** 通过同一公开入口重测分阶段墙钟、步数与分配，分别定位并修复编码和解析热点。编码目标为代表性 4,096 标量普通字符串能在现有默认预算完成。用相同形状的 4,096 / 8,192 / 16,384 档量化规模增长，必要时另设仅用于规模测量的执行额度并单列，保持正式运行配置原样。解析阶段区分执行步骤、文本复制与分配。纯 ASCII、UTF-8 多字节及转义样本均核字节级结果。T-01 依据可复现实测确定两条路径各自的改善判据。若某条历史现象在新基线已消失，按同输入、同入口记录复验证据。

### 规范增量

| ID | 动作 | 目标 | 规则变化与理由 | 验收 |
| --- | --- | --- | --- | --- |
| SD-01 | modify | `docs/specs/auto-av/project.md` | 把 `char_at` 边界确定为视图长度，记录实测兼容和扫描边界 | AC-03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 更新 JSON 的实际复杂度和可验资源口径 | AC-04 |
| SD-03 | modify | `docs/specs/auto-av/language-parity.md` | 若回归修复触及已确认公共语义，回写例证及最终验证身份 | AC-02、AC-05 |
| SD-04 | modify | `docs/specs/auto-av/project.md`（动态段）+ `docs/specs/auto-av/language-parity.md` | 2026-11-25 用户裁定：普通 AV 面的动态类型运算错误改为**可捕获语言错误**，文案按 Python（`TypeError: unsupported operand type(s) for <op>: '<L>' and '<R>'`），`try/catch` 可捕获；静态类型错误与既有 `av.trap.dyn-type` 的其余场景不变 | AC-05 |

## 6. 测试设计

| ID | 任务 | 实际入口与输入 | 独立预期 |
| --- | --- | --- | --- |
| V-01 | T-01 / AC-01 | 在冻结基线跑 `ace-av`、`ace-stdlib`、`case-av-language-parity`，和 1133 用例名对账 | 每个历史失败有当前复验结果和跟进责任。新发现按实际改面纳入，选中未执行项可核对 |
| V-02 | T-02 / AC-02 | 经冻结 `std.list` 装配运行 `join`、相关 972/973/1064 固定用例及原失败输入 | 装配成功，拼接和各下游输出与独立预期一致。已具名失败逐项转绿 |
| V-03 | T-03 / AC-03 | AV 指令定向检查及普通源码入口执行 `"A中😀e".slice(1, 3)`，覆盖其合法标量 `中`/`😀`、索引 `-1`/`2`、空视图及嵌套视图 | 合法标量、半开区间与错误位置正确。两个非法索引走 `StrIndex`，原字符串末字符仍可读取。1132 扫描用例保持近线性 |
| V-04 | T-04 / AC-04 | AV 运行 `std.json.encode`、`parse_strict` 及相关近邻，输入覆盖 §5 三档与转义、多字节形态 | 字符串精确往返，错误和预算语义保持。代表性 4,096 标量编码在默认额度下完成，规模样本可区分平方级和改进后的路径 |
| V-05 | T-05 / AC-05 | 重放两条语料断言、两条 Torch 超时和剩余 `ace-av` 失败，核选中路径和实际输出 | 已裁定的语言语义通过原入口验证。超时经有记录的同输入多次重放。每个存量失败有原断言转绿证据，或具名的正式范围裁定 |

普通冻结并集 `cargo t ace-av ace-stdlib case-av-language-parity`。按真实改面补 `ace-source`、`ace-semantics`、`ace-lowering` 或 Python/相关共享消费组。JSON 与 1132 的正式规模测试走具名 `::performance::` 用例及独立串行测量，正常固定组遵守原排除。受影响验证与到期批量回归分别记账。拟验项目均未执行。

## 7. 验收标准

- [x] AC-01 · owner_stage=`work`。V-01 账目齐全，当前基线与历史收据的增减能按用例名解释。
- [x] AC-02 · owner_stage=`work`。V-02 通过，`join` 的生产语义和受影响标准库消费者已复验。
- [x] AC-03 · owner_stage=`work`。V-03 通过，视图外读取被拒，已有合法 Unicode 读取及扫描性能保持。
- [x] AC-04 · owner_stage=`work`。V-04 通过，公开 JSON 行为与默认预算保持，编码目标和解析改善均有实跑结果及同输入的前后对照。
- [x] AC-05 · owner_stage=`work`。V-05 逐项关闭，发现的事实与修改后的期望都有依据，固定组零新增失败。
- [x] AC-06 · owner_stage=`review`。独立重放根因代表例、视图反例和性能规模对照，核每条原失败的关闭凭据及规范增量。
- [x] AC-07 · owner_stage=`merge`。冻结并集收据、规范沉淀、归档及清理完成。

## 8. 执行步骤

当前 harness 有 TODO 工具时，实施前登记下列任务 ID。首个可执行任务为 T-01，硬前置均已归档。

- [x] T-01 冻结基线并对账
  - owner_stage=`work`。重放 V-01，并对 V-04 做有界基线测量，给出共享改动边界和根因分组。对应 AC-01。[✅ 2026-11-25] 见 §9 `T-01` 收据。
- [x] T-02 恢复标准库装配
  - owner_stage=`work`。协调 `D-1125-01` 原责任方，在受支持的标准库 profile 处理 `join_into`，对其原失败族跑 V-02。对应 AC-02。[✅ 2026-11-25] 见 §9 `T-02` 收据；提交 `0a92991cb`。
- [x] T-03 修复视图索引边界
  - owner_stage=`work`。沿 `MirInstr::StrCharAt`、`plan1132_text_scan.rs` 与普通源入口验证 V-03。对应 AC-03、SD-01。[✅ 2026-11-25] 见 §9 `T-03` 收据；提交 `e3d920664`。
- [x] T-04 优化 JSON 长字符串
  - owner_stage=`work`。从 `json.at`、`json_auto.at` 的真实调用入手，分别验证编码和解析并跑 V-04。对应 AC-04、SD-02。[✅ 2026-11-25] 见 §9 `T-04` 收据；提交 `a571d2a2d`。
- [x] T-05 收口其余回归
  - owner_stage=`work`。按基线清单修复或接入正式共享修复，完成 V-05，核跨计划交接和证据。对应 AC-05、SD-03。[✅ 2026-11-25] 13 项存量红全绿；`ace-source` 5 项同族红作为级联一并转绿；语料剩 1 FAIL + 2 ERROR 待范围裁定（§10）。见 §9 `T-05` 收据；提交 `0f660832d`。
- [x] T-05b 可捕获动态类型错误（2026-11-25 用户裁定并入本计划）
  - owner_stage=`work`。普通 AV 面动态运算的类型不匹配从 `av.trap.dyn-type` 改为可被 `try/catch` 捕获的语言错误，文案按 Python 的 `TypeError: unsupported operand type(s) for <op>: '<L>' and '<R>'`；`values.missing + 1`（`null + int`）必须给出 `... 'NoneType' and 'int'` 并让语料 `av.parity.1084.boxed-nil-arithmetic-script-catch` 返回 42。静态类型错误与其余 dyn 场景保持现行为。对应 AC-05、SD-04。[✅ 2026-11-25] 见 §9 `T-05b` 收据；提交 `4422458a0`。
- [x] T-06 独立复审
  - owner_stage=`review`。逐项查 AC-01～AC-05 与 §5 规范增量，重放关键正反例及规模对照。对应 AC-06。
- [x] T-07 冻结验证与归档
  - owner_stage=`merge`。执行 §6 审定并集，逐名核前后差集及正式例外，按现行流程回写规范、归档和清理。对应 AC-07。

## 9. 复审记录

2026-11-25 · `stage: new` · `PLAN-1139 r1` · `outcome: pass` · `next: work / T-01`。计划处于草案阶段，实作和测试待启动。

**T-01 冻结基线（AC-01）**。基面 `8a9d68c57`（工作树清洁），固定组配置 SHA-256 `a560d21924cbef243572962499fb7a0eff661b1614767a469118ec3009df8a5f`。**准备闭包必须含 `av-providers`**：首轮只准备 `ace-av ace-stdlib` 时，`c_provider_1125` 8 例与 `py_lane_probe_1094` 7 例报 `foreign.prepared` 缺 `py.descriptor.json` / `parity1093_c`，计 66 红；改按 `ace-av ace-stdlib ace-python --prepare-only --debug-tools` 准备同一清单后这 15 项消失——它们是准备缺失，不是产品缺陷（对应 §5 的"避免把缺工件误判为产品缺陷"）。执行 `ace-av` 1764 例（1713 过 / 51 红 / 0 条件排除；发现 4.71 s、运行 94.10 s）、`ace-stdlib` 2/2 过、`ace-python` 12/12 过，整命令 120.39 s。51 红与 1132/1133 冻结收据**逐名一致**，分两组：

- **38 项 = `std::list` 装配编译失败**（`source.unsupported`，`@1526..1528`）：`stdlib_asm_972` 13、`stdlib_sys_973` 11、`bstr_1064` 5、`kv_zip_1064` 4、`sys_d01_d06_1064` 3、`v10_layers_972` 1、`probe972` 1。
- **13 项其余**：`av_method_modes::use_after_move_of_method_arg_rejected`（期望 `verify.use-after-move` 实得 `verify.double-move`）；`av_method_owned::v03_flagship_value_thirty`、`v03_token_microprogram_fifty_seven`、`v10_second_alloc_failure_rolls_back_partially_built_output`（TextRecord 源 `verify.double-move`）；`av_method_owned::v10_method_field_borrow_return_zero_alloc`（分配 2≠1）；`av_owned_first_case_whole_path_and_live_zero`（3≠2）；`av_owned_recipe_fixture_face_matches_hand_audit`（缓冲 [4,4,4]≠[4,4]）；`resource_915` ×3（`arena_attempts` 3）；`av_test_batch::c_data_profile_keeps_its_scalar_entry_boundary`（`data_boundary` 缺 `mir.entry-sig`/`records do not cross`）；`component_event_sessions_1106::v02b_text_leaves_are_pure_reads`；`ace-av-core layout::tests::layout_rejects_non_record_and_empty`（空记录返回 `Ok`）。

`case-av-language-parity` 585 例：582 PASS / 2 FAIL（`av.parity.1082.empty-array-rejects`、`av.parity.1084.boxed-nil-arithmetic-script-catch`）/ 1 ERROR（`py.float-args.1129.torch-lr-computed`，`av.resource.execution-wall`）/ 161 SKIP（`AV-ONLY-1078-1096`）/ 218 其他视图 NOT_RUN；相对 1133 的 2 ERROR 少一项——`py.slicing.1127.numpy-torch` 本轮通过，属 D-1129-04 的 torch 冷热/负载敏感，不是代码变化。

**V-04 有界基线**（`plan1132_v04_json_long_text_parse_encode_and_scan`，debug，400 M 步额）：parse-scan 4096/8192/16384 标量 = 0.5478/0.6968/1.0301 s、步数 1,033,719/1,345,019/1,967,614、seek 字节 54062/108130/216272；**encode 4096 标量 19,011,911 步 / 0.9733 s**，与 `1.1·n²` 记录吻合（逐标量 `out = out + s.slice(i,i+1)`，每步按已拼字节计费）。历史 0.14→1.85 s 的 parse 墙钟超线性在 1132 之后**不再复现**（4 倍规模 1.9 倍墙钟、步数线性），故 T-04 的 parse 侧只剩未计费的整存储拷贝（`resolve_view_bytes` 的 `to_vec()`）。收据：`t01/run2/results.json` SHA-256 `8fad3554d4a9…`、`t01/run-case/results.json` `0ecc8ea8357b…`、`t01/perf-json-baseline.log` `e8adc454eb12…`。

**T-02 装配恢复（AC-02）**。`D-1125-01` 的归因经代码核对更正：assembled 聚合面（`packages-aggregates-ct`，`auto-source.at:3600`）接受私有 `fn`，真正越界的是 `xs[i]` 索引读；CST 恢复把诊断报在 `fn` 记号上。换成 `.get(i).clone()` 仍不行：本面禁止把整只 owned `Str` 元素当值读（`verify.view-escape`；`text_consumed` 的 clone 豁免只在 ordinary Auto / `age_eq` 车道），且该面没有数组字面量拼写，写不出 `Dyn` 列表供 `join` 脱糖使用——本模块**根本无法承载非破坏 `List<Str>` join**。同时 `pub fn join` 是冻结 11 名 surface 之外的第 12 个名字（`v08_surface_972.rs`），且以未 mangle 的自由名落进 ordinary graft，与用户同名 `fn join` 冲突。处置：删除 `6c90a3569` 遗留的两个不可达函数（提交 `0a92991cb`），语言级 `.join(sep)` 语义仍由 resolver 脱糖承担（widget 面回归 `plan118_join.rs` 不变）。

新增计划内回归 `plan1139_list_assembly_join.rs`（2 例，0.485 s + 0.010 s）：装配面最小程序编译并运行（改前整组拒收），以及 `std::list` 公开面**恰为冻结 11 名**。复验：七个原失败族 48 例 47 过 + 1 例 `v03_zip_negative_corrupt_bomb_and_preserve_av` 撞 `ExecutionWall`；该例与另两个同级撞墙例串行重放 3/3 通过（2.666/5.286/3.010 s），归因为 20 路并行下的墙钟预算而非代码。整组 `ace-av` 复跑 1766 例：1748 过 / 18 红 = 原 13 项存量红 + 3 项并行撞墙（串行 3/3 绿）+ 2 项 `*_worker_memory_hard_gate_parent_sampled`（未经 `cargo t` 准备 `AC_AV_CASE_WORKER`，制备差异），**38 项编译红全部转绿**。收据：`t02/t02-families.log` SHA-256 `569b4ad3a2ea…`、`t02/t02-wall-isolated.log` `5b5fbdb99993…`、`t02/t02-full-group.log` `863e469f2fc0…`。

2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1139/auto-lang (branch plan-1139-dev, base 8a9d68c57, code 0a92991cb) | commit: 0a92991cb144c80837c0b37398c5d1fb8799ea35 | next: work (T-03)`。T-01 基线与 T-02 装配恢复完成；T-03/T-04/T-05 待做。

**T-03 视图边界（AC-03，SD-01）**。`MirInstr::StrCharAt` 的索引域改为**视图自己的标量跨度**：`0 <= i < (view.end - view.start)` 成立才定位到存储，越界直接 `StrIndex`；视图内位置若遍历状态拒绝服务（非法 UTF-8 防御路径）仍回落旧助手取同一诊断。定位前先查了三条腿的既有合同：native `ac_rt_char_at(ptr, view_len, idx)` 与 mn `mn_coll_str_char_at` 都在视图自己的字节范围解码，解释器是唯一的例外，所以这是对齐而非新语义。

- 指令级：手写 MIR 把 `StrSlice` 的子视图 `[1, 3)` 交给 `StrCharAt`，索引 0/1 得 121/20013（😀 128512）实测 20013/128512，索引 2/‑1 都 `StrIndex`。
- 源码级：`"A中😀e".slice(1, 3)` 的合法标量、`slice(2, 2)` 空视图、嵌套视图 `part.slice(1, 2)`、原字符串 `text.char_at(3) = e`、字面量同路径全部覆盖；1132 固定旧行为的用例同步改判（保留原测试名）。
- 扫描成本：新增子视图 8,188 标量的正反两遍读，`scan_bytes_walked ≤ 8·字节` 仍成立（0.304 s），边界检查没有引入重定位。
- 三条新增用例 0.077/0.011/0.304 s。整组复验（固定组入口，准备闭包含 `av-providers`）：`ace-av` 1769 例 **13 红 = T-01 的 13 项存量红**（38 项装配红已随 T-02 转绿，本改动新增 0），`ace-stdlib` 2/2、`ace-python` 12/12 过；`case-av-language-parity` 579 过 / 2 FAIL（既有语料）/ 4 ERROR，四条 ERROR 全是 torch 外部调用撞 `av.resource.execution-wall`（D-1129-04 的负载敏感，与本改动无关）。收据 `t03/run/results.json` SHA-256 `57848b324b32…`、`t03/run-case/results.json` `6ff0d2cc35b6…`。提交 `e3d920664`。

**T-04 JSON 长字符串（AC-04，SD-02）**。编码平方源按分析落实：`json_escape` 逐标量 `out = out + s.slice(i, i+1)`，每个 `+` 按已拼宽度计费 → ~½·字节·n 步。普通 Auto 面改经 `__json_quote`：一次扫描判是否需要转义，不需要时两次拼接（线性）；需要时把免转义片段与转义片段收进 `List<Str>` 再两两折叠（O(字节·log 片段数)）。`json.at` 的 `json_str`/`json_escape` 保持原样（AGE/plain 面）。

- 编码目标（`plan1132_v04` 同一用例、同输入）：4,096 标量 **19,011,911 → 454,084 步**（0.973 → 0.519 s）。规模档（新 `plan1139_v04_encode_scale_inside_the_default_budget`，固定 4M 步额）：纯 ASCII 395,148 / 722,828 / 1,378,188、混合文本 512,881 / 876,401 / 1,603,441（4,096/8,192/16,384），线性且全部在默认 1M 预算内；规范转义文档（引号/反斜杠/`\n`/`\r`/`\t`/`\u00XX`/中/😀）逐字节往返。
- 解析侧：`StrConcat`/`StrToOwned` 改借用（`resolve_view_storage`），不再把整个存储 `to_vec()` 却只按拼接宽度计费。同输入前后对照（1,024/2,048/4,096 个 16 字节值）：墙钟 0.94/3.06/12.06 s → 0.97/3.00/11.81 s，**无显著差异**——说明整存储拷贝不是这两档的主导项。进一步定位：步数严格线性（1,305,655 / 2,610,231 / 5,219,383），而每步墙钟从 0.7 µs 涨到 2.1 µs；换成数字值（2.7M/5.4M/10.8M 步，4.6/9.8/23.4 s）与「1,024 个 64 字节值」（68.6 KB，3.65 s）比「4,096 个 16 字节值」（77.8 KB，6.88 s）更快的对照，把原因定在**逐值解释器开销随存活堆增长**（平台级，不是 JSON 算法热点）。该口径已写入 SD-02 与规范，剩余观察记为 AV 执行器整体性能线，不在 `std.json`。
- 公开 JSON 行为：`plan1124_json_csv` + `json_975` + `stdlib_contract_975` 共 46 例全过；固定组复验 `ace-av` 1770 例仍只有那 13 项存量红，`ace-stdlib`/`ace-python` 全过。收据 `t04/run/results.json` SHA-256 `5cb063633f6e…`、`t04/t04-scale-after.log` `9124c18c3237…`、`t04/t04-parse-shape.log` `0d8b87eb7268…`、`t04/t04-json-try3.log` `8d216d2b9076…`。提交 `a571d2a2d`。

2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1139/auto-lang (branch plan-1139-dev) | commit: a571d2a2daf95d2b062c611e50083d7489b26471 | next: work (T-05)`。T-03、T-04 完成；T-05 收口 13 项存量红待做。

**T-05 存量回归收口（AC-05）**。13 项存量红按四类根因处理，全部转绿，另把 `ace-source` 的 5 项同族红作为级联一并复验。

1. **构造器多克隆一份 fresh owned 文本（6 项）**：`RecordCtor` 的 owned-`Str` 字段位在操作数已经是 owned `Str` 槽时无条件 `Clone`。PLAN-105 W106 的拷贝语义是为了让**循环里重复读的具名 local** 不被 ctor 消耗；`eval_expr` 产出的**fresh 临时**（字面量物化、拼接、显式 clone、`.move` 结果）不会被重读，而 `Aggregate` 合同本来就转移 owned 操作数。改为「操作数是临时槽（`op >= base_slots`）时直接转移、不再 Clone」。这条多出的第三个 4 字节 buffer 正是 `av_owned_first_case`（3≠2）、`av_owned_recipe`（[4,4,4]≠[4,4]）、`resource_915` ×3 的 `arena_attempts` 3≠2 与 `av_method_owned::v10_method_field_borrow_return_zero_alloc`（2≠1）的成因。
2. **同一 `.move` 实参被记两次 → 假 `verify.double-move`（4 项）**：`validate_moves` 把 `scan.moves`（绑定位）与 `scan.wrapper_moves`（组合域 `Move{ReadLocal}` 包装）相加后逐个解析；同一表达式在两处各出现一次，于是 `Token.ident(s.move, 3, 12)` 被报「同一语句里移动多次」。按表达式 id 去重后再解析移动根；真正的两次移动仍报 `verify.double-move`，`st.dead` 路径仍报 `verify.use-after-move`（`av_method_modes::use_after_move_of_method_arg_rejected` 恢复其期望码）。**级联**：`ace-source` 组 1035 例由 5 红转全绿（同一 TextRecord verifier）。
3. **普通 AV 面的空 `[]` 静默默认 `List(Dyn)`（语料 1 项）**：PLAN-117 为 AGE 执行面定的默认写在 `is_text() || is_collections()` 分支里，而 PLAN-1078 把 Auto 面并进了 `is_collections()`。默认收窄到 checked AGE execution；AV 面按 D-1082-04 报具名 `source.array-lit-empty` 绑定拒绝。`av.parity.1082.empty-array-rejects` 转 PASS，语料 582 PASS 且无其它用例回归。
4. **两个陈旧 oracle + 一处能力陈述**：空记录有合法零尺寸布局（规范已把空记录列入 JsonEncodable 字段域，`encode(Empty()) == "{}"` 是现行 oracle），`layout_rejects_non_record_and_empty` 改为断言 `size 0 / align 1 / 无字段`（并改名 `..._accepts_empty`）；data 面入口边界文案已改成 `records/views do not cross`，`av_test_batch` 的断言改按现行文案（并打印实际串）；`av.owned/1` 现在能 lowering f-string 文本叶（`TextDisplay`+`TextConcat`），组件会话面因此**可用**文本叶——`v02b_text_leaves_are_pure_reads` 改为断言 `texts_available=true`、`compile_count=1`、`read_texts()==["n 1"]`、文本求值不计业务入口，SD 一并回写 `component-event-sessions.md`。

**复验**（固定组入口，准备闭包含 `av-providers`）：`ace-av` 1770 例 **1 红**——`stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`（spawn+超时的时序敏感例）；隔离重放 4/4 通过（3.78 / 3.748 / 6.063 / 3.794 s），归因为 20 路并行下的进程时序，不是代码。`ace-stdlib` 2/2、`ace-python` 12/12、`ace-source` 1035/1035 全过。语料 `case-av-language-parity`：**582 PASS / 1 FAIL / 2 ERROR / 161 SKIP / 218 其他视图 NOT_RUN**；剩 1 FAIL = `av.parity.1084.boxed-nil-arithmetic-script-catch`，2 ERROR = `py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`（均 `av.resource.execution-wall`，D-1129-04 的负载/缓存敏感项）。收据 `t05/run3/results.json` SHA-256 `8005a9007d15…`、`t05/run4/results.json` `d34fc1f3c92e…`、`t05/run-case/results.json` `0010e4af4cd4…`、`t05/t05-spawn-isolated.log` `26afbea2a674…`。提交 `0f660832d`。

**范围裁定（已获答复，见下）**：AC-05 的"逐项关闭"对剩下 1 FAIL + 2 ERROR 需要用户裁定：前者是 AV 动态类型错误模型（可捕获性与 Python 文案，D-1129-12 已把 owner 指到 1068/117 线），后者是 torch 外部调用的墙钟预算（D-1129-04 已有 owner）。本计划不擅自扩范围。



**2026-11-25 用户裁定（T-05 收口口径）**：

1. **`av.parity.1084.boxed-nil-arithmetic-script-catch`：本计划内实现可捕获的 dyn-type 错误。** 即把普通 AV 面动态运算的类型不匹配从 `av.trap.dyn-type` 改为 `try/catch` 可捕获的语言错误，文案按 Python 的 `TypeError: unsupported operand type(s) for <op>: '<L>' and '<R>'`（`null + int` ⇒ `'NoneType' and 'int'`），使该语料返回 42。范围扩大已由用户授权，落 SD-04，任务行 T-05b。
   已定位的实现面（供 T-05b 起步）：语料的 `values.missing + 1` 在 MIR 上是 `ObjectGet → DynTake{dst,src,ty=I32} → Bin{AddI32}`；`DynTake` 不匹配目前直接 `TrapKind::DynTypeMismatch`（`av.rs` 的 dyn-take 臂）。可捕获通道已有：`Terminator::Raise`/`LangFail`（`fail()` 脱糖）、`LanguageErrorKind`（`Explicit`/`ListIndex`/`Http`/`Python(u8)`）与 `unwind_to_invoke`；`xs[9]` 的 `IndexError: index 9 out of range` 就是同一通道的先例。运算符在 resolver 的动态强制处已知，但该处只产出 `DynCast`；`DynTake` 的线格式不含运算符，故实现要在「新增 MIR 指令/带运算符标签的 dyn 运算（含 abc 编码与 instr_spec）」与「lowering 侧 `DynIs` 分支 + Raise/LangFail 生成静态文案」之间选型并评估线格式兼容与代码膨胀。
2. **两条 torch 语料 ERROR：记为环境归因。** `py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed` 的 `av.resource.execution-wall` 沿用 D-1129-04（owner=AV 执行预算，负载/缓存敏感），不作为本计划红；收据里按同输入重放与负载说明记录。

2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 3 | from: work | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1139/auto-lang (branch plan-1139-dev) | commit: 0f660832dbe36edb9b089deba178aacd37c440dd | next: work (T-05b)`。T-05 的 13 项存量红全绿（含 ace-source 5 项级联）；用户裁定把可捕获 dyn-type 并入本计划（T-05b），torch 两条记环境归因。

**T-05b 可捕获 dyn-type（AC-05，SD-04）**。用户裁定并入后按规范既有承诺复核：`docs/specs/auto-av/language-parity.md` 本来就写着「普通 `.as` 已接通的 null TypeError 可穿过调用传播」，resolver 也已有 `guard_boxed_nil` + `script_type_error`；缺陷是守卫**永远够不着**——PLAN-117 的单侧 `Dyn` 操作数 coerce（`DYN_TAKE`）在守卫之前执行，把 `values.missing` 先取成 `i32`，于是 `.as` 车道也只剩不可捕获的 `av.trap.dyn-type`。修法：把 script-arithmetic 守卫（静态 `Nil` 检查 + 运行期 boxed-nil 守卫）移到该 coerce 之前，按未强制的操作数判型。

- 语义：`<nil> <op> <T>` 在两侧求值后抛可捕获语言错误，文案 `TypeError: unsupported operand type(s) for <op>: 'NoneType' and '<T>'`（顺序照源序，`1 + values.missing` ⇒ `'int' and 'NoneType'`），覆盖 `+ - * / %`；`try/catch` 绑定值即该文本，`handled_language_errors=1`、`last_language_error.kind=Explicit`；未捕获时整程序以同文本 `Error` 结束。
- 边界（写进 SD-04）：非 nil 的 `Dyn` 不匹配（如装箱 `str` 落进 `int` 运算位）仍走既有 `av.trap.dyn-type`；给那类命名需要运行期 dyn 类型名分支，留具名后续。普通 `.at` 面照旧 trap（车道由模块路径 `.as` 选择）。
- 回归：新增 `plan1139_script_dyn_type_error.rs` 4 例（六种运算符/反向顺序的可捕获文案、未捕获文本、`.at` 保持 trap、类型正确与判空不受影响），0.068/0.050/0.050/0.050 s 全过。
- 语料：`case-av-language-parity` **584 PASS / 0 FAIL / 1 ERROR / 161 SKIP / 218 其他视图 NOT_RUN**——`av.parity.1084.boxed-nil-arithmetic-script-catch` 转 PASS；唯一 ERROR 是 `py.float-args.1129.torch-lr-computed`（`av.resource.execution-wall`，按用户裁定记环境归因，D-1129-04 owner）。
- 组复验：`ace-av` 1774 例 1 红 = `sys_d01_d06_1064::v02_d06_spawn_with_output_av`（spawn+捕获+超时的时序敏感例；隔离重放 3/3 通过，4.329/4.426/6.560 s，归因并行负载）；`ace-source` 1035/1035、`ace-stdlib` 2/2、`ace-python` 12/12 全过。收据 `t05b/run-case/results.json` SHA-256 `01c17aa5fcbd…`、`t05b/run3/results.json` `61d5ff3e3ecb…`、`t05b/run4/results.json` `033cf39d5931…`、`t05b/t05b-matrix.log` `576e11b54ac3…`。提交 `4422458a0`。

2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 4 | from: work | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1139/auto-lang (branch plan-1139-dev) | commit: 4422458a0ca862cbc2fc4ede23a3c1bdf5f39573 | next: review (T-06)`。T-05b 完成，AC-01～AC-05 全部达成（AC-05 的唯一例外是按用户裁定的 torch 环境归因）；work 阶段收口，下一步独立复审。
2026-11-25 · `stage: review | review_scope: final | reviewer: 同实施会话（独立上下文受限，按冻结提交与原始产物重建，不采信执行摘要） | plan_id: PLAN-1139 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1139/auto-lang | branch: plan-1139-dev | reviewed_commit: 4422458a0ca862cbc2fc4ede23a3c1bdf5f39573 | base_commit: 8a9d68c57c27a5da6e59e1150231063b73c50554 | dependency_revisions: auto-down 456c86ac8 | spec_inputs: docs/specs/auto-av/project.md, docs/specs/auto-av/language-parity.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/component-event-sessions.md | findings: R-01, R-02, R-03 | next: work`。

- **基线**：`git status --porcelain` 空；`git diff --stat 8a9d68c57..HEAD` = 20 文件 1229+/88-；`git worktree list` 中本计划的树是唯一实施树。产品改动面 = `av-core/src/av.rs`（StrCharAt 边界 + 借用式文本操作数）、`core/src/{resolve,text_resources}.rs`、`lowering/src/hir_adapter.rs`、`stdlib/ace/asm/list.at`、`stdlib/ace/std/json_auto.at`；其余为 oracle/测试/规范。**无调试残留**：diff 中仅 `::performance::` 规模用例里有刻意的 `eprintln!` 测量输出（同 1132 先例），产品代码无。
- **AC 证据地图（全部 pass，独立重放）**：AC-01 基线与历史逐名对账（`t01/run2`、`t01/run-case`，SHA 已记）；AC-02 装配面 11 名 + 编译运行（`plan1139_v02_*` 0.265 s/0.983 s）；AC-03 指令级 + 源码级视图边界与 1132 旧例改判（`plan1139_v03_*` 0.124/0.154/0.340 s，`plan1132_v01_*` 0.152/0.159 s）与子视图扫描线性；AC-04 编码规模三档 + 规范转义往返 + 46 例 JSON 正确性（本轮重放 `plan1139_v04_encode_*` 7.112 s/3.750 s）；AC-05 13 项存量红逐名重放全绿 + `ace-source` 1035/1035 + 语料 584 PASS/0 FAIL/1 ERROR（torch 环境归因）。重放命令：`cargo nextest run -p ace-av-core -p ace-av --lib --tests -E '<13 名 + plan1139_ + plan118_join + plan1132_v01>'`，29 例 29 过（126.218 s，其中 114.99 s 为 R-01 的慢例）。
- **R-01（中，测试成本门）**：新增 `plan1139_v04_parse_many_values_scale` 实测 **114.99 s**，超过"每个新增用例 ≤10 s"的判据（判定来自 `test-discipline.md`，且移入 `::performance::` 不豁免）。原因：1,024/2,048/4,096 三档 + 数字值三档 + 形状三档共九次执行，且 AV 调试解释器的逐值开销随存活堆增长。纠正：把该用例收缩到能在 10 s 内证明同一不变量的规模（步数 2× 斜率 + 固定预算），把已记录在 SD-02 的诊断对照（数字值/形状）留在规范文字里，不再每次重跑。
- **R-02（低，元数据）**：实际改了 `docs/specs/ace-migration/component-event-sessions.md`（f-string 文本叶能力回写），但 frontmatter 的 `supersedes_spec_components` 未列它。纠正：补入该路径。
- **R-03（低，规范结构）**：`docs/specs/auto-av/project.md` 的新 `## PLAN-1139` 段落插在 PLAN-1132 的条目列表中间，使 1132 的 `- **观测**` 与 `来源：` 行落到了新章节名下。纠正：把新章节移到 1132 节（含 观测/来源）之后。
- **债候选（不阻塞）**：`D-1139-JSON-ESCAPE-LADDER-DUP`（`json_auto.__json_escape_token` 复刻了 `json.at` 的转义表；等 profile 允许时合一）、`D-1139-DYN-NONNIL-MISMATCH`（非 nil 的 Dyn 不匹配仍是 `av.trap.dyn-type`，需要运行期 dyn 类型名）、`D-1139-SPAWN-WALL-LOAD`（spawn+超时例在同组 20 路并行下偶发 `ExecutionWall`；本计划 4 次隔离重放全绿，owner=AV 执行预算/测试分档）、`D-1132-JSON-LONG-TEXT-COST` 的解析残余（逐值解释器开销随存活堆增长，平台级）。四条在 merge 时登记。
- **未覆盖/边界**：非 nil 的 Dyn 不匹配（SD-04 已具名边界）；Linux/WSL 腿按 2026-11-14 裁定不在 Windows 跑；`cargo t all` 批量门按到期触发，归主检出单实例。
- **结论**：实现与规范内容实质达成 AC-01～AC-05，但 R-01 触发测试成本门、R-02/R-03 是可直接修的记录/结构缺陷，故 `needs_fix` 回 work；修复后只需重放受影响面（该慢例单跑计时 + 元数据/结构核对），不重跑全量。
2026-11-25 · `stage: review | review_scope: final | reviewer: 同实施会话（独立上下文受限，按冻结提交与原始产物重建） | plan_id: PLAN-1139 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1139/auto-lang | branch: plan-1139-dev | reviewed_commit: 9bbacd4592e12bbedf30ba727c018c2bb8011293 | base_commit: 8a9d68c57c27a5da6e59e1150231063b73c50554 | dependency_revisions: auto-down 456c86ac8 | spec_inputs: docs/specs/auto-av/project.md, docs/specs/auto-av/language-parity.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/component-event-sessions.md | findings: R-01 closed, R-02 closed, R-03 closed | next: merge`。

- **修复复核（R-01～R-03 全闭）**：R-01 两个规模用例重测 **2.815 s / 2.516 s**（`plan1139_v04_encode_scale_inside_the_default_budget` / `..._parse_many_values_scale`），当日组内最慢新增例是 `plan1139_v04_encode_canonical_escapes_roundtrip_byte_exactly` 3.083 s，全部 ≤10 s；解析用例收缩到 256/512/1,024 值（327K/653K/1.31M 步，2× 斜率仍成立），定位用的数字值/形状对照改写进 `m2-stdlib-data.md` §5，不再每次重跑。R-02 已把 `docs/specs/ace-migration/component-event-sessions.md` 补进 `supersedes_spec_components`。R-03 已把 `## PLAN-1139` 段移到 PLAN-1132 节（含 `观测` 与 `来源`）之后，结构复核通过。
- **复用与边界**：R-01/R-02/R-03 只动测试规模与规范文字，产品代码自 `4422458a0` 起未变，故 AC-01～AC-05 的产品证据按"输入/依赖/配置未变"复用首轮独立重放（13 项存量红逐名、`ace-source` 1035/1035、语料 584/0/1、46 例 JSON、平面与指令级视图边界）。修复后重放 16 例 plan 用例全过（8.677 s 总）。
- **验收地图**：AC-01 基线台账（`t01` 收据哈希）；AC-02 装配面 11 名 + 编译运行；AC-03 指令级 + 源码级矩阵 + 1132 旧例改判 + 子视图扫描线性；AC-04 编码线性（ASCII 三档 + 混合 4,096 档，固定 4M 预算）+ 逐字节转义往返 + 46 例 JSON；AC-05 13 项存量红逐名 + `ace-source` 级联 + 语料 `empty-array-rejects`/`boxed-nil` 转绿、torch 两条按裁定环境归因。
- **规范增量核对**：SD-01（`auto-av/project.md` 视图边界，含与 1132 的差异与 native/mn 一致性的证据）、SD-02（`m2-stdlib-data.md` §5 编码线性/解析步数线性/拷贝移除/可验口径，数字与用例规模一致）、SD-03（`auto-av/language-parity.md` `.as` null TypeError 文案与捕获口径、守卫次序、非 nil 边界）、SD-04 与 SD-03 同文（能力回写在 `component-event-sessions.md`）。四个目标都是现行行为与决定，不是执行日记。
- **未覆盖/待 merge**：T-07 的冻结并集（`ace-av ace-stdlib ace-python ace-source case-av-language-parity`）与到期批量回归归 merge；`KNOWN-DEBT-AND-RISKS.md` 的 D-1125-01 / D-1132-CHARAT-VIEW-BOUND / D-1132-JSON-LONG-TEXT-COST 关闭记录与四条新债候选（见首轮 R 记录）在 merge 登记；Linux/WSL 腿按 2026-11-14 裁定排除。
2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 4 | from: work | to: review | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1139/auto-lang (branch plan-1139-dev) | commit: 9bbacd4592e12bbedf30ba727c018c2bb8011293 | next: merge (T-07)`。T-05b 并入完成后做了完整独立复审：首轮 needs_fix（R-01 新增规模用例 114.99 s 超 10 s 门、R-02 规范元数据缺一项、R-03 规范章节插入打断 1132 节），三项全部修复并在 `9bbacd459` 上复核通过（两个规模用例 2.815/2.516 s，最慢新增例 3.083 s）；AC-01～AC-06 达成，merge 门（T-07/AC-07）待下一步。
**`stage: merge | PLAN-1139:r1 | checkpoint: prepared`**（2026-11-25）。复审基线 `plan_revision: r1` / reviewed_commit `9bbacd459`（outcome pass，R-01～R-03 已闭）落在此树；`git status --porcelain` 空。落地面 = 4 份规范（`docs/specs/auto-av/project.md`、`docs/specs/auto-av/language-parity.md`、`docs/specs/ace-migration/m2-stdlib-data.md`、`docs/specs/ace-migration/component-event-sessions.md`，diff 即 SD-01～SD-04）+ 20 文件代码/测试面（`git diff --stat 8a9d68c57..9bbacd459` = 1196+/88-）。

**`checkpoint: landed`**。master 在交付窗口内被并行合入推进两次（`8a9d68c57` → `e6b2d2dcc` → `5798a4c21`，两次都只有 `docs/plans/**` 簿记），开发分支两次 rebase 后以 `git merge --ff-only plan-1139-dev` 落成 `02925113debd46b9fbb616a7ac970cbee7f81ed9`（无 merge commit，主检出 tip 与该提交相等）。哈希映射：`0a92991cb→a114487f5→…`（两次 rebase 逐提交推进）终态 `9bbacd459 → 02925113d`；`git range-diff` 6 条中 5 条 `=`，第 5 条（T-05b）仅因 master 新增相邻代码改变了 hunk 上下文——逐文件用 `git patch-id --stable` 核对 4 个被双方改动的文件（`av-core/src/av.rs`、`av/tests/conformance.rs`、`core/src/source/resolve.rs`、`lowering/src/hir_adapter.rs`），planned 与 master 补丁 id 全部相等，证明交付内容 = 复审内容 + master 既有改动。

**`checkpoint: canonical_verified`**。四份规范在交付提交上的 blob：`project.md` `d45e684eab7e…`（SHA-256 `404d377e61a181c0…`）、`m2-stdlib-data.md` `0db8dca69501…`（`4ed8bf40ae7fc72c…`）、`language-parity.md` `e6f7c248009b…`（`e343debd326dc54c…`）、`component-event-sessions.md` `2a0fa71fdde8…`（`c4c78cdc9cda3a2a…`）；主检出上四个 PLAN-1139 锚点均可在位（`## PLAN-1139`、`### 5. 长字符串的成本口径`、`.as ... 文案与捕获口径`、`**PLAN-1139 复核**`）。未写任何索引/旧 ledger；应用索引由规范源派生。

**冻结并集门（交付提交 `02925113d`，`cargo t` 固定组入口）**：

| 组 | 执行 | 结果 | 准备（s） | 运行（s） | 说明 |
| --- | ---: | --- | ---: | ---: | --- |
| `ace-av` | 1811 | **PASS** | 5.7 | 68.2 | 含本计划 4 个新用例文件；原 13 项存量红与 38 项装配红全绿 |
| `ace-stdlib` | 2 | PASS | 2.4 | 4.5 | |
| `ace-python` | 12 | PASS | 1.8 | 15.0 | 提供 `av-providers` 准备闭包 |
| `ace-source` | 1092 | 1091 过 / 1 红 | 2.6 | 15.4 | 唯一红 `plan116_handler_return::p116_bare_return_at_handler_top_level_compiles`：**主检出不引入本计划即红**（`e6b2d2dcc` 上单跑同样失败），属 PLAN-116 线，登记 `D-1139-SEEN-P116-HANDLER-RETURN` |
| `case-av-language-parity` | 598 | 597 PASS / 0 FAIL / 1 ERROR / 161 SKIP / 222 其他视图 NOT_RUN | — | 69.7 | 唯一 ERROR `py.float-args.1129.torch-lr-computed`（`av.resource.execution-wall`），按 2026-11-25 用户裁定记环境归因（D-1129-04） |

收据：`t07/r1/results.json` SHA-256 `69328c39aa37…`、`t07/r2/results.json` `f3b443e1211b…`、`t07/r3/results.json` `89a2efb8d328…`。本会话新增用例的实测时长（≤10 s 门）：`plan1139_v02_*` 0.265/0.983 s、`plan1139_v03_*` 0.124/0.154/0.340 s、`plan1139_script_dyn_type_error::*` 0.018–0.112 s、`plan1139_v04_encode_scale` 2.815 s、`plan1139_v04_parse_many_values_scale` 2.516 s、`plan1139_v04_encode_canonical_escapes_roundtrip` 3.083 s。等待：批 1 准备时另一 agent 的 `ace-aac-gen1` prepare 与 UI 测试在跑（负载 1%，未并行启动同组统一跑）。
**`checkpoint: archived`**。`git mv`（实际用文件移动 + `git add`：计划此前未跟踪）到 `docs/plans/archive/1139-av-stabilization-and-regression-repair.md`，frontmatter 置 `status: archived` / `completion_kind: delivered`。归档前逐项核对：任务 T-01～T-07 与计数一致（`current_step: 8 / total_steps: 8`）；交付/复审/归档效果均已核实；所有相对链接按归档目录重算（`../specs` → `../../specs`、`KNOWN-DEBT-AND-RISKS.md` → `../KNOWN-DEBT-AND-RISKS.md`、`archive/1132|1133` → 同级文件名、`1108/982/1063` → `../`），脚本复核 0 个失链；规范条目仍指向 `docs/specs/` 的四份文档。归档簿记与债务台账提交 `281ad293e`。

**`checkpoint: cleaned`**（2026-11-25）。移除前两树各跑一次 `wt-guard.ps1` 均 clean；`git worktree remove` 两个树（`auto-lang`、`auto-down`）与 `git branch -d plan-1139-dev`（曾指向 `02925113d`）全部成功，`git worktree list` 两仓均不再登记 `1139`，空组目录 `D:/autostack/.wt/lang-1139` 已删除。计划暂存区 `D:/autostack/plan-artifacts/plan-1139/` 在把 T-01～T-07 的收据与哈希折进本文件后整目录删除（7,191 文件，删除前实测 1,195,819,406 字节）；无具名未解决问题持有（四条新债与一条 master 侧红都只引用计划/规范文字，不需要本地件）。收尾路径对账：`D:/autostack` 下无组目录残留、`plan-artifacts` 无 `1139` 目录、系统临时目录无 `plan1139*`/`tmcase*` 残留；构建中间产物（两树的 cargo `target`、prepared 工具与 archive 包）随工作树删除，未回收进暂存区。主检出上另有其他会话的 `docs/design/**`、`docs/plans/.next-id` 等未提交簿记，未触碰。到期批量回归检查：1139 不被 10 整除、无可识别的新完成里程碑，`cargo t all` 未到期。

**`stage: merge | plan_id: PLAN-1139 | plan_revision: r1 | checkpoint: cleaned | outcome: pass | delivery_commit: 02925113debd46b9fbb616a7ac970cbee7f81ed9 | bookkeeping_commit: 281ad293e | canonical: docs/specs/auto-av/project.md, docs/specs/auto-av/language-parity.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/component-event-sessions.md | archive: docs/plans/archive/1139-av-stabilization-and-regression-repair.md | cleanup: two worktrees, merged branch, group dir and plan-artifacts scope removed | pending_merge_gates: none | holds: none`。
**部署观察（landing ≠ deployment）**：本计划只交付 debug/test 验证，未授权也未执行 release/部署。收尾时核对受影响的生产向工件：`experimental/ace/target/release/av-worker.exe` 时间戳 2026-11-22 20:52、`a2x-worker.exe` 2026-11-24 15:42，均早于本次交付提交 `02925113d`（2026-11-25）；按规程只记录为陈旧工件，未隐式触发 release 构建或重启。若后续要把 AV 的 char_at / JSON / `.as` 语义投放到发行包，需按显式部署授权另行构建。

**簿记修复（2026-11-25，merge 收尾）**：本文件在把 frontmatter 置为 `archived` 时用了全局字符串替换，误把 §9 五条历史收据里的 `status:` 字段一并改写（round 1–4 的 work 收据与应用后的 review 收据）。已按各收据写入时的真实状态逐条还原（round 1–4 work = `executing`，round 4 review = `reviewed`），旧→错→新值记录于本次修复提交；其余内容未动。教训：计划簿记的字段级修改只做定点替换，不对全文做同一子串的全局替换。

2026-11-25 · `stage: goal | plan_id: PLAN-1139 | plan_revision: r1 | round: 5 | from: merge | to: done | status: archived | outcome: pass | delivery_commit: 02925113debd46b9fbb616a7ac970cbee7f81ed9 | bookkeeping_commits: 281ad293e, 05618e61c, 8f9741d0f, 2057d7fb1 | canonical: docs/specs/auto-av/project.md, docs/specs/auto-av/language-parity.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/component-event-sessions.md | archive: docs/plans/archive/1139-av-stabilization-and-regression-repair.md | cleanup: two worktrees + merged branch + group dir + plan-artifacts scope removed, registry refreshed | pending_merge_gates: none | holds: none | next: done`。AC-01～AC-07 全部达成；四条新债与一条 master 侧红（PLAN-116）登记在 `KNOWN-DEBT-AND-RISKS.md`，torch 语料 ERROR 按用户裁定环境归因；批量回归未到期。

## 10. 待澄清事项

V-03 采用视图自身长度作为新的边界规则。V-04 的具体规模判据和其余失败的责任归属以 T-01 的实测核定。涉及改变既有资源预算、公共语言语义或验收范围的额外需求，记录实际差异后走对应决策。

2026-11-25 已裁定的两项（详见 §9 同日记录）：(1) `av.parity.1084.boxed-nil-arithmetic-script-catch` 并入本计划实现可捕获 dyn-type 错误（T-05b / SD-04）；(2) 两条 torch 语料 `av.resource.execution-wall` 记为环境归因，沿用 D-1129-04 的 owner 与关闭条件。
