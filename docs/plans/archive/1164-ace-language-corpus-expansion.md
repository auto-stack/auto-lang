---
plan_id: PLAN-1164
status: archived
completion_kind: delivered
feature_name: AC 语料扩容与面域补齐（脚本入口 / 文本返回值 / FFI provider）
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-12-04
plan_revision: 2
current_step: 7
total_steps: 7
depends_on: [PLAN-1163, PLAN-1170]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-ac/project.md]
new_spec_components: [docs/specs/auto-ac/script-entry-and-result-observation.md]
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-ac, auto-test-case, ace-migration]
---

# [PLAN-1164] AC 语料扩容与面域补齐（脚本入口 / 文本返回值 / FFI provider）

## 0. 变更摘要

### 2026-12-03 r2 · 解除与 PLAN-1068 的整案互等环

按 2026-12-03 裁定与 PLAN-1068 T-01 重冻台账，将 `depends_on` 从 `[PLAN-1163, PLAN-1068]` 调整为 `[PLAN-1163, PLAN-1170]`（均已归档）：本计划消费 [PLAN-1068](../1068-ace-m2b-three-backend-parity-and-aac-proof.md) 已有阶段证据（T-01 重冻逐行基线、1144/1163/1170 已落主直接 AC 交付），不再反等 1068 整案归档；本计划分项交付后由 1068 T-02/T-06/T-08 逐行接收。原任务、进度（0/7）与面域范围保持，同时纳入 1170 归档后的最新面域计数（N1/N3/F1/F3 及 8 条运行期 trap 观测 `D-1144-04`）。

PLAN-1144 把 604 条直接 AC 缺口按类具名；其中 93 条不属于「前端宽度」问题，而是**面域能力
缺口**：auto-script 入口 21 条（`N1`）、文本/对象返回值 18 条（`N3`）、外部 provider 绑定
72 条（`F1`）、节点 CPU oracle 1 条（`F3`）。同时用户 2026-11-29 要求「继续补齐更多的 AC
语料」。本计划承接这 93 条面域与语料扩容：把 `ac-native` 既有 42 案的同源行搬进共享语料、
为上述面域立 profile 义务或实现观测出口，并把能跑的行从 `#ignore` 转 PASS。

## 1. 目标

- **语料扩容**：把 `crates/auto-lang/test/cases/ac-native/` 的 42 案（core/scalar/red-controls/
  syntax/invalid）按「同一源 + 独立预期」并入共享 `language.suite.ad` 的作者结构（或按规范裁定
  保持引用式），使直接 AC 视图覆盖这批既有义务；缺口以具名行登记。
- **脚本入口面域**：为 `auto-script`（`.as`）决定 AC 侧义务——立 profile 义务并接线，或在
  `docs/specs/auto-ac/` 明写不属于直接 AC 面（21 行转 PASS 或转「已裁定不适用」）。
- **文本返回值观测**：为 `channel: text|object` 的返回值建立可判观测出口（例如受控 stdout
  result 通道或 typed result 帧），使 18 行可判；不可行则立 spec 边界。
- **外部 provider**：与 PLAN-1093/ABI 线对账，为直接 AC 面接 prepared provider 链接或明确
  记为无 AC 义务（72 + 1 行）。
- 非目标：不重做 LANGUAGE 前端（归 1163）、不改 AV/ABI 既有判据、不扩平台范围。

## 2. 架构方案

- 语料侧沿用 [Design 64](../../design/64-cst-language-native-bridge.md) 的语言 lane 与 1144 的
  named-skip 机制；新增面域以**加法**方式接在 `ac/mir-native-scalar-v1` 之外（新 recipe 或
  recipe 能力位），不改变既有 21 行的判据。
- 观测出口优先复用已交面：console 输出（`console.stdout`）、AV 的 `channel/result` 判定、
  ABI 的 prepared provider（`foreign: { kind, provider }`）。
- 与 1163 的族表解耦：1163 管「语言前端宽度」，本计划管「入口/返回值/provider 三类面域」。

## 3. 技术栈

Windows x64 MSVC、ACE 语言前端 + 共享 MIR、`ace-native`、TestCase AutoDown（`--target ac`）、
prepared provider（`scripts/test-governance/toolchains.json`）。实施专树
`D:/autostack/.wt/lang-1164/auto-lang`，分支 `plan-1164-dev`，材料目录
`D:/autostack/plan-artifacts/plan-1164/`。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../../specs/overview.md)、[AC 规范](../../specs/auto-ac/project.md)、[共享语料
  规范](../../specs/auto-test-case/feature-organized-corpus.md) §2.1、[1144 归档计划](1144-ace-ac-language-corpus-parity.md)
  §9 的 1068 消费表与 `D-1144-01..04`。
- 已实测：`N1` 21 行在 `ac_mn.rs:1740` 被 recipe 的 `.at` 断言拒（`syntax: auto-script`）；
  `N3` 18 行是 `channel: text|object` + `result` 文本；`F1` 72 行带 `foreign: { kind, provider }`
  （AV 的 prepared provider 面）；`F3` 1 行是 `nodes` 视图 oracle。
- `ac-native` 既有 42 案：`core-run`/`scalar-run`/`src-invalid`/`hir-*`/`red-controls`/`syntax`
  七类，均带独立 oracle；与共享语料的 `ac-direct` 行存在同源重叠，需先盘点去重再并。
- 授权：用户 2026-11-29「继续补齐更多的 AC 语料」；2026-12-04 `/goal 完成计划1164`（经 `/auto-plan-goal` 授权整条链：worktree 内建树与实施、独立复审、有界修复与 merge 收口，不改目标/验收/阈值/兼容承诺）。实施专树 `D:/autostack/.wt/lang-1164/auto-lang`（分支 `plan-1164-dev`，基面 `master@ac2d13f4cf`，依赖 `auto-down@680255b` detached），材料目录 `D:/autostack/plan-artifacts/plan-1164/`（已登记 `.retention/policy.json`）。平台/预算不变；若某面域需要改 AV/ABI 判据，先回 §10 提案。

## 5. 详细设计

### 5.1 语料并库与去重（T-01）

盘点 `ac-native` 42 案的 `(case id, 源 sha256, oracle)` 与共享语料 `ac-direct` 行做三向对账：
同源同 oracle → 保留共享行、ac-native 套件保持原样（引用关系写入语料规范）；同源异 oracle →
按行记录差异并交 1068；仅在 ac-native 的 → 以 `ac-direct` 或独立 check id 并入共享语料，
带独立预期与 `#ignore`（若当前 lane 不支持）或直接 RUN。

### 5.2 面域三件套（T-02～T-04）

| 面域 | 行数 | 处置 | 出口 |
|---|---|---|---|
| auto-script（`N1`） | 21 | 立 profile 义务 `ac.source.language.script/v1` 并接线，或 spec 明确不属于直接 AC | 新的 recipe 能力位或 spec 边界 |
| 文本/对象返回值（`N3`） | 18 | 以受控结果通道（stdout `result:<text>` 或 typed result）判值 | 父侧 oracle 比对，不改 exit 语义 |
| 外部 provider（`F1`）/节点（`F3`） | 72 + 1 | 与 1093/ABI、979 对账；可接则接 prepared provider，否则 spec 记无 AC 义务 | provider 根 + stub 准入 |

### 规范增量

| ID | 操作与目标 | 验收 |
|---|---|---|
| SD-01 | 新增 `docs/specs/auto-ac/script-entry-and-result-observation.md`：脚本入口域与文本返回值观测的 profile 义务（或明确不属于）。 | AC-02、AC-04 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md`：ac-native 42 案的并库/引用关系与新增面域行。 | AC-01、AC-04 |
| SD-03 | 更新 `docs/specs/auto-ac/project.md`：直接 AC 面域边界表（脚本入口/文本返回值/FFI）。 | AC-02、AC-04 |

## 6. 测试设计

| ID | 输入、入口和判据 |
|---|---|
| V-01 | T-01：ac-native 42 案逐案对账表（case/源 sha/oracle/归属）；并库后 `auto-case inventory` 的 `(case, check)` 集与源/oracle 摘要可复算，总数守恒。 |
| V-02 | T-02/T-03：脚本入口与文本返回值各给正例（真实运行 + 结果 oracle）与负例（拒绝/边界）；两族每行给出转 PASS 或「已裁定不适用」两态之一，不允许第三态。 |
| V-03 | T-04：provider 绑定正例（prepared provider 真实调用）与无权限负例；节点 oracle 行按 979 观测判定。 |
| V-04 | 冻结门：`case-ac-language-parity`（1163 后的族表不变红）、`case-ac-native`、`case-ac-mn`、`case-av-language-parity`（不新增红）、`cargo nextest -p auto-test-case`。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
|---|---|---|
| AC-01 | work | 语料扩容落地：ac-native 既有 42 案有明确归属（并库/引用），共享语料新增行带独立预期并可复跑。V-01。 |
| AC-02 | work | 三类面域（脚本入口/文本返回值/FFI+节点）各有结论：实现（行转 PASS）或 spec 明写不适用，二者互斥且逐行可查。V-02/V-03。 |
| AC-03 | work | 不新增 AV/ABI/Gen1 回归；直接 AC 既有 21 行判据不变。V-04。 |
| AC-04 | review | 独立复审核面域结论的证据与规范表述；核对无「静默不适用」。 |
| AC-05 | merge | 规范落库、归档与清理；1068 可消费面域结论。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [✅] T-01 ac-native 42 案对账与并库
  - owner_stage: work。产出三向对账表（`t01-ac-native-reconciliation.tsv`：42 = 20 并库 + 1 精确去重 `220-scalar-div-zero-trap` + 9 HIR 专属 + 5 标量/语法 profile 专属 + 3 red-control + 2 trace-marks + 2 多动作复用）。新增 4 份作者文件（`01_controls/loops-conditions.case.ad` 5、`02_basics/syntax-bindings.case.ad` 10、`03_numbers/overflow-traps.case.ad` 4、`05_calls/named-arguments.case.ad` 1）并入 `language.suite.ad`，实测 20/20 PASS；`auto-case inventory` 精确守恒 `37/625/2009 → 41/645/2029`（`suite_sha256: 0c4a4f93bad040ac`），旧 `ac-native.suite.ad` 原样保留。AC-01、V-01。
- [✅] T-02 脚本入口面域（N1 21 行）
  - owner_stage: work。结论：`auto-script`（`.as`）属于直接 AC 语言车道义务，无需新前端 profile（复用 `compile_language_source_with_metadata` 路径扩展名路由）。`ac_mn.rs` + `mn-worker.rs` + `driver.rs` 加法透传 `source_syntax`/`source_path` 并比对显式 `#### stdout`；`ac/mir-native-scalar-v1` 仍拒绝 `.as`（`plan1164_scalar_recipe_rejects_auto_script_syntax`）。21 行逐行结案：20/21 PASS（含 `ops.methods.1136.tensor-forward` 与 `av.parity.1084.boxed-nil-arithmetic-script-catch`），1/21（`py.mixed.1133.list-pure`）越过 `.as` 前端止于后端 `mn.unsupported.place`（`D-1144-01`，owner `PLAN-1068`）；零 `D-1144-N1` 残留。V-02 正负控全绿。AC-02、V-02。
- [✅] T-03 文本/对象返回值观测（N3 18 行）
  - owner_stage: work。采用每请求随机 nonce 认证的 stderr 传输帧 `MN-LANG-RESULT <nonce> <text|object> <hex-utf8>`（与 `console.stdout` 严格解耦），`collections_lower::ExitMode::DynAuto` + `collections-runtime::mn_coll_dyn_result`（附空节点时释放 `ac_text_runtime` 空闲元数据），并修复 `hir_adapter.rs` `Stmt::Assign` 对 `StrView` 赋值在 `Copy` 前误发 `BorrowEnd` 的根因（使 `legacy.04_control_flow.004_if_with_bool` 端到端通过）。18/18 行 PASS，零 `D-1144-N3` 残留；`plan1164_language_corpus` 5/5 真实 PE 回归 + V-02 错 `result`/错 `channel`/错 `stdout`/伪造 nonce 负控全绿。AC-02、V-02。
- [✅] T-04 外部 provider 与节点 oracle（F1 72 + F3 1 + r2 `D-1144-04` 8）
  - owner_stage: work。① Rust/C prepared provider（`19_ffi` 5 行）：`prepare_tools.py` 为 `ac/mir-native-language-v1` 准备 `av-providers`、`prepare-av-providers` 落盘 `parity1093_c.lib`、`load_provider_for_native` 校验描述符/stamp/DLL SHA-256 并选用导入 `.lib`（`f0_text_provider.dll.lib` / `parity1093_c.lib`），`driver.rs` 链接并暂存 `.dll`；5/5 PASS（日常零编译），缺 `ACE_AV_PROVIDER_ROOT` 必报错。② Python FFI（`20_script` 67 行）：明确裁定不属于直接原生 AC PE 面域（无 CPython 运行时，归 AV/A2PY），保行登记 `AC-SCOPE-PYTHON`（owner `PLAN-1164`），直接提交由 `mn-worker` 具名拒 `mn.unsupported.foreign-python`。③ 节点 CPU oracle（`F3` 1 行）：`mn-worker` 复用 979 `observe_age_h0`，`domain.node.1095.coexist` 增 `nodes: { Hello: ["你好"] }` 1/1 PASS，错 `nodes` 必红。④ r2 运行期 trap（`D-1144-04` 8 行）：语言车道附加 nonce 认证 `MN-LANG-TRAP <nonce> <mn.trap.*>`（保持非语言 `MN-COLL-TRAP code=N` 逐字节不变，经 `ace-aac-bridge::dynamic_box_distinguishes_equal_width_types_and_releases_values` 0.80s 实证），8/8 PASS，错 trap 码必红。零 `D-1144-F1`/`F3`/`04` 残留。AC-02、V-03。
- [✅] T-05 汇总并复验
  - owner_stage: work。代码与规范增量（`SD-01` `docs/specs/auto-ac/script-entry-and-result-observation.md`、`SD-02` `docs/specs/auto-test-case/feature-organized-corpus.md`、`SD-03` `docs/specs/auto-ac/project.md`）提交于 `plan-1164-dev@4393bf9cde`（46 files）。V-04 复验（prepared 清单 `dac9fbf3047b531f`）：
    - `cargo nextest run -p auto-test-case`: **167/167 PASS**（含 2 新增 author 正负单测）
    - `cargo test -p auto-lang-core --lib plan1164_gate_tests`: **2/2 PASS**
    - `ace-native`: `status_word_tests` **3/3 PASS**，`plan1164_language_corpus` **5/5 PASS**（2.21s，单案 <=0.52s），`lang_error_t03_1170` **PASS**，`plan1170_t05_text` **PASS**；`ace-aac-bridge::hosted::dynamic_box_...` **1/1 PASS**（0.80s）
    - `cargo t case-ac-native`: **PASS**（44/44）；`cargo t case-ac-mn`: **PASS**（3/3）
    - `cargo t case-av-language-parity`: 622/625 PASS + 2 PyTorch 冷启动超墙案隔离暖重放 PASS（`numpy-torch` PASS / `torch-lr-computed` 2.62s PASS）+ 仅 1 基线既有红 `legacy.cookbook.asynchronous.002_timeout`（`D-1145-06`），**零新增 AV 回归**
    - `cargo t case-ac-language-parity`: **403 PASS / 5 FAIL / 0 ERROR / 396 SKIP / 1225 NOT_RUN**（`coverage_gaps: []`，最慢单案 5.48s，0 案 >10s；活跃行 337→408，新增 71 活跃 + 1 节点加强全部 PASS）；唯一 5 FAIL 均为 untouched `master` `mn-worker.exe` 已存在的既有基线回归 `mn.unsupported.place: place element must be Copy (i32/bool)`（同 `D-1190-04` `closures_with_variant`，已单列 `D-1164-01` 于 `KNOWN-DEBT-AND-RISKS.md`）。
    - V-02/V-03 9 项可执行负控（`run_controls_1164.py`）：**9/9 PASS**；改动文件零新增编译器 warning。AC-01～03。
- [✅] T-06 独立复审
  - owner_stage: review。依赖 T-05。独立只读复审子代理对 `plan-1164-dev@4393bf9cde` 逐项核对代码 diff、安全/隔离不变量、42 案守恒、`run-5k_rkkcu`/`run-rneoltc5` 原始 `report.json`、2026-11-14 耗时/构建纪律与 `SD-01`～`SD-03`，结论 `pass`（仅 2 项低危非阻塞提示 F-1/F-2）。AC-04。
- [✅] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。`plan-1164-dev` 线性 rebase 至 `master@837f778596`（`4393bf9cde` → `8292bf8bfa` → `667eb425bf1f716645a30e48528246728157ec39`，`git range-diff` 等价；`8292bf8bfa` 重跑刷新门禁全绿：`auto-test-case` 167/167、`plan1164_language_corpus` 5/5、`case-ac-native` PASS、`case-ac-mn` PASS、`case-ac-language-parity` `run-ob4g98xb` 403 PASS / 5 既有基线 `D-1164-01` FAIL / 0 ERROR / max 7.04s / 0 >10s），`--ff-only` 落 `master@667eb425bf`。规范三件套（`SD-01`～`SD-03`）逐字节 SHA-256 校验通过。归档至 `docs/plans/archive/1164-ace-language-corpus-expansion.md`；三路径 `wt-guard.ps1` clean 后移除 `D:/autostack/.wt/lang-1164/{auto-lang,auto-down}`、`plan-1164-dev` 与空组目录；整目录删除 `D:/autostack/plan-artifacts/plan-1164/`（3,706 files / 153,894,864 B，0 残余，0 holds，无散落输出目录）并刷新 `.retention/policy.json`。`PLAN-1068` 可直接消费本计划冻结的逐族面域结论与 `SD-01`～`SD-03`。AC-05。

## 9. 复审记录

- 2026-11-29，`stage: new | plan_id: PLAN-1164 | plan_revision: 1 | outcome: pass | next: work/T-01`。
  依据用户 2026-11-29 裁定与 PLAN-1144 §9 的 1068 消费表（N1 21 / N3 18 / F1 72 / F3 1）。
  与 PLAN-1163 的分工：1163 管语言前端宽度（C1/C2/C3/C4 492 行），本计划管入口/返回值/provider
  三类面域与语料扩容。T-01～T-07、AC-01～AC-05 待实施与复验。
- 2026-12-04，`stage: review | review_scope: final | reviewer_identity: independent read-only review subagent (separate context, verified from code/diff/raw reports) | plan_id: PLAN-1164 | plan_revision: 2 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1164/auto-lang | branch: plan-1164-dev | reviewed_commit: 4393bf9cde5a3225bc2f59aa6643529e5ed0d8ed | base_commit: ac2d13f4cf | dependency_revisions: auto-down@680255b | spec_inputs: SD-01 docs/specs/auto-ac/script-entry-and-result-observation.md sha256=e7dd96bc071a309eb514c3c7aa01fb85eb0fd8a18ad8466f5edb60c19541d6ce, SD-02 docs/specs/auto-test-case/feature-organized-corpus.md sha256=703cb2eb454bca8e6520d1fddf64f0a94d07679386e8f304311951bcdd0aacf1, SD-03 docs/specs/auto-ac/project.md sha256=6bec79ba14a98a3b1761e45dcc63eadedd12169c419ce64d428f040e5efe8211 | acceptance_results: AC-01=pass, AC-02=pass, AC-03=pass, AC-04=pass, AC-05=pending(merge) | pending_closeout_gates: merge-into-master, canonical-spec-landing-check, archive-to-docs/plans/archive, wt-guard+worktree-cleanup, plan-artifacts-delete+retention-refresh | findings: F-1(low/cosmetic, leftover raw-run eprintln in plan1164_language_corpus.rs:106-113, --nocapture only), F-2(low/latent, collections-runtime last_trap_kind reset only on Ok in status()), F-3(info, target-ac SKIP=396 = 235 ac-direct SKIP + 2 legacy ac-native probe SKIP + 159 avm SKIP), F-4(info, providers manifest sha16=29e6875a60fa93c4) | evidence: git-worktree clean + 0 reparse points + 0 legacy-ledger/attachments writes; inventory 41 files / 645 cases / 2029 checks (suite_sha256=0c4a4f93bad040ac); run-5k_rkkcu case-ac-language-parity 403 PASS / 5 pre-existing master FAIL(D-1164-01) / 0 ERROR / 396 SKIP / 1225 NOT_RUN (max 5.476s, 0 >10s); run-rneoltc5 case-ac-native 44/44 PASS, case-ac-mn 3/3 PASS, case-av-language-parity 622 PASS + 2 PyTorch cold-timeout warm-replay PASS + 1 pre-existing D-1145-06; auto-test-case 167/167 PASS; plan1164_gate_tests 2/2 PASS; status_word_tests 3/3 PASS; plan1164_language_corpus 5/5 PASS (2.21s, max 0.52s, in-test <10s assert); V-02/V-03 9/9 negative controls PASS; debug/dev/runtime-dev profiles only, zero in-test toolchain builds | next: merge/T-07`。
- 2026-12-04，`stage: merge | key: PLAN-1164:r2 | outcome: pass | completion_kind: delivered | delivery_commit: 667eb425bf1f716645a30e48528246728157ec39 | rebase_chain: 4393bf9cde -> 8292bf8bfa (collections_driver.rs orthogonal conflict with PLAN-1068 T-17, verified on rebased state) -> 667eb425bf (exact git range-diff '=' over 837f778596, zero overlap with PLAN-1213) | checkpoints: prepared=ok, landed=ff-only(837f778596..667eb425bf), canonical_verified=ok(SD-01 e7dd96bc..., SD-02 703cb2eb..., SD-03 6bec79ba...), archived=docs/plans/archive/1164-ace-language-corpus-expansion.md, cleaned=ok(wt-guard clean x3; removed .wt/lang-1164/{auto-lang,auto-down}, branch plan-1164-dev, empty group dir; deleted D:/autostack/plan-artifacts/plan-1164/ 3706 files / 153894864 B, 0 remaining, 0 holds, .retention/policy.json refreshed) | post_rebase_gates(8292bf8bfa, prepared cf0f20dd4ce460e6): auto-test-case 167/167 PASS, plan1164_language_corpus 5/5 PASS (6.68s), case-ac-native PASS, case-ac-mn PASS, case-ac-language-parity run-ob4g98xb 403 PASS / 5 pre-existing D-1164-01 FAIL / 0 ERROR / 396 SKIP / 1225 NOT_RUN (max 7.04s, 0 >10s; earlier run-7ch3qirl had 22 host-load Deadline timeouts, cleanly recovered on clear-load replay) | occupancy_wait: waited for concurrent PLAN-1214 rustc build before case-ac-language-parity | deployment_note: no release/deploy requested or run; main checkout debug binaries (`auto-case`/`mn-worker`) are refreshed on demand via `cargo t --prepare-only` | batch_regression_due: not due (1164 % 10 != 0, not a milestone closure) | next: closed`。

## 10. 待澄清事项（已收敛记录）

- **`auto-script`（`.as`）入口取舍（T-02 已收敛）**：PLAN-1139/1163/1168/1170 后，`compile_language_source_with_metadata` 已按虚拟路径扩展名（`.as` vs `.at`）统一承载脚本方言（AV/A2R/Gen1 同入口），无需新增独立前端 profile `ac.source.language.script/v1`；最小合同仅为 `ac/mir-native-language-v1` 加法透传 `source_syntax` + `source_path` 并保持 `ac/mir-native-scalar-v1` 严格拒绝 `.as`。
- **文本/对象返回值通道取舍（T-03 已收敛）**：放弃将返回值混入 guest `stdout`（因 `004_if_with_bool` 同时调用 `print("I won!")` 与返回 `"succ"`，混写会破坏 `console.stdout` 独立判据），采用与 PLAN-1170 `MN-LANG-EXIT <nonce>` 同安全模型的 nonce 认证 stderr 传输帧 `MN-LANG-RESULT <16-hex-nonce> <text|object> <hex-utf8>`；父侧与 `#### stdout` 严格独立比对，且伪造/错 nonce 帧被拒绝。