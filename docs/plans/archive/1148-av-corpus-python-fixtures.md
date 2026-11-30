---
plan_id: PLAN-1148
status: archived
feature_name: AV 共享语料的 Python 夹具导入与 17 例反向算术验收
author: [Codex]
created_at: 2026-11-27
updated_at: 2026-11-29
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1137, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-test-case/document-cases.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-016]
affects: [auto-test-case, auto-av]
---

# [PLAN-1148] AV 共享语料的 Python 夹具导入与 17 例反向算术验收

## 0. 变更摘要

r1 承接 [D-1137-01](../KNOWN-DEBT-AND-RISKS.md#d-1137-01--分派语料用例对-av-语料运行器只能具名跳过closed2026-11-29-plan-1148-merge-关闭)。让普通 AV 共享语料运行器加载用例声明的 Python 夹具，恢复 17 条检查的实际执行。

## 1. 目标

从 `case-av-language-parity` 实跑 1137 的 17 个反向算术检查。共享 Auto 源、Case/check ID 和已有判据全部沿用，包括调用顺序、退出值、输出、异常类型及源码位置。范围限 AV 共享入口的夹具装配和相应测试维护。A2PY 的同源专项和现有语料选择继续沿用其现行入口。

## 2. 架构方案

AutoDown 的 AV 检查声明测试所需的 Python 模块文件。TestCase 父端读取声明，解析受管相对路径并绑定运行输入身份，通过现有的 `ac-av/language-source-run-v1`、AV worker 和已准备的 Python provider 把文件提供给本次执行。具体传递方式由 T-01 用一个成功例和缺件反例确定，优先复用 TestCase 已有文件解析和子进程会话。

## 3. 技术栈

AutoDown TestCase、Rust AV worker、已有 CPython provider。实施专树 `D:/autostack/.wt/lang-1148/auto-lang`，分支 `plan-1148-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1148/`。Windows 首验，Linux/WSL 按既有环境规则执行。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../../specs/overview.md)、[文档式用例](../../specs/auto-test-case/document-cases.md)、[共享语料规范](../../specs/auto-test-case/feature-organized-corpus.md) 和 [1137 归档](1137-ace-python-reflected-arithmetic.md)。起草读取 `8a61741ae` 的主检出，T-01 冻结实际工作基面。
- [共享语料](../../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad) 当前有 19 条 AV Probe，其中 17 条带 `#ignore`。跳过原因是 `pyops_1137` 未进入共享运行器的导入路径。另两个 Torch Probe 已启用。已有 `ace-abi` 专项用 `sys.path` 预备程序、A2PY 专项把模块放到生成入口旁，双方均用同一份 Auto 源和 [手写参考](../../../crates/auto-lang/test/cases/ace-m2/python-1137/reflected_ref.py) 判定。`ace-abi` 中的语料清单测试还固定了旧 `#ignore`，恢复后应改为校验相同 17 条已启用并引用夹具。
- 2026-11-27 用户授权在 AutoLang 仓为 D-1137-01 建计划。此轮交付草案和债务归属，实施从 T-01 开始。

## 5. 详细设计

- 用例声明显式引用现有 [`pyops_1137.py`](../../../crates/auto-lang/test/cases/ace-m2/python-1137/pyops_1137.py)，作为测试运行输入。优先复用 `crates/auto-test-case/src/{author,contract,ir}.rs` 的路径准入和解析能力。T-01 确认采用的属性与绑定粒度。夹具文件受 suite 既有根目录与读取约束，缺件或无效路径报具名准备错误。夹具内容或映射变化应使相关运行收据失效，并保留 Auto 作者源单独的指纹。
- `crates/auto-lang-core/src/test_cases/ac_av.rs` 把已解析的夹具交给本次 AV worker，核 `experimental/ace/crates/av/src/bin/av-worker.rs` 及现有 Python provider 接缝。测试使用本次运行的文件范围和已准备解释器，验证同名外部模块不会替代明示夹具，以及有夹具和无夹具的检查之间没有导入状态串扰。无声明用例沿现行配置。保持既有 provider 权限和资源判据。
- 修改语料说明和 `experimental/ace/crates/abi/tests/cases/py_binop_1137.rs` 的启用断言，再移除准确对应的 17 个 `#ignore`。保留两条现有 Torch AV 检查、A2PY 检查及原手写参考。

### 规范增量

| ID | 目标与变化 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 [文档式用例](../../specs/auto-test-case/document-cases.md)，记录夹具声明、路径约束、作用域、输入身份和缺件诊断。 | AC-01 |
| SD-02 | 更新 [共享语料规范](../../specs/auto-test-case/feature-organized-corpus.md)，记录 AV 反向算术的直接执行方式、选择及实测证据。 | AC-02 |

### 实际落地设计（T-01/T-02 核定，2026-11-29）

- **声明**：`### Auto` 下的可选属性 `import-module: "<fixture 根相对虚拟路径>"`，合同字段 `source.import_module`。语言语料的 fixture 根是 `test/cases`（`language.suite.ad` 所在目录），所以现有夹具以 `ace-m2/python-1137/pyops_1137.py` 直接引用，无需复制。路径域与 `file:` 载荷相同（拒 `..`、绝对路径、盘符、反斜杠），扩展名不受源码 `syntax` 约束。
- **准入与身份**（`auto-test-case/src/ir.rs`）：`resolve_case` 用 sidecar 同款有界读取（`max_sidecar_bytes`，含各级祖先 reparse point 拒绝）读入字节并哈希，得 `ResolvedImportModule { virtual_path, bytes, sha256 }`；缺件/越界/超限/与工程文件虚拟路径重名都是 `path: "import_module"` 的具名准备错误。`(虚拟路径, sha256)` 仅在声明时追加进 `source_sha256`，未声明用例身份逐字节不变；`files[..].sha256` 保持独立。inventory 的 `input_paths` 列出夹具路径。
- **交给 worker**（`auto-lang-core/src/test_cases/ac_av.rs`）：把**准入时读到的字节**写入本次运行产物目录的 `import-fixture/<模块文件名>`，随请求传 `import_module { path, dir }`。与 `file:` 载荷一致地传字节而非路径——运行导入的就是被哈希的那份，不存在"哈希后再读盘"的时间窗。声明了夹具而探针未绑定 foreign provider 是具名错误。
- **worker 侧的关键事实（T-01 实测）**：`run_foreign_chain` 每次调用都重新 `LoadLibrary` provider 闭包、返回时随 stub table `FreeLibrary`。在途实现把 primer 放在**独立的另一条链**上，返回成功但对 `sys.path` 的修改在链结束后消失（同进程探针：`insert` 程序内 `len(sys.path)=12`、`[0]` 为插入值；下一个请求回到 11 与原值），17 条仍会 `ModuleNotFoundError`。因此夹具必须在**用例自己的 provider 会话**上安装：`foreign_source::run_foreign_chain_primed(sides, …)` 在同一条链上依次执行 前置程序 → 用例 → 释放程序。前置程序 `use.py sys: path` + `insert(0, <dir>)`，释放程序 `pop(0)`，成败皆执行；准备/释放失败是具名错误（`foreign.import-fixture: …`），用例不运行或结果不被采信。链与闭包按请求加载/释放，这正是作用域的保证。
- **范围边界**："搜索路径上已有同名模块不能替代声明文件"在 worker 测试中以**声明目录位于 `sys.path[0]` 且恰好多一条**这一实际不变量来钉（同进程内无法在不污染宿主解释器目录的前提下布置一个"已有"的同名模块，见 §11 的覆盖边界）。

## 6. 测试设计

以下为计划验证。优先复用原样用例和已有合约测试，在实现树绑定实际 worker 和 provider。

| ID | 输入、入口与预期 |
| --- | --- |
| V-01 | 从共享入口执行至少一个成功例及一个原有 Python 运行错误例。已声明文件能导入，以原 stdout、退出值或异常种类和位置判定。删除夹具、给出无效路径或在外部路径放置同名模块，分别核具名准备错误或实际执行了声明文件。 |
| V-02 | 改动夹具字节后原证据失效。相邻检查中只有明确声明者获得导入能力。用已启用的非夹具检查作正向对照。 |
| V-03 | 用 `cargo t case-av-language-parity` 核准确的 17 条由 SKIP 变成真实 PASS，逐项对已有 oracle。同一文档的 Torch 与 A2PY 选择沿用原条件。实跑 `ace-adapters`、`ace-abi` 的受影响测试，若触及文档解码、A2PY 或 provider 准备，则加 `corpus`、`case-a2py-language-parity` 或 `ace-python` 的相应固定组。环境、未执行与实际输出分列。 |

## 7. 验收标准

| ID | owner_stage | 可复验结果 |
| --- | --- | --- |
| AC-01 | work | TestCase 通过显式声明加载本次夹具，内容可追溯。缺件或非法路径有独立诊断。同名模块和相邻检查隔离经 V-01/02 验证。 |
| AC-02 | work | 17 条在共享 AV 视图逐一真实 PASS，原源码、判据和非目标用例条件对账一致，专项对照与受影响回归通过。V-03。 |
| AC-03 | review | 独立核查输入来源、实际导入与运行、失败判据以及前后 17 条清单对账，确认符合 SD-01/02。 |
| AC-04 | merge | 正式落地复验结果，更新规范和 D-1137-01 的关闭收据，按仓规归档、清理。 |

## 8. 执行步骤

开工时在可用任务面板登记下列任务。

- [x] T-01 冻结 17 条并验证夹具接缝
  - owner_stage: work。读取共享清单和当前 `ac_av.rs` 至 worker/provider 的实际路径，记录相关 Case ID、源码及 oracle 身份，复现当前选择和一条缺夹具诊断。以 V-01 的最小正反例确定文件交接方式及证据身份。AC-01。
  - 证据（2026-11-29）：工作基面 `c646dbf6c`（分支 `plan-1148-dev` 自此处起）。19 条 AV Probe：`torch-both-sides`、`torch-runtime-left-values` 原已启用；17 条分派 `py.reflected.1137.{unrelated-forward, reflect-after-refusal, subclass-reflected, subclass-reflected-refuses, same-type-refuses, both-refuse, method-raises, uncaught-type-error, uncaught-method-raise, nested-left-fails-first, left-failure-skips-right, evaluation-order-sub, evaluation-order-div, runtime-left-values, shifted-positions, method-raises-with-reflected, text-left-operand}` 带 `#ignore`，基线组级记为 `SKIP: AV阶段暂缓非AV检查 (issue AV-ONLY-1078-1096)`。Auto 源与 `### Probe av` oracle 未改一字。在途实现经实测判定不可用（独立链 primer 无效，见 §5），改为同链 side program；文件交接为"准入字节物化到运行产物目录"。
- [x] T-02 接通每用例夹具导入
  - owner_stage: work。依赖 T-01。实现声明、受管文件解析与本次 worker 的导入，落实输入身份、缺件及隔离对照。V-01/02，AC-01。
  - 证据：提交 `12c94074f`。新增永久测试 11 条全部 ≤10s，见 §11 表 A/B。
- [x] T-03 启用 17 条并复验
  - owner_stage: work。依赖 T-02。更新语料和专项清单断言，核完整固定组和逐条结果，准备 SD-01/02。V-03，AC-02。
  - 证据：语料 diff 精确为 17 行 `-#ignore` + 17 行 `+import-module`（外加文件头说明段）；`ace-abi` 清单断言改为逐条校验 17 条已启用且各声明同一夹具、2 条 torch 不声明。固定组结果见 §11 表 C/D。
- [x] T-04 独立复审
  - owner_stage: review。依赖 T-03。从声明追到实际 Python 导入、AV 执行和父端终态，独立核对关键正反例。AC-03。
  - 证据（2026-11-29）：独立上下文复审代理（与实现会话分离的通用代理，只读 + 定向测试）对 `4f42510cf` 给出 `pass`（无 BLOCKER/MAJOR），4 项 MINOR 已在 `7f7a9900a` 修复并经同一代理定向复审 `pass`。详见 §9 与 §12。
- [x] T-05 合入并关闭债务
  - owner_stage: merge。依赖 T-04。对冻结版本按改面验收，将逐项结果写入本计划，更新规范与债务，归档并清理。AC-04。
  - 证据（2026-11-29）：交付提交 `36c9a3504` 以 ff-only 落地 master；规范源与债务更新见 §12；清理见 §12 `cleaned`。

## 9. 复审记录

- 2026-11-27，`stage: new | plan_id: PLAN-1148 | plan_revision: 1 | outcome: pass | next: work/T-01`。静态确认 19 条 AV Probe 中 17 条忽略，A2PY Probe 2 条，已定位需同步修改的 ABI 专项清单断言。实现与运行待开工。
- 2026-11-29，`stage: work | plan_id: PLAN-1148 | plan_revision: 1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1148/auto-lang | branch: plan-1148-dev | base_commit: c646dbf6c | code_commit: 12c94074f | dependency_revisions: 无跨仓依赖（auto-down 未触及） | task_ids: T-01, T-02, T-03 | evidence: 见 §11 | blockers: 无 | next_responsible_role: review`。
  - AC-01：声明/准入/身份/物化/同链安装/隔离共 11 条永久测试绿（表 A/B）；缺件、相对路径、无 provider、与工程文件重名各有具名诊断断言。
  - AC-02：`case-av-language-parity` 在 `12c94074f` 上三次运行，17 条分派检查均为真实 PASS（0.68–1.04 s/条，逐条对原 oracle 判定）；与基线组级结果按名对账为"新增 17 PASS、消失 0、其余逐名相同"（表 D）。
  - 受影响回归：`auto-test-case` 161/161、`ace-av` 1965/1965、`case-a2py-language-parity` 38 PASS（A2PY 选择与基线相同，未选 993 条 NOT_RUN 属目标未选）。`ace-abi` 352 ok / 28 failed、`ace-adapters` 118 ok / 1 failed、`corpus` 组未能进入执行：三项均经**基线实证**为存量（D-1109-ABI-C-RUNTIME-PIN 同族；`corpus` 的输入发现自身 panic），非本计划引入，分列于表 E。
  - 遗留的统一回归门（冻结提交上的受影响模块并集）已由本阶段执行，复审/merge 可复用 `12c94074f` 上身份未变的证据。

- 2026-11-29，`stage: review | review_scope: final | reviewer_identity: 独立上下文复审代理（与实现会话分离的通用子代理；非不同模型）| plan_id: PLAN-1148 | plan_revision: 1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1148/auto-lang | branch: plan-1148-dev | reviewed_commit: 7f7a9900a（首轮 4f42510cf，修复增量 4f42510cf..7f7a9900a）| base_commit: c646dbf6c | dependency_revisions: 无跨仓依赖 | spec_inputs: docs/specs/auto-test-case/document-cases.md、feature-organized-corpus.md（随 7f7a9900a 冻结）| acceptance_results: AC-01 pass、AC-02 pass、AC-03 pass | pending_closeout_gates: merge 在 rebase 后的交付提交上重跑受影响固定组并集；归档、债务关闭、清理 | findings: R1–R4（均 MINOR，已修）、R5 备注 | next: merge`。
  - 复审代理**自行重跑**（非沿用执行者日志）：`auto-test-case` `import_module` 4/4（0.01 s）、`auto-lang-core` `plan1148` 1/1（0.00 s）、`ace-av` `import_fixture_1148` 6/6（1.58 s）、`ace-abi` `py_binop_1137` 8/8（2.28 s）；无新增用例超过 10 s。
  - 复审代理**独立复算**四次组级运行（`run-7xn2pzdi` 基线 598/178/1/1；`run-e1yewdtx`、`run-pri7845f` 614/161/1/2；`run-3jb2wjg2` 615/161/1/1），逐链路确认声明→解码→合同→准入→身份→请求→worker→`sys.path` 每一跳的 `文件:行`；在真实运行目录核得物化文件 `pyops_1137.py` 的 SHA-256 `f66e2d2c…73cfaf` 与作者文件一致；另在仓外构建泄漏探针，实测同进程内用例自行插入的 `sys.path[0]` 标记不会延续到下一请求、声明运行后的未声明导入得到 `python.1`。
  - 发现与处置：**R1（MINOR，健康）** `ir.rs`、`py_binop_1137.rs` 改动 hunk 的 rustfmt 漂移 → 已格式化（复审确认纯换行、断言语义不变）。**R2（MINOR，AC-01 可追溯）** `probe-receipt.json` 未记录夹具 → 已加 `import_module { path, sha256 }`（仅声明时写入，其余用例收据逐字节不变；实跑 `both-refuse`：收据、作者文件、物化文件三方 SHA-256 同为 `f66e2d2c…`）。**R3（MINOR，措辞）** "未绑定 provider 是具名错误"仅对 AV 运行器成立，avm/a2r/a2py/gen1 不消费声明但夹具仍进入源码身份 → SD-01 已收窄并新增"适用面"条。**R4（MINOR，归档期）** 语料规范指向计划的链接改用 `archive/` 路径（与相邻 1136/1137 链接同约定，随本次归档生效）。**R5（备注）** "跨链预置无效"基于 T-01 观测与复审探针，无永久测试钉住——由 `plan1148_fixture_scope_ends_with_the_run` 间接覆盖，不要求改动。
  - 未检查项（复审自述）：`ace-abi`/`ace-adapters`/`corpus`/`case-a2py-language-parity` 全组未由复审重跑（沿用执行者日志并独立复算了 `case-av-language-parity`）；Linux/WSL 腿按裁定排除；`FreeLibrary` 是否真正卸载闭包未直接观测（只观测到 `sys.path` 状态不跨链存活、bridge 从不 `Py_Finalize`）；非 ASCII/8.3 路径的字面量插入只做了阅读核对。
  - 健康检查：`cargo check -p auto-test-case -p auto-lang-core --all-targets`、`cargo check -p ace-av --all-targets` 均退出 0，无 warning 指向本计划改动的行；非测试 diff 无新增 `eprintln!`/`dbg!`/`println!`/`TODO`。
  - 遗漏/延后/Workaround 扫描：无未批准的延后或规避式补丁；范围外发现记为债务候选（见 §11 表 E），merge 时登记。

- 2026-11-29，`PLAN-1148:r1`，`stage: merge | outcome: pass | delivery_commit: 36c9a350433d29e86a959eb95f41387f2b5904b3 | archive: docs/plans/archive/1148-av-corpus-python-fixtures.md`。

## 10. 待澄清事项

T-01 先核定现有文件声明可否承载 Python 夹具，以及选用的导入方式能否保持原源码身份。若两者的现有接缝不足，按 V-01/02 的正反例选择最小扩展。

- 2026-11-29 核定：现有 `### Auto` 属性表可承载（新增可选键 `import-module`，最小扩展）；源码身份保持——`files[..].sha256` 不变，夹具只追加进组合身份。无待决事项。

## 11. 验证记录（2026-11-29，Windows x64，worktree `D:/autostack/.wt/lang-1148/auto-lang`）

材料目录 `D:/autostack/plan-artifacts/plan-1148/`（merge 时整目录删除；本节为唯一留存）。原始日志：`v03.log`、`union-run.log`、`t03-group{,2}.log`、`replay*/`、`corpus.log`。

### 表 A — 新增 worker 级测试（`ace-av` `conformance` 的 `import_fixture_1148`，同进程共享一个嵌入解释器）

| 用例 | 验证的行为 | 实测 |
| --- | --- | --- |
| `plan1148_declared_fixture_is_imported` | V-01 成功例：声明后 `use.py` 能导入并读到夹具值 | ok 0.43 s |
| `plan1148_undeclared_fixture_is_not_importable` | V-01 反例：同一源码无声明 → `python.1` ModuleNotFoundError（夹具非环境固有） | ok 0.30 s |
| `plan1148_declared_directory_leads_the_search_path` | 运行中 `sys.path[0]` 恰为声明目录，且比无声明恰多 1 条 | ok 0.56 s |
| `plan1148_fixture_scope_ends_with_the_run` | V-02：声明运行之后，同解释器下一请求回到不可导入；再声明再成功，两轮无累积 | ok 0.87 s |
| `plan1148_declared_run_reports_its_own_error` | V-01 运行错误例：带夹具的用例自身未捕获 `ValueError` 保持 `python.5` 与提交源码内的 span；失败运行同样释放夹具 | ok 0.46 s |
| `plan1148_missing_or_invalid_fixture_is_a_named_error` | 目录缺失 / 相对目录 / 无 foreign provider 三种具名错误 | ok 0.13 s |

### 表 B — 新增父端测试

| 用例 | 验证的行为 | 实测 |
| --- | --- | --- |
| `auto-test-case` `ir::tests::import_module_decode_rejects_an_escaping_path` | 合法路径通过；`..`、绝对、盘符、反斜杠在解码处定位拒绝 | 4 条合计 0.02 s |
| `…import_module_is_read_hashed_and_joins_the_source_identity` | V-02：字节即所读、sha256 正确、进入 `source_sha256`；改一字节身份即变；无夹具用例身份不变 | 同上 |
| `…import_module_missing_is_a_named_preparation_error` | 缺件为 `path: "import_module"` 的具名错误且消息点名缺失文件 | 同上 |
| `…import_module_cannot_collide_with_a_project_file` | 与工程文件虚拟路径重名被拒 | 同上 |
| `auto-lang-core` `ac_av::import_fixture_tests::plan1148_fixture_is_materialized_from_the_admitted_bytes` | worker 搜索路径目录里的文件恰为准入字节，保留模块文件名 | ok 0.00 s |

### 表 C — 受影响固定组并集（`12c94074f`；`cargo t` 一次调度 7 组）

| 组 | 结果 | 说明 |
| --- | --- | --- |
| `auto-test-case` | PASS 161/161 | 3.8 s |
| `ace-av` | PASS 1965/1965 | 62.0 s；含表 A 6 条 |
| `case-a2py-language-parity` | PASS（38 PASS，993 NOT_RUN=目标未选） | 49.1 s；`python-reflected-arithmetic` 的 2 条 A2PY 检查沿用原条件 |
| `ace-abi` | 352 ok / **28 failed** | 存量：全部 `source_foreign::*`，`foreign.authority.runtime-or-emitter` / 认证 C 运行时摘要钉 `bd260a…` ≠ 现值 `0a4f68…`。基线对照：把我触及的 4 个 ACE 文件还原为基线版本后，`source_foreign_runtime_policy_pin_matches_current_sdk_material` 与 `source_foreign_name_changes_keep_nonreader_slots` 同样 FAILED（同值）。已登记 D-1109-ABI-C-RUNTIME-PIN 族。`py_binop_1137` 8 条全 ok |
| `ace-adapters` | 118 ok / **1 failed** | 存量：`source_parent_oracle_failure_rejudges_the_same_compiler_root_without_caching_pass` 报同一 `foreign.authority.runtime-or-emitter`（D-1109 同族） |
| `corpus` | **未执行** | 组的只读输入发现步骤自身失败：`tests::vm_file_tests::inventory_vm_cache_read_only` panic `vm entry 17_cffi/001_strlen: canonical VM case legacy.17_cffi.001_strlen.strlen is absent`。基线提交 `c646dbf6c` 上同一 panic |
| `case-av-language-parity` | FAIL（存量 2 条） | 见表 D；本计划目标 19/19 PASS |

并集耗时：准备（冷编译）11m37s，运行 5m20s。

### 表 D — `case-av-language-parity` 前后对账（同一 suite `78c26d5e…`）

| 运行 | PASS | SKIP | FAIL | ERROR | 反射算术 AV |
| --- | --- | --- | --- | --- | --- |
| 基线提交 `c646dbf6c` 整树 | 598 | 178 | 1 | 1 | 2 PASS + 17 SKIP |
| 计划提交 `12c94074f` 第 1 次 | 614 | 161 | 1 | 2 | 19 PASS |
| 计划提交 `12c94074f` 第 2 次（并集内） | 614 | 161 | 1 | 2 | 19 PASS |
| 计划提交 `12c94074f` 第 3 次 | **615** | **161** | 1 | 1 | **19 PASS** |

- 17 条分派检查在计划提交的三次运行中逐条 `PASS`，明细均为 `ac-av/language-source-run-v1: run step judged (…; channel value/-); receipt probe-receipt.json`，耗时 677–1041 ms；4 条未捕获例为 `outcome diag` 并由 `error-kind`/`error-span`/`stdout` oracle 判定。两条 torch 2.3 s PASS。SKIP 178→161 恰为 −17，NOT_RUN 253 不变。
- 两次基线运行的非 PASS 项与计划提交第 3 次**逐名相同**：`legacy.cookbook.asynchronous.002_timeout`（FAIL，`diag verify.type-mismatch`，期望 success）与 `py.float-args.1129.torch-lr-computed`（ERROR，`av.resource.execution-wall: console preparation exceeded wall budget`）。计划提交第 1、2 次多出的 `py.slicing.1127.numpy-torch` ERROR 属同一墙钟预算族：单条重放 PASS，基线二进制单条 3/3 PASS 但其中一次耗时 40.7 s。
- 归因：`002_timeout` 为存量红（基线组级 + 基线单条重放同值，另在仅还原我触及的 ACE 文件后同样 FAIL）；torch 两条为已登记的 D-1129-04（AV 普通语言入口墙钟预算含第三方包导入）——基线二进制对 `torch-lr-computed` 单条重放累计 4/6 次 ERROR，基线组级 1 次、计划提交组级 3 次 ERROR，非本计划引入。这些用例都不声明夹具，不经过本计划新增的代码路径。

### 表 E — 环境与未执行分列

- 未执行：`corpus` 组（存量发现 panic，见表 C）；Linux/WSL 腿按 2026-11-14 裁定不在 Windows 环境运行。
- 环境归因（重放/基线对照后判定，不充 PASS）：表 D 的 `002_timeout`、`torch-lr-computed`、`numpy-torch`。
- 存量红（非本计划引入，merge 时作为债务候选核对/补登）：`legacy.cookbook.asynchronous.002_timeout` 的 AV 检查；`ace-adapters` 的 1 条 D-1109 同族失败；`corpus` 组输入发现 panic（`17_cffi/001_strlen`）。D-1109-ABI-C-RUNTIME-PIN 与 D-1129-04 已在债务簿。

### 覆盖边界

- "外部路径同名模块不能替代声明文件"以 `sys.path[0] == 声明目录` 钉住前置插入这一事实；未能在同进程内布置一个环境固有的同名模块做端到端替代反例（需向宿主解释器自有目录写入文件）。
- 组级结果含两条存量非 PASS，故 `cargo t case-av-language-parity` 的组横幅在本提交与基线上同为 FAIL；本计划的验收口径是与基线逐名对账（表 D），而非组横幅。

## 12. 落地与收尾记录（2026-11-29）

### `prepared`

- 复审基线 `7f7a9900a`（基面 `c646dbf6c`）；规范增量 SD-01/SD-02 随该提交冻结。
- master 在门运行期间前移两次（`c646dbf6c → ac276d846 → 4bb56b609`，均为 PLAN-1162/1097 的落地与簿记），故在 worktree 内两次 `git rebase master`，补丁逐一等价（`git range-diff` 全为 `=`）：

| 原提交 | rebase 后 | 说明 |
| --- | --- | --- |
| `12c94074f` | `78ee4440f` → `c04cd6f3b` | 实现 |
| `4f42510cf` | `83542083d` → `7745f42bd` | 规范实测证据 |
| `7f7a9900a` | `b01e3cd27` → `36c9a3504` | 复审跟进；**交付提交** |

### `landed`

- `git merge --ff-only plan-1148-dev`：master tip `4bb56b609 → 36c9a3504`，无 merge commit，线性历史；与主检出上他会话的在途文档改动（`docs/design/**`、`docs/plans/1144-*`）无文件重叠。

### merge 门（冻结的受影响固定组并集）

| 组 | 运行于 | 结果 | 说明 |
| --- | --- | --- | --- |
| `auto-test-case` | `b01e3cd27` | PASS 161/161 | 4.5 s |
| `ace-av` | `b01e3cd27` | PASS 1965/1965 | 67.1 s；含 6 条夹具测试 |
| `case-a2py-language-parity` | `b01e3cd27` | PASS（38 PASS / 993 NOT_RUN 目标未选） | 51.4 s |
| `case-av-language-parity` | `b01e3cd27`（安静机器上重放） | PASS 615 / SKIP 161 / FAIL 1 / ERROR 1 | 1m30s；反射算术 19/19 PASS（17 条分派 853–1187 ms，2 条 torch 2064/2237 ms）；非 PASS 两项与基线逐名相同 |
| `ace-abi` | `36c9a3504` | 352 ok / 28 failed | 53.4 s；`py_binop_1137` 8/8 ok；28 条失败集合与此前并集运行逐名相同（D-1109 族） |
| `ace-adapters` | `b01e3cd27` | 118 ok / 1 failed | 失败集合与此前逐名相同（D-1109 同族） |
| `corpus` | — | 未执行 | 组的只读输入发现自身 panic（存量，见表 C） |

- `b01e3cd27` 上的证据对 `36c9a3504` 仍然有效：两提交之间的树差异恰为 master 自 `ac276d846` 起的增量（`experimental/ace/crates/native/**` 与 `docs/**`），`auto-test-case`、`auto-lang-core`、`auto-lang`、`ace-av` 的源码及其依赖未变（`ace-av` 不依赖 `ace-native`）；仅 `ace-abi` 依赖 `ace-native`，故在 `36c9a3504` 上重跑。`ace-adapters` 属根 workspace，不受影响，沿用 `b01e3cd27` 的结果。
- 并集首次运行（`run-01zm9uqj`，准备 7m59s、运行 5m50s）时机器上有他会话在编译：`case-av-language-parity` 的 8 条 torch 用例同时以 `av.resource.execution-wall: foreign call exceeded wall budget` 出错（已登记的 D-1129-04）；等机器安静后重放即回到上表结果。两次运行中 17 条分派检查均为 PASS。负载下的那次运行不充 PASS，如实记为环境归因。
- 耗时：并集准备 7m59s、运行 5m50s；`case-av-language-parity` 重放 1m30s；`ace-abi` 准备+运行约 1m。等待他会话构建安静累计约 3 分钟。

### `canonical_verified`

| 规范源（master `36c9a3504`） | SHA-256 |
| --- | --- |
| `docs/specs/auto-test-case/document-cases.md` | `13caa5ad16195afe37ccfb0e3ad6d1c84bdf6b7907df8374590fcb6fd825af22` |
| `docs/specs/auto-test-case/feature-organized-corpus.md` | `68b5e8eb8338d58f2e9f6e7d02a013293185827884d6afeb37d9776e0485ed43` |

- 与 worktree 中复审过的版本逐字节相同；`supersedes_spec_components` 即上述两份，`new_spec_components` 为空（未新建规范文档，知识落在既有两份文档中），`touched_goals: [GOAL-016]`。语料规范指向本计划的链接已按归档路径书写，随本次归档生效。未写任何 specs.json / 索引。

### `archived`

- `completion_kind: delivered`；`git mv docs/plans/1148-av-corpus-python-fixtures.md docs/plans/archive/`，`status: archived`，任务 T-01…T-05 共 5 项全部勾选（`current_step: 5 / total_steps: 5`）；相对链接已按归档目录修正（`../../specs/`、`../../../crates/`、`../KNOWN-DEBT-AND-RISKS.md`、`1137-…`）。
- 债务：D-1137-01 关闭（关闭收据见该条）；新增 D-1148-01、D-1148-02 两条存量观察，D-1109 条补记 `ace-adapters` 同族 1 条。
### `cleaned`

- 移除前复核：worktree 干净（`git status` 空）、`plan-1148-dev` 的全部提交已是 master 祖先；`pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 对 `.wt/lang-1148/auto-lang` 与兄弟 `.wt/lang-1148/auto-down` 均报 clean（移除前即时重跑）。
- 已移除：worktree `D:/autostack/.wt/lang-1148/auto-lang`（约 43 s；两套 cargo `target` 树随之删除，不回收）、分支 `plan-1148-dev`、建组时自动补的 auto-down detached 兄弟检出（经 auto-down 仓 `git worktree remove`，位于其 master 提交 `456c86a`、本计划未改 auto-down）、空组目录 `.wt/lang-1148`。
- 路径对账：本计划命令/日志实际用到的输出目录逐一核对——① `D:/autostack/plan-artifacts/plan-1148/`（约 16 MB：探针、日志、复跑报告、复审代理草稿）证据已折叠进 §11/§12，整目录删除；② worktree 内 `target/`、`experimental/ace/target/`（含已备 provider 闭包）随 worktree 删除；③ 用例运行器的系统临时目录 `tmcase-*` 由其自身清理（残留 0）；④ 本会话早期失败测试轮次遗留在系统临时目录的 7 个 `plan1148-*`（夹具目录与一份文件清单，按命名与 pid 确认为本会话产物）已删除。未发现其他盘符或散落的 `plan1148-*` 目录。保留件：无（无具名未解决问题持有）。登记表 `.retention/policy.json` 已刷新。
- 归档后任务计数：T-01…T-05 共 5/5，`current_step: 5 / total_steps: 5`，`status: archived`。
- 批量回归到期检查：计划号 1148 非 10 的倍数，也未达成具名里程碑，本计划不触发 `cargo t all`。
- 部署观察：本计划只改测试基础设施与语料，不涉及面向生产的二进制或 Web bundle，无过期部署物。
