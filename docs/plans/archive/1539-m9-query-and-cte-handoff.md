---
plan_id: PLAN-1539
status: archived
feature_name: m9-query-and-cte-handoff
author: [Codex]
created_at: 2026-12-30
updated_at: 2027-01-01
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1537, PLAN-1538]
supersedes_spec_components: [docs/specs/auto-ac/aac-instantiation-and-cte.md, docs/specs/auto-ac/aac-incremental-driver.md, docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver, auto-ac/aac-service-boundary]
current_step: 8
total_steps: 8
---

# [PLAN-1539] M9 · 受检实例的签名查询、求值准入与首批联合复验

## 0. 变更摘要

r1 立项。已有真实 Rust 查询与执行授权，也有 Auto 编译和 AAV 执行。本案将 1538 的受检事实交给两个内部读者，接入实际求值路径，在含 1537 的候选上联合复验 1533～1539。交 M10 已证范围和平台复验输入。尚未执行。

## 1. 目标

证明只读签名能够独立回答，实际求值必须同时具备受检依赖和本次许可。编辑、重开、撤权和失败之后，再次读取仍与独立冷建一致。仅交 M9 首批，不签收整个里程碑，不扩展反射语法、冻结值种类、生成能力或公开 SDK 协议。

## 2. 架构方案

按 [Design 86 §2.1～3](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product) 与 [Design 42 §8.1](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)，由 Auto 内部查询实际读取实例事实。宿主依 1478 授权，经已核的 SDK 将受检闭包交给严格模式的 AAV。分开观测查询、命中、执行与发布。

## 3. 技术栈

Spark Linux ARM64，AAC、Auto AAV、显式 AACE CLI、中立宿主许可与本案私有缓存。Rust 服务和原生、AA2R 为相应对照。拟新增 `tests/m9/product/1539/`，只组织输入、反控与外部核验。

## 4. 需求分析与背景调查

[规范总览](../specs/overview.md) · [首批产品进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product) · [共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)。基线 `v0.6-M8.5`（`8fa5460e5f`），签收后复验记录 `f1279a9a8f`。

| 已有路径 | 已能使用及本案要核的边界 |
|---|---|
| [1313 实例页](../../crates/source-query/src/generic_query.rs) 和 [1477 查询服务](../../crates/source-query/src/service.rs) | Rust `query_fn_instance`、S1313 及 `QueryServiceResponse` 已支持版本、读取与恢复观测。只读响应要求 `grants_execution_permit=false`、`ct_executed=false`。 |
| [1478 真实调用](../../crates/source-cte/src/product.rs)、[服务授权](../specs/auto-ac/aac-service-boundary.md#plan-1478-service-execution-authority) | Rust 已有 `compile_scalar_ct_with_query_facts`、`prepare_auto_ct_with_query_facts`、`CtService::admit_query_response` 和 `CtCounters`。`CtQueryFacts::dependency_axis` 按成员名匹配，缺全部匹配时仍拼接 owner 键。不能据此认定 Auto 实例及传递依赖齐备。 |
| [AAC 驱动](../../tests/aac-syntax/semantic_driver.at)、[静态投影](../specs/auto-ac/aac-instantiation-and-cte.md) | `AAC1048_META`、`AAC1048_CT` 在检查前返回。`ct_read_tokens` 只收常量名，`ct_expand.at` 的字段查询基于 AST。`mir` 自动展开模板的路径未同样覆盖 `ct-mir`。 |
| [1514](../reports/plan-1514.md) 与 [验证程序](../../scripts/m8_b4_safety_amp_verify.py) | `run_sdk_aac` 用 `mir` 输出 ABC，`run_sdk_aav_cte` 真正执行。静态 check、AAV 执行和脚本重读 `entry.json` 三者分列。现成三例可作执行器对照，未测 1538 的消费和编译器命中。 |

签收后预研专树的**代码 → 复审**为 [1527](1527-m9-spark-constraint-prototype.md) `3b8c7c3649 → f184a29439`、[1528](1528-m9-spark-instance-edits.md) `ad2ea38388 → 2d58ec9aa8`、[1529](1529-m9-spark-borrow-boundaries.md) `c65faf209c → 763ed5ec93`、[1530 §9](1530-m9-spark-fact-handoff.md#9-复审记录) `6db5486f87 → caa1ebeacd`。从 Git 核 `tests/m9/facts/{sources,queries}.json` 所指输入，取六版语料和冷暖反例。模型给出 42、43、42，旧 AAC 的 18 项求值均缺证，旧 AAV 在 1364 第 19 步中止。禁止沿用人工纯度、借用、脚本缓存或旧 SDK 作为产品结果。

待 [1537](archive/1537-m9-aav-borrowed-task-execution.md) 的纯 Auto 等待执行与 [1538](archive/1538-m9-checked-instance-facts.md) 的实际事实落到同一已核主线。只改语言仓，不动预研树、签收包、五份手写语法、RACE 默认和双轨策略。

## 5. 详细设计

1. **两个实际读者。** 在 `aac/semantics/meta/meta.at` 接受检签名查询，按本次调用、已决声明、有序代换、可见性和签名版本读取。不得为只读查询请求执行许可。在 `aac/semantics/cte/cte.at` 增加求值准入，另核约束、体、传递依赖、效果、借用、目标、预期类型和预算。通过 `semantic_driver.at` 的受检路径消费 1538 结果。泛型求值与普通 `mir` 使用同一实例选择，错误工程不得交付新求值载荷。
2. **执行边界。** 在 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 的显式 Auto 路径复用 `run_aac_compile` 和 SDK 校验，给编译器内部请求接入宿主派发。经 `crates/auto-host-runtime/src/service_authority.rs::HostAuthorityRegistry` 核 `CompileTimeEval`、绑定快照和本次代次。派发前 `consume`，命中返回和发布前复核当前授权。仅把对应的受检 ABC 交 `aav/host/cte_exec.at::run_cte_eval`，核实际工具、入口、结果标签和载荷归属。许可不进缓存。普通 check、run 和默认 RACE 不得隐式求值或回退。沿用标量结果，记录参数在受检的无参入口内构造，禁止脚本代算或手造返回常量。
3. **失效和恢复。** 复用 `aac/driver/query.at` 正负依赖与 `aac/store/store.at` 准入、发布守卫。按实际读取核声明、带类型参数和值、闭包依赖、前端、目标和执行器身份。分开签名与值的复用。按当前源重新绑定位置、可见性、预期类型及权限。缺项、重复、错代、错目标、耗尽或取消不得命中或污染良品。发布失败在下次真实读取中验证保旧，修复后重算并再重开确认可用。
4. **联合复验。** 在本案冻结提交核 1533～1538 的实际合入身份，统一制备并执行 §6。分别给 M10 交已证读集、拒绝阶段、依赖和重放方法，给 M9-W/A 交同源输入、工具与目标摘要、预期、适用排除和恢复步骤。平台实跑由各站负责。首批进度与 Design 86 另按实测更新。

### 规范增量

| delta_id | 操作 | 目标 | 变化和理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md) | 在静态投影和现有 CT 编排外，明确实际受检签名与求值各需的事实 | AC-01、02 |
| SD-02 | modify | [docs/specs/auto-ac/aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) | 把正负依赖和恢复守卫用于实例读集，区分值和位置，防止过期复用 | AC-03 |
| SD-03 | modify | [docs/specs/auto-ac/aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md) | 记录 1478 许可在 Auto 求值派发、命中与发布处的实际核验，避免只读事实自授 | AC-02、03 |

## 6. 测试设计

### 预先整理的消费与故障输入

复用 [1538 的六版源文及位置表](archive/1538-m9-checked-instance-facts.md#edit-inputs)，从 `6db5486f87:tests/m9/facts/{queries.json,test_facts.py}` 核读集与反例。只取输入和独立预期，禁止复用其许可、缓存命中或模拟事实。对六版各比连续编辑、全新进程重开、独立冷建，共 18 组。每组分别记三处调用的签名、值或拒绝、实际求解/执行/命中/发布增量。冷建给出同源参照，复用证据取真实热路径。

| 入口 | 正常输入与单项变更 | 观察点 |
|---|---|---|
| V-01 签名与求值 | base 第二处 `Beta,Alpha`。分别删除签名、体、`Beta.first`、`Alpha.second`，或隐藏调用 | 缺签名或不可见时两者拒绝。仅缺体或值依赖时已决签名可读，求值拒绝，零派发 |
| V-02 冷暖页 | 以 43 和整数 0 为操作数。分别以 `false`、`0.0` 替换 0，以 `true`、`1.0` 替换整数预算 1，以 `478.0` 替换起点 478 | 分别在实际读入的类型边界拒绝，不能沿用旧值。原页保持可读，恢复后再与冷建比较 |
| V-03 权限 | 同一快照，依次在派发前、执行后发布前、缓存命中返回前撤权，每例重置许可 | 前者零派发，第二例保留执行计数但零新发布，命中时不得返值。对照正常许可下的真实执行 |
| V-04 编辑 | shift 重绑位置，body 保签名重算值，signature 重读签名，missing 拒绝后 restore | 比较各版本实际读集。位置变化不能复用旧跨度。命中时新增执行为零。拒绝时无新成功页，重开后恢复可用 |

T-01 对照 [project_tail](../../tests/aac-syntax/semantic_driver.at#L1677) 的 `mir` 模板自动展开与 `ct-mir` 显式实例路径。核入口、选定定义、实参、受检源码和 ABC 的实际关联。[run_instance_ct_case](../../tests/aac-syntax/src/native.rs#L537) 在此基面受 Windows 和特性条件限制。Spark 直接核本案实际入口。

V-03 的 [AR01 输出](../../aav/host/cte_exec.at#L35) 固定写外调零，[纯 Auto AAV 普通路径](../../aav/core/exec.at#L1731) 对这些外调也会陷阱。须在实际派发位置核计数，先用可派发的运行时正控校准，再验 strict 拒绝。V-05 的 460 另核原项目、受检模块、源摘要和 CLI 收据，再交 1537 验同件执行。ABC 准入时由[调用方提供 owner](../../crates/av-core/src/abc_verify.rs#L355)，仅比字节无法证明模块归属。

V-06 按[平台交接单](../guides/m35-spark-execution.md#L567)准备同版输入、目标、命令、拒绝位置及回退。M9-W 核 Windows x64 服务与 FFI，M9-A 核 Aunix x64 ELF、SysV ABI 和目标条件选择。保留 460 原生与 A2R 已知限制。两端可并行，待实测后分别回填。

### 候选验证

以下均待执行。按共同门禁制备本案工具、运行库、双模式 Gen1、三代证据与 SDK。T-01～05 拟增 `replay.py`，以同版工具驱动产品接口及各案 §6 实际入口。测试不隐式构建。新自动用例及其包装含子进程、清理各 ≤10 秒，制备与显式集成另列。

```bash
cargo build --offline --locked -p ace-aac-syntax-conformance --example m9_1536_abc
python3 -B tests/m9/product/1539/replay.py --admit "$CARGO_TARGET_DIR/debug/examples/m9_1536_abc" --cli "$CLI" --sdk "$SDK" --out "$P/handoff"
export M7_AAV_BIN="$SDK/bin/aav" M7_AA2R_BIN="$SDK/bin/aa2r"
cargo t ace-aac-syntax ace-aac-frontend ace-aac-gen1 ace-aac-incremental ace-semantics ace-comptime ace-aac-bridge ace-av ace-spark-av ace-facade ace-adapters
cargo test --offline --locked -p ace-aac-bridge --test m5_spark_ct_entry -- --test-threads=1
cargo test --offline --locked -p auto-host-runtime --lib service_authority
python3 -B scripts/m8_b4_safety_amp_verify.py --run --replay-only --sdk "$SDK" --cli "$CLI" --out "$P/b4"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

T-05 从 1536 的 `replay.py --admit` 实际输出取 460 的受检 `s.abc`，核摘要后传入 1537 的 `replay.py --abc`。按 §6 固定组实核 `ace-aac-gen1` 中 `m7_c1_three_gen_certification` 四项和本案 `M7_C1_DIR`，不以仅构建 Gen1 代替三代验收。

按[三路恢复指南](../guides/m8-three-path-recovery.md)从已验前代、AA2R 离线种子、冻结兼容 RACE 各自恢复。全部输入变量在 T-01 对应本案绝对路径及来源摘要，不用脚本默认的历史材料目录，不跳过 Gen3。

```bash
python3 -B scripts/m8_c1_three_path_recovery.py --run --out "$P/recovery" --previous-ace "$PREV" --seed-snapshot "$SEED" --bridge "$BRIDGE" --lld "$ACE_LINUX_ELF_LINKER" --runtime-release-lib "$RUNTIME_RELEASE" --runtime-dev-dir "$RUNTIME_DEV" --prepare-aav "$PREP_AAV" --prepare-aa2r "$PREP_AA2R" --cli "$CLI" --template-s-project "$S_PROJECT" --template-boot-project "$BOOT_PROJECT" --auto-parser-root "$AUTO_PARSER_DIR"
python3 -B scripts/m8_c1_three_path_recovery.py --validate-receipt "$P/recovery/three-path-recovery.json"
python3 -B scripts/m8_isolation_audit.py --validate-recovery "$P/recovery/three-path-recovery.json"
```

| 用例 | 实际路径和判据 | 验收 |
|---|---|---|
| V-01 | [1364](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043) 两个实例、三处调用交两个读者。核实际读取项、来源及绑定。只查签名无执行，删体或缺效果时已决签名仍可读，求值阻止。隐藏、错模块、缺签名或伪造调用位置不得回答 | AC-01 |
| V-02 | 在真实求值入口核三处分别为 42、43、42，另测同类型不同值。原文 main 的单个返回值 42 仅作汇总对照。删一项被调依赖、重复 owner、错目标、错预期类型、借用或效果未决、改成间接打印分别拒绝。重放 1530 首审 F-01/02，布尔或浮点冒充整数、缺签名、体或任一实参依赖在冷暖路径均不得错误命中 | AC-01、02 |
| V-03 | §5 新入口先逐项撤权、换代、超预算和取消，再于执行后发布前撤权。前者准入失败时零派发，后者保留实际执行数且零新发布。另以 1514 的 `samp_cte_ok/foreign/fuel_loop` 经 `aav cte-eval "$ABC" - strict`（循环追加 2000）分别得退出 0、`i32:42` 且实际执行，退出 3、`cte.foreign-forbidden`，退出 2、`av.resource.instr-steps`。均零外调、零存活。旧步数 4/11/2001 仅作参照。`emit_ar01` 固定输出外调零，须另核真实派发点或可触发的外调哨兵，并以允许外调的运行时用例校准 | AC-02 |
| V-04 | 1530 的 base、shift、body、signature、missing、restore 逐版比较连续编辑、新进程重开与独立冷建。位置移动复用未读位置的值，重新核新位置和许可。只改体保签名、值为 43/44/43，改签名重新读取。撤掉 Beta 的 First 仅第二处冲突、整体零新发布，恢复得 42/43/42。核正负依赖、实际求解/执行/命中/发布增量，真命中执行增量为零。篡改有效页的关联或阻断提交，拒绝坏件且旧良品可读，修复后再重开验证 | AC-03 |
| V-05 | 同候选重跑各上游 §6 定向入口及反控。1533/34 核参数所有权和 UTF-8 实参位置，1535 核 1086 合法 42、独占冲突和 1338 的 12/20 与两项拒绝。1536 从 [1370](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad#L3153) 原文 460 检查通过并生成 ABC，交 1537 新 AAV 与 CLI，核同件摘要、真实等待/唤醒、42 和零泄漏。470 在 Verify 精确报 `verify.closure-borrow-escape`，定位原文 `size()` 的 `130..136`，零 ABC、零执行、无 `must-not-run`。旧解码错、Resolve 拒绝和零跨度均失败。重跑 1538 事实关联与效果反控 | AC-04 |
| V-06 | 三代 compiler 和 Boot 在 Gen2/Gen3 各自逐字节一致，五模块来源、代际验收及三路恢复同一候选可追溯，重建 SDK 后重放关键通过和拒绝。按原合同核 AAV、原生、AA2R 发射及 Rust 编译执行，区分返回值、stdout 与进程状态。保留 460 原生 `D-1144-01` 和 A2R `a2x.unsupported-op` 边界，不充通过。核 AACE 无 RACE 回退和默认 RACE 不探测 AACE，交 M9-W 服务/FFI 与 M9-A AMD64 实际降层、运行和目标条件复验清单 | AC-04 |

work 和独立 review 按触面核完整组、上游实际命令和显式集成。`ace-comptime` 内 1478 恢复例、单跑的 `m5_spark_ct_entry` 与新 AAV 各自记账。如改到降层或后端，补 `ace-lowering`、`ace-native`、`ace-a2x`、`ace-spark-a2r` 相关完整组。merge 核冻结并集。§9 列实际执行、排除、首败、重放和各段耗时，零选择、缺件、混用候选或未观察消费均不通过。

## 7. 验收标准

- AC-01 · work　V-01/02 两类读取来自 1538 实例，读集最小且可核。拒绝错误关联和缺证，签名无执行权。
- AC-02 · work　V-02/03 新入口有真实许可、结果和拒绝见证。严格执行器独立三例保持原判据。
- AC-03 · work　V-04 实测冷热、撤权、损坏、失效与恢复。下一次实际读取正确且良品未被错误替换。
- AC-04 · work　V-05/06 以同候选交付首批联合复验与 M10、M9-W/A 交件。平台未实跑项逐条保留。
- AC-05 · review　独立复核 V-01～06、全部上游身份、实际派发和发布、首败与排除、遗漏、告警及 SD-01～03。
- AC-06 · merge　核最终候选并集、批次触发、规范与进度，归档并完成守卫清理，不提前改写整期状态。

## 8. 执行步骤

r1 确认且两线独立复审通过并合入后，从已核主线建 `~/autostack/.wt/lang-1539/auto-lang`、`plan-1539-dev`，登记 `P="$HOME/autostack/plan-artifacts/plan-1539"`。各阶段共用专树，主检出仅簿记。

- [x] T-01 work · 接 1537、1538。核 §4 版本与 §6 制备入口、实际消费和失败基线，在拟增 `tests/m9/product/1539/replay.py` 固定 V-01/02/05 输入，AC-01/04。
- [x] T-02 work · 接 T-01。连接 `meta.at`、`cte.at` 与 `semantic_driver.at` 的受检读集，跑 V-01/02，AC-01。
- [x] T-03 work · 接 T-02。经 `m8-aace-cli.rs` 接入宿主授权、受检闭包与 AAV，执行 V-02/03 及 §6 独立对照，AC-02。
- [x] T-04 work · 接 T-03。沿 `query.at`、`store.at` 补依赖、重开与发布控制，跑 V-01～04，AC-01～03。
- [x] T-05 work · 接 T-04。冻结联合候选，以本案新 SDK 执行 §6 固定组、V-01～05、适用三端和上游定向反控，AC-01～04。
- [x] T-06 work · 接 T-05。按共同门禁和 §6 完成 V-06 自举与恢复，重验关键路径，记录平台及 M10 交件，AC-04。
- [x] T-07 review · 接 T-06。独立上下文复审冻结提交，核 §5～7、登记规范影响及复审记录，AC-05。
- [x] T-08 merge · 接 T-07 通过。按共同门禁冻结复验、合回、沉淀 SD-01～03、更新路线、归档清理，AC-06。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1539 r1 · `outcome: pass`（仅计划编制）。用户同意首批产品立项。`next: work` 待用户确认 r1 与上游交付。未建树、未实施、未运行上述测试。

2026-12-31 · r1 验收输入整理。已比对 `6db5486f87` 与 `caa1ebeacd` 的 sources.json、queries.json、test_facts.py 内容一致，计时见 1538 §9。六版三种运行方式、授权和发布时序均待真实候选。仅核对输入，未建实施树、未执行产品验证或计入步骤。用户已确认首批 r1，执行仍待上游交付。

### 2027-01-01 · T-01..T-06 联合候选冻结与全量验证回执（`plan-1539-dev@9331f8ece6`）

`stage: work` · `outcome: pass`（T-01～T-06 冻结，待 T-07 独立复审）。专树 `/home/zpm/autostack/.wt/lang-1539/auto-lang`，`plan-1539-dev@9331f8ece6e87d381ceb19f1c82217a3ab7c04b9`（基于 `master@576e905177`，含已合入归档的 PLAN-1533～1538；同级只读 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`）。

- **实现与边界（14 文件：13 改 1 增）**：`meta.at::query_checked_signature`（只读受检签名，`GRANTS_EXECUTION_PERMIT false, CT_EXECUTED false`）、`cte.at::admit_checked_cte_eval`（受检求值准入、严整型解析与零参入口合成）、`semantic_driver.at`（接入 `checked-meta`/`checked-cte-admit`/`checked-cte-emit`，对齐 `ct-mir` 与 `mir` 模板展开，拆分函数控在 16 MiB 预算内）、`query.at`（分离 `instance_sig_key` 与 `instance_value_key`）、`store.at`（`cte_entry_checksum`/`cte_store_admit`/`cte_publish_guard` 原子保旧，许可不入缓存）、`checked_facts.at`（补齐 NB-03 `consumer.trailing-bytes`）、`aav/core/exec.at` 与 `aav/host/cte_exec.at`（追踪真实 `ext_calls` 替换原固定 `"0"`）、`m8-aace-cli.rs`（显式 `--ace-impl=auto cte-query` 接 `HostAuthorityRegistry` 三点撤权、严整型 JSON 边界、伪许可拒绝、原子发布与严格 AAV 派发，默认 RACE 零探测拒绝）及 `tests/m9/product/1539/replay.py`。边界：`core_hir.at = 524,184 B <= 524,288 B`（未改）、`desugar_source.at = 427,833 B < 429,632 B`（未改）、`aace-module-dependencies` **0 违例**、5 份手写语法与 RACE 默认零回退。
- **冻结产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1539`）**：静态 Gen2 SDK（`$P/gen2-v1/sdk`，`sdk_digest=0e2dbf749f2a…`，manifest `4134fa966c30…`，`aav=b06fa4bbb69d…`，`aa2r=19ff0a8bb7c6…`，`bridge=fa301e15935b…`，`aac=84b0b201b356…`，`auto-parser-auto.elf=594520b7cfa3…`）；Debug SDK（`$P/pair01/sdk`，`sdk_digest=8b0b870f7de8…`，manifest `991ecc426c41…`）；三代 C1（`$P/m7-c1-v1`，`2814.83s`，收据 `719deb6d2ae5…`，**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**，Boot 退出 `1128033384`，CL 821/821 零差 `647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY, 67 AC-SCOPE-PYTHON, 8 other] / 4 FAIL / 0 adapter_error / 69 no_paired`）；三路独立恢复（`$P/recovery/three-path-recovery.json`，`df4b6c3f7edf…`，未跳 Gen3，三路零字节收敛 `sdk_digest=ecf01c817f6a…`、`replay_receipt=77130a408c7a…`，`--validate-receipt` 0 违例，`m8_isolation_audit --validate-recovery` PASS）。
- **联合复验与门禁结果**：
  - `1539/replay.py --self-test` PASS（`0.0002s`）；双 SDK `1539/replay.py`（V-01..V-05 + 1533..1538 全联验）全通过：Gen2 SDK 日常 V-01..V-04 `6.201s <= 10s`（总计 `28.105s`）、Debug SDK 日常 `9.014s <= 10s`（总计 `38.041s`）；1536 真实 460 `s.abc`（794 B，`ecd40164fc30…`，双 SDK 逐字节一致）直入 `1537/replay.py --abc` 返回 `42`、真实 park/wake 与零泄漏，470 原位 `verify/verify.closure-borrow-escape@130..136` 零产物，满足关闭 `D-1529-01` 条件。
  - `m8_b4_safety_amp_verify.py --run --replay-only` 双 SDK 全绿（`stage1_false_accepts=0, stage2_external_calls=0, race=0`）；`m7_c1_three_gen_certification` **4/4**；`m5_spark_ct_entry` **9/9**；`service_authority` PASS；`m7_aav_full_diff` **11/11**；`ace-aac-incremental` **41/41**、`ace-semantics` **310/310**、`ace-aac-bridge` **15/15**、`ace-spark-av` **4/4**、`m4::checked_events` **23/23**、`ace-source-cte` **137/137**（Windows PE 专属项如实分列排除）。
  - V-06 三端对照：`scalar`/`generic_scalar` AAV == Native == AA2R `42`；`1364` AAV == Native `42`（AA2R `unsupported-type` 如实保留）；`460` AAV `42`（Native `D-1144-01` 与 AA2R `a2x.unsupported-op` 如实保留）；默认 RACE 零 AACE 探测。M10 与 M9-W（Windows x64）/ M9-A（Aunix AMD64）交接清单已齐备。停止在冻结态，转 T-07 独立复审。

**2027-01-01 · T-07 第一轮独审 `needs_fix`。** [第一轮独审](../reviews/plan-1539.md#round1)（`plan-1539-dev@81efeef357`）核 `9331f8ece6`：硬边界、三代固定点（4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS）、三路独立恢复、M8-B4、双 SDK `1539` 与 1533～1538 联合复验（含 1536→1537 真实 460 `s.abc` 联验与 470 Verify 拒绝）、`m5_spark_ct_entry` 9/9、`service_authority` 6/6 与 13 项对抗探针全通过，SD-01～03 与 `D-1529-01` 审定方向明确；但检出 2 项阻断缺陷：（1）**F-01** `store.at::{cte_entry_checksum,cte_store_admit,cte_publish_guard}` 与 `query.at::instance_reuse_decision` 为零调用死代码，且 Rust 侧校验和遗漏 `result_int`/`abc_sha256`/`sdk_digest`/`dep_hash`/`body_hash`/`args_hash`/`expected_type`、直接返回未校 `result_int`，致修改缓存 `result_int: 999` 或 `null` + `abc_sha256` 产生伪命中；（2）**F-02** `cte.at::extract_site_wrapper_and_args_hash` 仅收集 `let`/`var` 而静默丢弃前置赋值/字段写（`k = 50` / `b.n = 50` 错算 `43 != 53`），且未对实参构造链运行 1538 效果与依赖分析（致含 `print` 的 `side_arg()` 漏入 AAV `aav_dispatches=1`，及改 `arg_val()` 体后产生过期缓存命中 `43 != 53`）；另附非阻断 NB-01（`m8-aace-cli.rs` 5 处重复 `"aav_dispatches"` 键）与 NB-03（先提交再生成 `recovery` 收据以对齐 `repo_head_commit`）。转原树第 1/3 轮自动修复并全量重建复验后进入第二轮独立复审。

### 2027-01-01 · Round-1 阻断缺陷修复与 v2 联合候选冻结回执（`plan-1539-dev@ef06cd03e0`）

- **冻结提交与修复要点（NB-03 先提交后全量出证）**：在 `plan-1539-dev`（保留一轮评审 `81efeef357`）上先提交冻结 v2 提交 `ef06cd03e0`（6 文件 `+789/-69`，工作树干净），再生成全部最终产物与收据：**F-01** 将 `query.at::instance_reuse_decision` 接入 `cte.at::admit_checked_cte_eval` 与 `semantic_driver.at::run_cte_store_guard`，将 `store.at::{cte_entry_checksum,cte_store_admit,cte_publish_guard}` 经 `AAC1047_HIR=cte-store-guard` 接入 `m8-aace-cli.rs` 每次缓存准入与发布（零死代码），v2 校验和完整覆盖全部 14 字段并在读入端严格核验 `result_int` 与 `(result_tag, result_val)` 及 64 位十六进制 `abc_sha256`；**F-02** `cte.at::cte_check_no_arg_mutation` 对前置赋值/字段写/控制流/遮蔽一律 fail-closed 拒发 `cte.arg-mutation-unsupported`（`aav_dispatches == 0`），`checked_facts.at::analyze_cte_arg_ranges` 在 `checked-cte-admit` 阶段对实参构造链运行 1538 传递效果与依赖闭包分析并将 `arg_dep_hash` 折入 `DEP_HASH`/`VALUE_KEY`（非纯实参构造准入即拒零 AAV 派发，纯辅助函数 `arg_val()` 变更 `40 -> 50` 准确失效重算 `53`）；**NB-01** 清除 5 处重复 `"aav_dispatches"` 键；`tests/m9/product/1539/replay.py` 新增 7 项 F-01/F-02 回归正反控并校对 M9-A 为 Aunix AMD64。边界：`core_hir.at = 524,184 B`（未改）、`desugar_source.at = 427,833 B`（未改）、`aace-module-dependencies` 0 违例。
- **v2 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1539`）**：静态 Gen2 SDK（`$P/gen2-v2/sdk`，`sdk_digest=96788f2f07be…`，manifest `686811852407…`）；Debug SDK（`$P/pair02/sdk`，`sdk_digest=c7f6d1653c0e…`，manifest `ca3dad548e51…`）；三代 C1 v2（`$P/m7-c1-v2`，`2773.47s`，收据 `ab413ccc59be…`，**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**，Boot 退出 `1128033384`，CL 821/821 零差 `647 PASS / 101 named_gap / 4 FAIL / 0 adapter_error / 69 no_paired`）；三路独立恢复 v2（`$P/recovery-v2/three-path-recovery.json`，`ffc02a30c0dc…`，`repo_head_commit == ef06cd03e0`，未跳 Gen3，三路零字节收敛 `all_three_paths_converged_zero_diff: true`，`--validate-receipt` 0 违例、`m8_isolation_audit --validate-recovery` PASS）。
- **v2 全量门禁结果**：`1539/replay.py --self-test` PASS（`0.0002s`）；双 SDK `1539/replay.py`（V-01..V-05 + 7 项新增 F-01/F-02 控 + 1533..1538 全联验）全绿：Gen2 SDK 日常 V-01..V-04 **`5.662s <= 10s`**（总 `25.938s`）、Debug SDK 日常 **`9.116s <= 10s`**（总 `34.672s`），1536→1537 真实 460 `s.abc`（794 B，`ecd40164fc30…`）返回 `42`/park/wake/0 泄漏；M8-B4 `--replay-only` 双 SDK 全绿；`m7_c1_three_gen_certification` **4/4**、`m5_spark_ct_entry` **9/9**、`service_authority` **6/6**、`m8-aace-cli` **6/6**、默认 RACE clean。停止在 v2 冻结态，转第二轮独立复审。

**2027-01-01 · T-07 第二轮独审 `pass`。** [第二轮独审](../../reviews/plan-1539.md#round2)（`plan-1539-dev@1ec6486fc8`）核冻结 v2 候选 `ef06cd03e0`：零阻断缺陷，F-01（`AAC1047_HIR=cte-store-guard` 真实运行 + 46/46 双 SDK 篡改与跨键换件全拒绝）、F-02（46/46 双 SDK 实参变异/非纯构造拒控与纯辅助函数失效/移位热命中全通过）、NB-01（0 重复键）与 NB-03（`repo_head_commit == ef06cd03e0`）全部闭合；双 SDK `1539/replay.py`（Gen2 日常 `5.760s` / Debug `9.658s`）、M8-B4 `--replay-only`、三代固定点 4/4 + 生成器 5/5 零字节差、CL 821/821 零差（647 PASS）、完整三路独立恢复零字节收敛、`m7_c1_three_gen_certification` 4/4、`m5_spark_ct_entry` 9/9、`service_authority` 6/6、`m8-aace-cli` 6/6、V-06 三端对照与默认 RACE 全部通过；定稿 SD-01～SD-03 并批准 T-08 关闭 `D-1529-01`。

### 2027-01-01 · T-08 合入、规范沉淀、关闭 `D-1529-01` 与归档回执（`master@e7dfabd691`）

`stage: merge` · `outcome: pass`。`plan-1539-dev`（4/4 `git range-diff` 全 `=`，`git diff --check` 零告警，`aace-module-dependencies` 0 违例）变基至最新 `master@79ea4cc6ba` 并重建 `m8-aace-cli`（`6583c0b7766f…`）复跑 `service_authority` 6/6、`m8-aace-cli` 6/6 与 Gen2 SDK `1539/replay.py` 全通（日常 `5.603s`，总 `27.155s`）后快进合入 `master@e7dfabd691`。已发布规范增量 SD-01（`aac-instantiation-and-cte.md` §9）、SD-02（`aac-incremental-driver.md` 末节）、SD-03（`aac-service-boundary.md` 末节）、正式报告 [plan-1539.md](../../reports/plan-1539.md)、关闭 `D-1529-01`、更新路线与 Design 86 并归档至 `docs/plans/archive/1539-m9-query-and-cte-handoff.md`（`f9b766a513`）。

- **守卫清理回执（2027-01-01）**：核对 `plan-1539-dev` 为 `master` 祖先且工作树干净后，移除 `/home/zpm/autostack/.wt/lang-1539/{auto-lang,auto-parser,auto-down}`（`auto-lang` 4.407s / `auto-parser` 0.009s / `auto-down` 0.016s，删除分支 `plan-1539-dev`）与 `/home/zpm/autostack/plan-artifacts/plan-1539`（2.667s），共回收 `181,846` 个文件 / `54,661,421,703 B`（约 50.91 GiB，0 符号链接；产物 `86,223` 文件 `6,474,064,560 B` + 工作树 `95,623` 文件 `48,187,357,143 B`），已更新 `plan-artifacts/.retention/policy.json` 状态为 `deleted`（报告 SHA-256 `b0fc053bf04e…`、复审 SHA-256 `c88735b2e4fb…`）。

## 10. 待澄清事项

T-01 由本案执行人核 `ct-mir` 的目标入口、源码输出、实参构造和 ABC 身份是否与普通受检路径相符。若不能关联，T-02 先在驱动共用检查路径补齐并通过 V-01，再接 T-03。若 460 生产和执行不一致，分别由 1536、1537 的职责方定位并在同一新候选重验，联合通过前不交付。
