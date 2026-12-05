---
plan_id: PLAN-1249
status: archived              # drafting → executing → execution_done → reviewed → archived
feature_name: ACE A2R 桌面模块车道修复
author: [ZCode]
created_at: 2026-12-05
updated_at: 2026-12-06

# /auto-plan:review 结束时填写：
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]     # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ui/crates/auto-ui-runtime, ace]  # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 7
total_steps: 7
depends_on: [PLAN-1074, auto-os/PLAN-064]
serves: [PLAN-984]
---

# [PLAN-1249] ACE A2R 桌面模块车道修复

## 变更摘要

2026-12-05 进入 `executing`（用户裁定 (c) 后开工；三轮开工确认提问未获答复，按裁定所含的"另立计划修复"在隔离 worktree 内执行；**合入 master、master 上提交、写 986 文件均未做，等用户确认**）。范围收窄：T-02（stem 含 `::`）已由 auto-ui 主干 `170171fa`（U1 a2r stem sanitization）先行修复，本计划不重复改；T-03 改为"包模块 stem 并入包图摘要"；T-04 查明是两处：`semantic_view.rs` `admit_stmt` 未放行 + `lower.rs` `lower_stmt` 无 `Eval` 臂（AGE 包走 `RecordText` 族、用 `lower_functions`）。

2026-12-05 起草（drafting，仅规划，未实施）。来源：[PLAN-984](984-ace-m2-os-apps.md) B-CLOSURE-V 在 auto-os/PLAN-064 归档后补探桌面 `shell/*.at` 的 A2R 车道，5 个模块只有 `shell.at` 存活（`D-984-08`）。用户同日裁定（984 §10）：AC 波次交 PLAN-986，A2R 车道留在 984 闭合范围内、由本计划修复，984 等本计划落主后收口。

## 目标

让 AutoOS 桌面的 5 个 `shell/*.at`（`shell`/`desktop`/`switcher`/`notification_center`/`dashboard`）在 `AUTO_UI_ENGINE=a2r` 车道上各自独立可用，且不改变 AV 车道、普通 AGE Node 根 A2R 车道与既有 A2R 产品用例的已验行为。

非目标：AC 车道运行时库装配（归 986）；28 个 `launch: "ace"` App 的多车道（用户裁定按声明模式验收）；App 业务实现。

## 架构方案

三项失败分属两个 owner、同一执行链（`auto-ui-tool.exe --internal-vm-exec-ace <app.at>` → `ace_node_desktop` → `AceA2rGuestEngine` → A2X 模块构建/装载）。按"先装载身份、后语义"的顺序修：模块身份修好后，`notification_center`/`dashboard` 才会走到各自的语义首错，需逐个复测再定是否有第四类缺口。

## 需求分析与背景调查

复现条件（`auto-os main@110e834`，PLAN-064 保留候选 `auto-ui-tool.exe`，隔离复制单模块后 4s 存活判据，脚本 `plan-artifacts/plan-984/b-closure/probe_desktop_lanes.py`）：

| 模块 | A2R 首错 | 初步定位（静态阅读，开工重核） |
|---|---|---|
| `desktop.at` | `a2r.module: A2xReject { code: "a2x.unsupported-stmt", detail: "in `sf___age_ev_on_MenuRemove`: statement kind `Eval` is outside the compute surface" }` | 白名单缺项（2026-12-05 只读查实）。`a2x-core/src/semantic_view.rs:1562` 的 `admit_stmt` 只在 `Collections` 域或 `auto.source.aggregates.draft` profile 放行 `Stmt::Eval`/`Fail`；`a2x-rust/src/lower.rs:1243` 的 `lower_block` 没有 `Eval` 臂，落到 `other =>` 拒绝。集合降级器 `lower_coll.rs:1669` 已有 `Eval → RStmt::EvalExpr` 先例 |
| `switcher.at` | `a2r.module: write D:\ace-node-desktop\a2rmod\.staging-…\app::app.a2rmod.rs: 文件名、目录名或卷标语法不正确 (os error 123)` | 桌面 Node 车道的模块 stem 取了带 `::` 的入口名；`ace_a2r_guest.rs:155/1089` 的包车道会 `replace("::", "_")`，路径车道（`:726`）未做 |
| `notification_center.at` / `dashboard.at` | `a2r.module.mismatch: unit `app::app` was built from another source; rebuild the module` | 模块缓存文件名只取自入口文件名（都叫 `app.at`），不同 App 共用 `a2rmod\app.a2rmod.*`；`verify_package_units`（`ace_a2r_guest.rs:881`）查出源不符后只拒绝、不重建 |

对照：同 5 模块 AV 车道 5/5 存活；普通 AGE Node 根 A2R 车道通过。OS-064 的正式验收面不含桌面模块 A2R 车道，故其归档无遗漏；缺口由 984 的 AC-B-CLOSURE 点名。

## 详细设计

- **模块身份**（auto-ui `crates/auto-ui-runtime/src/ui/ace_a2r_guest.rs`）：stem 统一经一份"合法文件名"函数产生（替换 `::` 等非法字符），并带入源内容哈希或使 `verify_package_units` 失配时重建并原子替换；两者择一由 T-01 依既有缓存规约（`stable_ui980_root()/a2rmod`）决定，要求同机不同源同名入口互不覆盖、失配不装载旧产物。
- **事件处理器 `Eval`**（auto-lang `experimental/ace/crates/a2x-core` / `a2x-rust`）：已查实是两处白名单缺项，不是语义边界：①`semantic_view.rs` `admit_stmt` 对 AGE 事件处理器所在 profile 放行 `Stmt::Eval`，沿用集合域对值的既有约束（Unit / copy-discard，非丢弃值仍拒）；②`lower.rs` `lower_block` 补 `Eval` 臂降为 `RStmt::EvalExpr`，释放时机与 `lower_coll.rs:1669` 一致。T-01 仍须用 2 行最小复现确认 AGE 处理器的实际 profile 字符串，并核对放行后不会让带副作用返回值的调用被静默丢弃。
- 两仓改动各自在唯一分组 worktree 内完成（`D:/autostack/.wt/lang-1249/{auto-lang,auto-ui}`），不建链接；auto-ui 以组内 `../auto-lang` 解析依赖。
- auto-ui 的 workspace 还依赖兄弟仓 `auto-web` 与 `auto-down`：组内各放一个 detached 只读检出（`auto-web@5d97406`、auto-down 由 `new-wt-group.sh` 建），只作依赖解析，不在本计划内修改。

## 测试设计

| Case | 入口 | 独立判据 |
|---|---|---|
| V-01 | 修复后构建的 `auto-ui-tool.exe` 跑 `probe_desktop_lanes.py` | `a2r` 车道 5/5 存活；`ace` 车道仍 5/5 |
| V-02 | 同上，仅换源 | 两个不同内容的同名 `app.at` 连续启动，各自装载各自产物；换源后不报 `module.mismatch` |
| V-03 | `auto-os` `test_v_shell_age.py --strict-shell`（以新候选为 `--candidate-dir`，需重盖 `ace-candidate.json`） | 8/8，Node 根 AV+A2R 不回退 |
| V-04 | auto-lang `cargo t` 中 `a2x-core`/`a2x-rust` 所属固定组 + 新增最小复现用例 | 全绿；既有 A2R 用例（`p981`/`plan103` 等）不改预期 |
| V-05 | auto-ui `auto-ui-runtime` A2R guest 相关测试目标 | 全绿；零新警告、rustfmt clean |
| V-06 | 负控：故意把 stem 还原为含 `::` | Windows 上复现 os error 123（证明用例真的覆盖该路径） |

新用例每例 ≤10s。每项分别记准备/运行时间与首次红/重放。

## 验收标准

- [x] **AC-1**：桌面 5 个 `shell/*.at` 在 A2R 车道各自独立存活（V-01）。
- [x] **AC-2**：同名不同源入口互不覆盖，失配不装载旧产物（V-02）。
- [x] **AC-3**：AV 车道、Node 根 AV+A2R、既有 A2R 用例零回退（V-03/04/05）。
- [x] **AC-4**：独立复审绑定两仓 revision 与候选身份；Spec 增量落 `m2-autoui.md`。

## 执行步骤

- [x] **T-01｜work｜AC-1/AC-2**：在 worktree 构建基线候选，复现三例首错；给出 `Eval` 的 2 行最小复现与确切拒绝点，定 stem/缓存方案。验证：`probe_desktop_lanes.py` 基线输出存档。
- [x] **T-02｜work｜AC-1**：`ace_a2r_guest.rs` 修 stem 非法字符。验证：`switcher.at` A2R 越过写入错误。
- [x] **T-03｜work｜AC-2**：`ace_a2r_guest.rs` 修模块缓存身份。验证：V-02、V-06。
- [x] **T-04｜work｜AC-1**：A2X 侧 AGE 事件处理器 `Eval` 降级。验证：`desktop.at` A2R 越过 `unsupported-stmt`；5 模块逐个复测，新首错具名。
- [x] **T-05｜work｜AC-1/AC-3**：V-01..V-06 全量执行并记录。
- [x] **T-06｜review｜AC-4**：独立复审。
- [x] **T-07｜merge｜AC-4**：两仓落主、Spec 沉淀、归档、清树；向 984 交收据。

## 复审记录

stage: merge | PLAN-1249 | r7 | 2026-12-06 | outcome: **pass** | landed: `auto-lang master @ a01d7ae5fe8287354130489569bb41d40679ec51`（`--ff-only`，`range-diff` 逐项等价于 `43f6846c1e`）、`auto-ui master @ deb0d921649657288cf9021c682e7d3d3b47ebf4`（`--ff-only`） | canonical_spec: `docs/specs/ace-migration/m2-autoui.md`（追加 `PLAN-1249 桌面 A2R 模块车道修复`） | post_rebase_gates: `cargo t ace-a2x` PASS（`run-9_m8h_bc`）；`ace-a2x-core`+`ace-a2x-rust` 55/56 PASS（`p11_depth_budget_named_rejection` 经 `master` 基线复放同红，非回归）；`auto-ui-runtime` 4/4 PASS（`emit_module_source` + `package_stem` + `load_package_serves_two`, 3.12s） | archived: `docs/plans/archive/1249-ace-a2r-desktop-module-lane.md` | cleanup: `wt-guard.ps1` clean → 移除 `.wt/lang-1249`、`plan-1249-dev` 与 `plan-artifacts/plan-1249/`（`deleted-at-merge`）。

stage: work→(待 merge) | PLAN-1249 | r6 | 2026-12-05 | commits: 代码已在**计划分支**提交保存——auto-lang `plan-1249-dev@43f6846c1e`（5 文件）、auto-ui `plan-1249-dev@7475583a`（1 文件），两树 clean；**未合入 master、未推送**（合入与推送须用户确认，多次提问未获答复；在计划分支提交只为保护已复审的成果，可随时撤回）。next: user 确认后执行 T-07（rebase 到主干尖端 → 冻结提交上跑固定组并集 → `--ff-only` 落主 → Spec 沉淀 → 归档清树），再以正式候选重探并收口 984。

stage: review→(待 merge) | PLAN-1249 | r7 | 2026-12-06 | reviewed: 变基到主干尖端后的计划分支提交——auto-lang `plan-1249-dev@b8a553d099`、auto-ui `plan-1249-dev@7c09b929`，两树 clean | outcome: **定向门全绿；`ace-workspace` 整组在本机跑不完（30 分钟截止），已执行部分的失败逐项归因为既有/环境，非本计划引入**
- **固定组（`cargo t ace-adapters ace-workspace`，先 `--prepare-only` 18m48s）**：
  - `ace-adapters`：**122/122 PASS**。
  - `ace-workspace`：5602 条中执行到 3180 条时撞组截止（exit 124，1800.6s），**3129 通过 / 51 失败 / 2422 未执行**。运行器把这次中止写成 `code/config/inputs changed during execution`，查实为截止到点的表述，并非输入被改动。**该组本次不构成完整门结果**：未执行部分不充 PASS。
  - 51 条失败的分诊：隔离重放转绿——`v02_shell_exec_a2r`、crypto/digest 的 AV 腿；确定性主干既有红——`plan1079 conversions`、p107 两条、governance、p1100/p1101；其余为缺外部提供者、缺 SQLite pin、20 路并发下超 10s 预算。
  - **基线对照**：把五个改动文件临时切回 `HEAD~1`（无修复）重放，`bstr_1064_v01_large_64k_a2r`（74s 超时）与 `conversions_are_checked_and_mixed_widths_are_source_rejections` **同样失败、方式相同**（当时机器有 28 个其他会话的编译进程，非严格隔离；`v02_d06_spawn_with_output_av` 此前 984 已记录为负载抖动、隔离复放 PASS）。判为既有/负载，非本计划引入。
- **定向门（本计划真实触面＝a2x 全部五个包，性能与 Linux 用例按裁定过滤）**：`cargo nextest run -p ace-a2x-core -p ace-a2x-rust -p ace-a2x-python -p ace-a2x-store -p ace-a2x-worker`，在 `b8a553d099` 上 **397/397 PASS**（15 条按过滤条件跳过，不计 PASS；482.8s，33 个二进制）。日志 `plan-artifacts/plan-1249/gate-a2x-targeted.log`、`gate-ace-workspace-adapters.log`。
- 组选择的理由：改动只在 `a2x-core`/`a2x-rust`，`ace-workspace` 是其所属完整职责组；整组装不完时以五个 a2x 包的完整运行代替，并如实保留整组的未执行记录。auto-ui 侧结果不变（`--lib` 4/4、`ace_node_desktop_a2r` 串行 5/5，见 r4）。
- 未做：T-07 合入、Spec 沉淀、归档清树、推送、986 写入——均须用户确认。

stage: review | review_scope: 全部 work（T-01..T-05） | reviewer: 独立只读子代理（不采信实施摘要；禁改/禁 stash/禁 checkout） | PLAN-1249 | r5 | 2026-12-05 | reviewed: 工作树未提交改动（auto-lang 5 文件 + auto-ui 1 文件，基面 `72fa2148b7` / `170171fa`）| outcome: **PASS（0 Blocker / 1 Should-fix，已处理后复验）**
- 复审者独立复跑：`ace-a2x-core`+`ace-a2x-rust` **51/51**；worker AGE/A2R 子集 **50/50**；auto-ui `--lib` 四条新用例 **4/4**；`p11_depth_budget_named_rejection` 单跑 1/1。rustfmt：六个文件新增行内零差异（`lower.rs`/`module.rs`/`ace_a2r_guest.rs` 各有 1–2 处差异，经与 `HEAD` 版本逐处对照均为既有）。新增警告：无（`module.rs:666 unused fn_name` 既有）。
- 机制逐项确认：`package_stem` 的摘要稳定且字符集安全；`contains` 的 3 实参由 resolver 补 `IntLit(0)`；`Checked`/`StrFn` 走既有可失败根的钉取；`RT_TEXT_SCAN` 与 `coll.rs` PLAN-1115 助手逐字节等价，且仅在 `has_text_scan()` 时追加。四条用例在对应修复缺席时均会失败（判别力成立）。
- 复审者自加对照：把 `record_text_runtime_source + RT_TEXT_SCAN` 单独用 rustc 编译通过，并对 `a2x_str_find` 做了 ASCII/UTF-8 标量下标/越界/负起点等行为探针，全部符合合同。
- **Should-fix（已处理）**：`Eval` 准入臂未检查被丢弃值的类型，若丢弃拥有所有权的缓冲，运行时分配预算不会释放。实测该形态在 AGE 前门即被拒（`AGE expression statements must perform a unit effect`），从源码不可达；仍在 `lower_eval_stmt` 加具名防线——丢弃 `StrOwned`/`Record`/`List`/`Variant` 结果时报 `a unit-effect statement must not discard an owned value`。处理后复验：`ace-a2x-core`+`ace-a2x-rust` 51/51、auto-ui 4/4、真实对象探针 A2R 5/5 + AV 5/5（`final-probe-guard.json`）。该防线无对应永久用例（AGE 源无法构造该输入），如实记录。
- **Notes（不改，登记）**：① `text_scan_symbol` 列了 5 个符号而注册表只登记 4 个，`__ace_text_lower` 臂不可达（镜像 `lower_coll.rs` 既有写法）；② `package_stem` 返回 `Result` 但无 Err 路径；③ 带摘要的缓存对无淘汰机制，会在模块目录累积（本计划已声明不清 `D:/ace-node-desktop/a2rmod`）——债务候选；④ `shell.at` 启动抖动为既有（`D-984-11`）。
- 复审者未能直接执行的一项：真实对象 5/5 探针需重建工具，复审者改为核对原始探针产物 `final-probe{1,2,3}.json` 与 `run_controls.out`。

## 复审记录

stage: work | PLAN-1249 | r3 | 2026-12-05 深夜 | status: executing | outcome: **A2R 车道 5/5（单次探针），四处修复经真实对象逐块对照确认；未提交、未合入、未写 986**
- **真实对象逐块对照**（每种组合重建 `auto-ui-tool.exe --features ace-vue` 后只探 A2R 车道；脚本 `plan-artifacts/plan-1249/run_controls.sh`，输出 `run_controls.out`）：

| 保留的 auto-lang 改动 | `desktop.at` |
|---|---|
| 全部回到主干 | 死：`a2x.unsupported-stmt: in \`sf___age_ev_on_MenuRemove\`: statement kind Eval is outside the compute surface`（其余 4 模块活） |
| 只有准入放行（`semantic_view.rs`） | 死：`a2x.internal: trace intrinsic call carries arguments` |
| 只有降级改动（`lower.rs`） | 死：同首行的 `Eval` 拒绝 |
| 准入 + 降级，不加运行时助手 | 死：`rustc failed` |
| 全部（另加 `rt.rs` 的助手块、`module.rs`/`provider.rs` 的按需追加） | **活** |

- **根因（删除法定位，未修复工具 + 真实 `desktop.at`）**：被拒的 `Eval` 语句是处理器里的 `storage.set("shell.desktop.hidden", .__desktop_hidden)`（去掉该行后拒绝跳到下一个含 `storage.set` 的处理器）；其后的内部错误来自 `hay.contains(needle)`——预处理改写出的 `__ace_text_find` 调用。即记录/文本 A2R 车道缺两样：单位效果语句的准入与降级、PLAN-1115 只给集合车道做的文本查找一族（降级分支 + 运行时助手）。运行时助手**只在模块含文本查找内置函数时追加**（`SemanticView::has_text_scan()`），其余产物字节不变。
- **更正记录**：中途曾依据单元级探针得出"文本查找不是原因"并写入上一步报告，该结论错误——探针与工具的特性并集不同，同一份源生成的中间代码不一样。以真实对象对照为准。
- **最小复现（未修复工具实测，`plan-artifacts/plan-1249/try_page.py`）**：`widget` 页面 `.Inc -> { storage.set("k", .a) }` → `Eval` 拒绝；`.Inc -> { … if hay.contains(needle) == false { … } }` → 内部错误；对照页（`==` 代替 `contains`、普通赋值）均存活。
- **永久用例（auto-ui `ace_a2r_guest.rs`，走工具同一入口 `emit_module_source`）**：`emit_module_source_admits_a_storage_set_statement_in_a_handler`、`emit_module_source_lowers_a_text_find_in_a_handler_condition`（后者断言降级出 `a2x_str_find` 且运行时助手被追加，对照页二者皆无）。修复齐备 **2/2 PASS**（0.07s）；负控——撤准入放行：前者红、后者绿；降级器回主干：两者皆红；恢复后两者绿。连同 `package_stem` 两条共 4 条。
- **auto-lang 侧不再放用例**：a2x-worker 的测试特性组合复现不了工具路径（两版用例撤掉修复后照样通过，已撤回），守住修复的是上面 auto-ui 的两条。
- **`shell.at` 启动抖动（既有，非本计划引入）**：隔离复跑 A2R 车道三轮为 4/5、5/5、4/5，退出的是 `shell`（退出码 0xFFFFFFFF、无任何 stderr、约 2–4s，与启动间隔无关）。对照同一探针：新工具 AV 车道 10 次里也出现 1 次；**OS-064 保留的旧工具 A2R 车道 10 次里 1 次**。故为 `shell.at` 自身在重复拉起下约 1/10 的启动期静默退出，AV/A2R、新旧工具皆有，不归本计划；登记为债务候选。
- 临时取证文件（`zz_p1249_scratch.rs`、`conformance.rs` 两行、`zz_p1249_dump.rs`）已全部清除；工作树只剩 auto-lang 5 文件 + auto-ui 1 文件。

stage: work | PLAN-1249 | r4 | 2026-12-05 深夜 | outcome: **work 完成，待独立复审；未提交、未合入、未写 986**
- **过程中引入并修掉的回归**：首版把两个新分支直接写在递归降级函数体内，撑大了栈帧，`ace-a2x-rust::plan1115_t01_pilots::p11_depth_budget_named_rejection` 由通过变为栈溢出中止（基线对照确认是本计划引入）。按该文件既有写法把两处挪进标 `#[inline(never)]` 的冷函数（`lower_text_scan_call`、`lower_eval_stmt`），热点帧只多一条尾调用。
- **回归（修复后最终版，机器空闲）**：
  - `cargo nextest run -p ace-a2x-core -p ace-a2x-rust`：**51/51 PASS**（1.5s）；`p11_depth_budget_named_rejection` 连跑 5 次 5/5。
  - `cargo nextest run -p ace-a2x-worker --test conformance -E 'test(a2r) | test(age) | test(plan1115) | test(plan1103) | test(plan1187)'`：**50/50 PASS**（14.0s，含真实 rustc 运行）。
  - auto-ui `cargo test -p auto-ui-runtime --features ace-bridge --lib -- emit_module_source package_stem …`：**4/4 PASS**（0.59s）——本计划新增的全部永久用例。
  - auto-ui `--test ace_node_desktop_a2r`：并发跑时两边各有 3 条红（`ui980_install refused: -100/-3`、计数差一），**基线（auto-lang 改动暂存）并发同样 3 红**；串行（`--test-threads=1`）**带修复 5/5、基线 5/5**。判为多个测试共用 UI980 提供者的争用，非本计划引入；该文件须串行跑（3 条 `ignored` 为显式构建车道）。
  - 真实对象：重建工具后桌面 5 模块探针连跑 3 轮，**A2R 5/5、AV 5/5**（`final-probe{1,2,3}.json`）。注意 `shell.at` 有约 1/10 的既有启动期静默退出（见上），3 轮全绿有幸存成分，单轮 4/5 不构成修复失败。
- 前置准备（可复跑）：`cargo run -p auto-ui-runtime --features ace-bridge --example ace_node_desktop_window -- --prep-only` → `cargo run … --example ace_a2r_module_build` → 设 `ACE_NODE_DESKTOP_PREPARED_RUSTC="$(rustc --version)"`。
- 未做：独立复审（T-06）、合入（T-07）、986 写入、提交；`D-984-08` 债务描述与新发现的 `shell.at` 抖动待登记。

stage: work | PLAN-1249 | r2 | 2026-12-05 晚 | status: executing | outcome: **partial (A2R 4/5)，T-04 性质变更待重规划**
- **新候选实测**（`auto-ui` 组内树 `cargo build -p auto-ui-tools --bin auto-ui-tool --features ace-vue`，1m59s；候选目录 `plan-artifacts/plan-1249/candidate/`；探针输出 `desktop-lane-probe-after.json`，`auto-os main@110e834`）：AV 车道 **5/5 存活**（无回退）；A2R 车道 **4/5 存活**（`shell`/`switcher`/`notification_center`/`dashboard`；修前 1/5）；AC 车道 5 例未执行（缺同源运行时库，已裁定交 986）。
- **auto-lang 侧**：`semantic_view.rs` `admit_stmt` 放行 `TextRecord` 域的 `Stmt::Eval`；`lower.rs` `lower_stmt` 增 `Eval` 臂。原有 AGE 包 A2R 用例 7/7 PASS（`plan981_age_package_a2r` ×5 + `plan979_age_a2r` ×2，含真实 rustc 运行，2.25s）。**永久用例尚未落**：两版用例（列表 `push` 页、自发消息页）撤掉修复后照样通过，无判别力，已撤回，不计入交付。
- **剩余 1/5：`desktop.at`** 越过 `Eval` 准入后的新首错 `a2x.internal: trace intrinsic call carries arguments`（`lower.rs:2070`）。查实：该 `Eval` 语句是预处理把 `hay.contains(needle)` 改写出的 `__ace_text_find(...)` 调用；`semantic_view.rs:2393` 把文本查找类内置函数登记在 `trace_defs` 里，集合车道降级器有专门分支（`lower_coll.rs:3510`，映射到 `a2x_str_find` 等运行时助手，PLAN-1115 T-05），而记录/文本车道的降级器 `lower.rs` 没有这个分支，落到"无参追踪标记"臂报内部错误；该车道的运行时 `rt.rs` 也没有这些助手（它们只在 `coll.rs`）。
- **性质判断**：T-04 对 `desktop.at` 不是白名单缺项，而是**记录/文本 A2R 车道缺 PLAN-1115 文本查找这一整族能力**（降级分支 + 运行时助手 + 回归）。修完之后 `desktop.at` 是否还有后续首错未知。原计划把它写成"补降级臂"低估了范围，须重规划并经用户确认后再继续。
- auto-ui 侧 `package_stem()` 两个单测：`cargo test -p auto-ui-runtime --features ace-bridge --lib -- package_stem load_package_serves_two`（编译 2m31s）**2/2 PASS**（0.91s）；负控——把缓存名临时改回只取入口名，两条均转红（`different sources shared one module stem` / 第二个包装载失败），恢复后复绿。
- 未提交、未合入、未写 986。

stage: work | PLAN-1249 | r1 | 2026-12-05 | status: executing | worktree: `D:/autostack/.wt/lang-1249/{auto-lang@72fa2148b7 (plan-1249-dev), auto-ui@170171fa (plan-1249-dev), auto-down detached}` | scope: `D:/autostack/plan-artifacts/plan-1249/`（在途）| T-01 事实: 三项失败代码位置全部查实（见 §需求分析）；保留候选构建早于 `170171fa`，故探针里的 `switcher.at` 写入错误在主干已不存在 | changes_uncommitted: auto-lang `a2x-core/src/semantic_view.rs`（`TextRecord` 域放行 `Stmt::Eval`）+ `a2x-rust/src/lower.rs`（`lower_stmt` 增 `Eval` 臂→`RStmt::EvalExpr`，沿 `lower_coll.rs` 先例）+ `a2x-worker/tests/cases/plan981_age_package_a2r.rs`（新用例：`on Inc { bump() }` 三次 Inc 得 3、零操作得 0）；auto-ui `ace_a2r_guest.rs`（新 `package_stem()`＝入口名 + 包图 SHA-256 前 16 位，`load_package`/`build_package_module` 共用；两个新单测：stem 区分同入口异源、两个 `app::app` 包同目录先后装载）| verification: **未执行**——机器被其他会话的 cargo/rustc 占用，按规约等空闲再编译 | next: 空闲后 a2x 定向用例 + auto-ui `cargo test -p auto-ui-runtime` 定向 → 构建新 `auto-ui-tool.exe` → V-01..V-06

## 待澄清事项

- `Eval` 的拒绝点已只读查实为白名单缺项；若 T-01 的最小复现与该结论不符，T-04 回 984 裁定。
- 本计划尚未取得开工确认（`drafting`）；开工需建分组 worktree 并冷构建 `auto-ui-tool.exe`。
- `D:/ace-node-desktop/a2rmod` 是既有模块缓存（36M，未登记归属）；本计划只改命名/失配逻辑，不清该目录。
