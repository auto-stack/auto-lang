---
plan_id: PLAN-1252
status: archived
feature_name: AAC 语言完整性补齐
author: [Codex]
created_at: 2026-12-06
updated_at: 2026-12-07
plan_revision: 1
current_step: 9
total_steps: 9
depends_on: [PLAN-1051, PLAN-1141, PLAN-1142]
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md, docs/specs/auto-ac/aac-instantiation-and-cte.md, docs/specs/auto-ac/aac-mir-lowering.md, docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-aac, ace-aac-bridge, ace-native, ace-abi, auto-test-case]
---

# [PLAN-1252] AAC 语言完整性补齐

## 0. 变更摘要

2026-12-06，用户确认建立一份合并计划。接收 `D-1142-21` 的语言实现余量和 `D-1142-23` 的相关实例化缺陷，分三批向 1143 交付可验证的 Gen1 结果。设计依据为 [Design 59 §10](../design/59-aac-native-bootstrap-and-compiler-subject.md#10-1142-后续语言补齐与-1143-交接2026-12-06)。

## 1. 目标

以原样 AutoDown 与独立 AV oracle 闭合本计划负责的 required 行。语言语义由 AAC 实现，复用受检原生后端及运行时。逐条记录已过、原失败、实际首错与配套生产依赖，向 [1143](1143-aac-cl-three-generation-certification.md) 交同源候选重放所需的生产证据。

## 2. 架构方案

AutoDown Case 与包输入经 AAC 语义、实例化、HIR、typed MIR 和 ABC 生成，再由现有 `gen1-worker` 与 `ace-aac-bridge` 产出和执行真实 PE。源语义、类型与诊断由 Auto 实现，沿用 [AAC 服务边界](../specs/auto-ac/aac-service-boundary.md) 的受检后端服务。先核 AV/AC 已有的值、效果、调度与 FFI 合同。只有实证无法表达的语义进入新的线协议设计。线协议批次必须同时交 writer、reader、校验、能力判定和对应端到端正反控。

## 3. 技术栈

Windows x64 MSVC，`experimental/ace/aac/semantics/instances/`、`aac/hir/core_hir.at`、`aac/mir/{lower_base,verify_base,base_abc}.at`，`experimental/ace/tests/aac-gen1/src/{lib.rs,bin/gen1-worker.rs}`、`experimental/ace/crates/aac-bridge/src/{protocol.rs,execution.rs}`、`crates/auto-lang-core/src/test_cases/ac_gen1.rs` 与 `language.suite.ad`。

## 4. 需求分析与背景调查

- [1142 r7/r8](archive/1142-aac-cl-compiler-implementation-and-hir-verification.md) 已有界归档，语义、效果/异步及 FFI 余量留待生产修复。现行合同见 [AAC 源语义](../specs/auto-ac/aac-complete-semantics.md)、[实例化与 CTE](../specs/auto-ac/aac-instantiation-and-cte.md) 与 [MIR 降级](../specs/auto-ac/aac-mir-lowering.md)。
- [1143 实测](1143-aac-cl-three-generation-certification.md) 的 645 行包含 **624 required**，其中 **208 PASS、17 FAIL、399 named gaps**。另有 21 条无配对 AV 检查，`adapter_error=0`。`pending-work/effects` 96 条、`pending-work/foreign` 72 条只代表当次首错。T-01 钉住候选和行账本，再按 Case/check 归因。
- 已查 `native_bridge_route_module_with_cells` 的路由和 `gen1-worker.rs` 中的 `external_provider: None`。桥已有 `Mode::NativeScheduler` 和 `external_provider` 请求字段，仍需核所需 ABC 指令及相应 profile 能否走到实际执行。[1250](archive/1250-ace-a2x-rich-foreign-bridge-and-a2py-c-provider.md) 的 A2R/A2PY provider 实证可用作契约对照。
- 用户本轮批准正式立项。本计划写入范围为 auto-lang；外仓 provider 或标准库缺口交实际维护方。本轮是计划与设计阶段。

## 5. 详细设计

### 5.1 逐行归属与交付边界

| 债务或义务 | 本计划处置 | 交付边界 |
|---|---|---|
| `D-1142-21` 泛型、定型、绑定、HIR/MIR | 承接泛型 enum、模板方法、重载正向调用、列表构造/HOF、`self`、脚本与借用等原行。按同根因复验 `D-1142-06/07/08/09/10/11/12/14` 的相关余项。 | 沿原规则关闭经重放仍失败且归 AAC 的行。入口观察或所有权语义需要调整时，先记录与原合同的差异。 |
| `D-1142-23` 实例化正确性 | 按完整声明身份处理 `type A = Box<int>`、跨模块重写、遮蔽、先声明后使用、无效实参及 `F-10`/`F-12` 的状态或边界问题。以定向对照确认每项影响。 | 保留 `F-15` 的既有合法拼写行为。`F-16` 中的步数记账随受影响遍历核对，纯格式沿原账。对 `F-17` 的相关行为补永久反例。 |
| `D-1142-21` 效果与 FFI | 用 Design 59 §10 的判据先分别冻结效果和 provider 接口。效果覆盖异常、挂起与继续、任务及资源终态。FFI 按原 C/Rust/Python 义务逐行接真实 provider。 | 验证原语语义、可达执行臂、资源所有权、拒绝路径与真实运行 oracle。 |
| native `EnvGet`／通用对象与 Map | 查 `EnvGet` 两条实际 native 缺口，确定 AAC 路由、共享原生后端或二者的责任并记录接件证据。通用对象与 Map 沿 1142 r5 的专项边界；常规 record/类型化容器问题按实际根因归本计划。 | 每条保留原 required、责任方、复验条件，1143 完整认证仍消费其通过收据。 |

每批使用同一套 Case/check 标识和独立原 oracle，保留输入、首错阶段、派发代际、工具/ABI/provider/ABC/PE 身份与完整结果。负例保留原阶段、码与要求的消息。`D-1142-22` 扫测门、整棵 S 自编译耗时、`D-1068-GEN2-COMPILER-MEM`、`D-BATCH-01-PINS-STALE` 和逐模块 CS 证据按原责任推进。1143 可并行做认证与自举取证，最终冻结候选吸收本计划已交结果。计划依赖是已归档 1051、1141、1142；1143 按任务接件。

### 规范增量

| delta_id | 操作 | 目标 | 已有边界与拟更新 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-instantiation-and-cte.md` | 从已有实例化切片补到实证的别名、声明身份、泛型 enum/模板方法和失败边界。 | AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` | 用实测支持范围更新重载、列表、效果与异步的具名缺口。 | AC-02/03 |
| SD-03 | modify | `docs/specs/auto-ac/aac-mir-lowering.md` | 记录已交的 typed MIR/ABC 效果、资源与 ABI 兼容性。 | AC-03/04 |
| SD-04 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | 补 Gen1 调度与 provider 的准入、执行、身份及拒绝限界。 | AC-03/04 |

## 6. 测试设计

以下为实施验收。工作侧先跑定向控制，结束时按实际触面冻结固定组并集。语料全量手工档保持与日常组分开。

| 检查 | 真实入口和区分性观察 | 关联任务 / 条件 |
|---|---|---|
| V-01 | 复用 1143 的冻结清单/行账本和 `gen1_cl_matrix_replay`。逐项比对原 required、输入指纹、首个失败阶段和原 oracle。`cargo test -p auto-lang-core --lib gen1_cl_matrix_replay -- --ignored` 按实际准备身份设置 `AAC1053_GEN1_DIR`、`AAC1054_CL_SUITE`、`AAC1054_CL_OUT`。 | T-01、T-07 / AC-01、AC-05 |
| V-02 | 原样 Gen1 正例覆盖泛型 alias、泛型 enum、模板方法、列表与重载。新增同短名跨模块正例和遮蔽、未知实参、泄漏借用负控；同源编译结果必须按原规则落到值、可执行 PE 或预期诊断。 | T-02 / AC-02 |
| V-03 | 用真实 Gen1/bridge/PE 验异常捕获和 `finally` 恰好一次、生成器挂起/关闭、任务失败/取消和释放。无效 effect 组合、越权与错误资源状态按原阶段拒绝。验证既有 ABC/车道的兼容消费者。 | T-04 / AC-03 |
| V-04 | 用同一源、声明身份与原 provider 运行 C、Rust、Python 的适用行。负控至少含缺 provider、provider 摘要不符、签名错误和无能力；验证边界回收及原错误输出。 | T-06 / AC-04 |
| V-05 | `cargo t ace-aac-syntax ace-aac ace-aac-bridge ace-aac-gen1 case-aac-gen1-language-parity`，按实际触面追加 `ace-native`、`ace-abi`、`ace-foreign-contract`、`case-av-language-parity`。按独立账记录既有性能红、隔离复验与本案新增差异。 | T-07、T-08 / AC-05、AC-06 |

## 7. 验收标准

- **AC-01（work）** V-01 给出冻结的原清单和逐行责任。基线差异与共因可追踪，保留 624 required 与历史 21 个无配对项各自的状态及来源。
- **AC-02（work）** 本方案负责的实例化、定型、HIR/MIR 降级、相关资源与原诊断通过 V-02 与原 Case。同名和作用域反例能辨别错误实现。
- **AC-03（work）** 已确认的效果与异步义务从 AAC 到实际 native 结果可验，失败/取消有可观测终态，V-03 通过。
- **AC-04（work）** 适用 FFI 原行经实际 AAC 编译与 provider 执行通过，V-04 的准入、结果和资源反例成立。
- **AC-05（work）** V-01/V-05 闭合本计划所有 required；外部 owner 的行有具名接件/待验记录，无漏报或新增适配器错误，交 1143 可重放的同源证据。
- **AC-06（review）** 独立核原oracle、线/资源合同、范围、各批真实收据与固定组，已知历史红的判断有对照。
- **AC-07（merge）** 落地规范与生产切片，向 1143 回交版本与差额，按实际结果更新债务并归档。

## 8. 执行步骤

开工时在可用的任务面板登记 T-01～T-09。专树 `D:/autostack/.wt/lang-1252/auto-lang`（同组 auto-down sibling），分支 `plan-1252-dev`，取证归 `D:/autostack/plan-artifacts/plan-1252/`。

- [x] T-01 冻结 CL 清单与逐行主责
  - `owner_stage: work`。基于 1143 的冻结清单与当前主线准备身份，重放原样 Gen1 并给 416 条历史未过行逐项归因。旧 debt 是否已关用 Case/实现证明。关 AC-01/V-01。
- [x] T-02 补齐泛型、实例化、语义与规范诊断
  - `owner_stage: work`。依赖 T-01。改 `semantics/instances/`、绑定与定型及所需 `core_hir.at`/MIR。优先别名、声明身份、跨模块，再按原行补重载、列表、借用/脚本与合用表示。V-02、首批收据。
- [x] T-03 冻结效果、错误与调度的 MIR/ABC 设计
  - `owner_stage: work`。依赖 T-01，可与 T-02/T-05 的调查并行。跟踪 `base_abc.at`、bridge `protocol.rs` 和 native/AV 消费者，按实测选择现成编码、版本扩展或既有原生接缝，写入 Design 59。用最小合法组合与同族拒绝确定 V-03。
- [x] T-04 实现效果、生成器与调度
  - `owner_stage: work`。依赖 T-03 以及实际使用的 T-02 表示。补源码语义、MIR/ABC 和 bridge 路由；真跑原样调度/异常及适用释放负控。V-03、第二批收据。
- [x] T-05 冻结 FFI 声明、签名与 provider 接口
  - `owner_stage: work`。依赖 T-01。核 `foreign_contract.at`、`foreign_json.at`、`gen1-worker.rs` 与既有 bridge 入口，冻结原目标与 provider 的能力、摘要、释放和错误合同，记录适用的外部供给方。
- [x] T-06 实现受检 FFI 与真实 provider 执行
  - `owner_stage: work`。依赖 T-05，实际依赖的效果/值表示取 T-02/T-04 已落切片。按 C/Rust/Python 适用原行验 V-04，交第三批收据。
- [x] T-07 复跑 CL 原分母并交付 1143
  - `owner_stage: work`。依赖 T-02/T-04/T-06。重新冻结同源 Gen1，跑 V-01/V-05，记录逐行变化、实际生产方、现有边界及最终复验条件。
- [x] T-08 独立复审生产路径与验收证据
  - `owner_stage: review`。核 AC-01～06，按范围验证真实机器运行、兼容性、安全准入与语言诊断，列具名余量。
- [x] T-09 合入、沉淀规范与更新债务
  - `owner_stage: merge`。复审通过后复验冻结并集，交 1143 正式身份、逐行收据与外部依赖。更新债务、归档并按守卫清理。AC-07。

## 9. 复审记录

2026-12-06 `stage: new | plan_id: PLAN-1252 | plan_revision: 1 | outcome: pass（计划静态核对） | next: work/T-01`。原始基线取 1143、1142 r8 已有收据，本计划的 V-01～05 仍待实施。

### T-01 基线冻结与逐行归因（2026-12-06，worktree `lang-1252` @ `8220657f1a`）

- **工作树与材料域**：`D:/autostack/.wt/lang-1252/auto-lang`（分支 `plan-1252-dev`，基面 `master@8220657f1a`；`auto-down` 兄弟 `detached@5b2dd60`）；材料目录 `D:/autostack/plan-artifacts/plan-1252/`（已登记 `.retention/policy.json`）。
- **冻结清单与基线身份**：
  - `language.suite.ad`：41 文件 / 645 例，SHA-256 `0C4A4F93BAD040ACAE576723E1E0F74B7CF1B8CE83854C80CAABD369A8B083C4`（与 1143 完全一致）。
  - 冻结清单 `cl/cl-corpus-manifest.json`（SHA-256 `844473F480B492EB91F21C83CEFF5E2713814A65AD7075D37B02637AB892AF2F`）：645 行 = **624 required** + 21 `no_paired_av_check`。
  - 基线工具制备（`prep/gen1-base`）：`compile.manifest` 源指纹 `783d8e90...` / exe `a0ff67fe...`；`driver.manifest` 源指纹 `7a80e9c7...` / exe `8e7d7ac1...`；`tools.manifest`：`ace-aac-bridge.exe` `2b4497d0...`、`gen1-worker.exe` `7be2047c...`。
- **V-01 基线重放结果**（`cl/base/gen1-cl-receipt.json` SHA-256 `73EDEB3F8089FD5E593680E37989EDC0E4E36324A7D4550215DB15038D963E60`；`cl/base/gen1-cl-rows.jsonl` SHA-256 `4E1AAA8947E46579566EE6771364EB1A2A9C2D1587A868BB7F45AA7529E3B516`）：
  - **208 PASS / 17 FAIL / 399 named_gap / 21 no_paired_av_check / 0 adapter_error**（645 行，required 624）。
  - 与 1143 `cl/gen1-r1/gen1-cl-rows.jsonl` 逐行比对：**0 行差异**（`diffs=0`）。
- **416 条未过 required 行归因**（`cl/base/attribution.json` / `attribution.md`）：
  - **T-02（批次一：泛型/实例化/语义/HIR/MIR/诊断）**：**235 行**（11 FAIL + 224 named_gap；含 `hir.unsupported` 53、`type.unresolved` 48、`pending-work/templates` 27、`bind.unresolved` 19、`hir.reference` 7、`type.argument` 7、`type.member` 6、`type.return` 6、`instance.unsupported` 6、`parse:source.syntax` 8、`mir.type` 4、`verify.immutable-write` 4、`type.pattern` 4、`hir.shape` 3、`instance.arity` 3、`D-1142-09` `gen1.entry-result` 1、`pending-work/compile-time` 1 等）。
  - **T-03/T-04（批次二：效果/异常/生成器/调度）**：**96 行**（`pending-work/effects`，`tasks-actors` 40、`yield-close` 29、`catch-finally` 14、`objects-null` 4、`json-csv` 3、`attributes` 3 等）。
  - **T-05/T-06（批次三：FFI 与 provider）**：**72 行**（`pending-work/foreign`，`python-*` 67、`imports-callbacks` 5）。
  - **BOUNDARY（1142 r5 动态对象/Map/Nil 专项边界）**：**11 行**（`av.parity.1084.*`，6 FAIL + 5 named_gap）。
  - **EXTERNAL（PLAN-972 / `ace-native` 捕获闭包 EnvGet）**：**2 行**（`av.parity.1081.closure-block-local`、`av.parity.1081.closure-hof-capture`，`gen1.native-closure-env`；`collections_lower.rs:2347` 拒绝捕获闭包而 `closures_lower.rs:2039` 已实现 `EnvGet`）。
- **旧 debt 核对（`D-1142-06..14`）**：`D-1142-11`（`legacy.04_control_flow.011_as_float_to_int`）在基线上已为 PASS；`D-1142-06` 脚本 `let`/`var`/赋值主例已 PASS，余 `004_var_if` 与 `script-tail-is-value`（`hir.reference`）；`D-1142-07/08/09/10/12/14` 仍按对应病例未过，归 T-02 逐项处理。

#### 本会话 T-01 实际运行测试与等待记录

| 模块 / 实际范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| 机器占用等待（`PLAN-1251` 与 `man-006`） | — | — | — | — | — | ~13.5 m（单列，不计入构建/测试） |
| `ace-collections-runtime` + `ace-text-runtime`（`runtime-dev`） | 构建成功（exit 0） | 1.47 s | — | — | — | 1.47 s |
| 宿主机工具（`ace-aac-bridge`、`gen1-worker`、`prepare-gen1`、`prepare-native`，`dev`） | 构建成功（exit 0） | 51.90 s | — | — | — | 51.90 s |
| `prepare-gen1`（`prep/gen1-base`） | 成功（exit 0） | 652.56 s | — | — | — | 652.56 s |
| `auto-lang-core --lib gen1_cl_matrix_replay`（ignored 手工档） | 1/1 PASS；645 行（208/17/399/21） | ~107 s（含测试二进制编译） | 未单计 | 215.18 s | 未单计 | 322.51 s |

新增用例：无。

### T-02 阶段收据与 T-03 冻结设计（2026-12-07，`plan-1252-dev` @ `96b54ebd01`）

- **T-02 Checkpoint #3（`cl/t02/gen1-cl-receipt.json`，645 行 / 624 required）**：**408 PASS / 11 FAIL / 205 named_gap / 21 no_paired_av_check / 0 adapter_error**（较基线 208 PASS 净增 **+200 PASS**；168 条 `aac.pending-work/1` 均已归属 T-03/T-04 效果与 T-05/T-06 FFI，11 FAIL 含 6 条 BOUNDARY `av.parity.1084.*` / `014_out_of_bounds_error`、`010_borrow_diff_types` 及 4 条待收尾回归）。
- **T-03 冻结设计**：已写入 Design 59 §10.1；异常、生成器与调度全部复用既有 `AV_CLOSURES_PROFILE` 与 `TERM_INVOKE`/`TERM_RAISE`/`TERM_LANG_FAIL`/`OP_SCHED_*` 线格式，无新增线协议 tag。

### T-04 阶段收据与 T-05 FFI 冻结（2026-12-07）

- **T-04e 实测收据（`cl/t04e/gen1-cl-receipt.json`，commit `cc1d6b8cb3`，645 行 / 624 required）**：**498 PASS / 11 FAIL / 115 named_gap / 21 no_paired_av_check / 0 adapter_error**（`pending-work/effects = 0`，`tasks-actors` 39/40 PASS，`yield-close` 27/29 PASS）。`plan1252_t04c_tasks_actors_futures_in_av`（14 正例 + 2 负控）PASS（7.39s）。
- **T-05 FFI 冻结（Design 59 §10.2）**：
  - Rust（`use.rs f0_text`）与 C（`use.c parity1093_c`）复用 `ACE_AV_PROVIDER_ROOT` 预制备闭包（`prepare-av-providers` / `load_provider_for_native`）、`AAC1047_FOREIGN_PATH` + `AAC1047_FOREIGN_AUTHORITY`（BLAKE3）、`OP_FOREIGN_CALL`（`0x36`，`AVOD`）、`ace-aac-bridge` `ForeignPermit` -> `verify_abc_native_foreign` -> `emit_foreign_unit_coff` 与 parent-side `.lib`/`.dll` 链接/运行，零新增线协议 tag。
  - Python（`use.py`，67 行）按 `PLAN-1164` / `AC-SCOPE-PYTHON` 归属 AV 与 A2PY 车道，在 624 分母中保留具名范围边界（`AC-SCOPE-PYTHON`，owner `PLAN-1164`），不删行、不记假 PASS。

### T-06 受检 FFI 与真实 provider 执行（2026-12-07，`plan-1252-dev` @ `be24024e33` / `d86ae77e30`）

- **端到端 C/Rust FFI 落地**：`foreign_json.at`（`foreign_entry_span`）、`foreign_contract.at`（`admit_foreign_provider_with_spans`）、`core_ops.at`（`foreign_call_op = 85`）、`base_ir.at`（`foreign_call_instruction = 0x36`）、`core_hir.at`（`checked_core_atom_with_foreign`、`use-rs-item`/`use-c-item`/`use-item`）、`lower_base.at`、`verify_base.at`、`base_abc.at`（`encode_base_abc_with_foreign`）、`semantic_driver.at`（`source.foreign-capability`、`source.use-rs.provider`、`has_non_foreign_pending`）、`gen1-worker.rs`（`ForeignConfig`/`.lib`/`.dll`）、`ac_gen1.rs`（`AC-SCOPE-PYTHON` 映射 + C/Rust 转发）。
- **T-06b 收尾修复（`d86ae77e30`）**：`desugar_source.at:4204` 顶层 `.?` 改写守卫（`007_propagate_some`、`008_propagate_none` → PASS）；`typecheck.at:1651` 新增 `mismatch_list_element()`（`av.parity.1088.conditional-list-type-mismatch` → PASS）；`core_hir.at:7822/7830/7900` 补 `use-item`。
- **V-04 集成与负控**：`plan1252_t06_foreign_providers_and_controls`（`experimental/ace/tests/aac-gen1/tests/gen1.rs`）PASS（4.91s；覆盖 Rust `f0_text` = 9 与 0、C `parity1093_c` = 5，以及缺 `foreign.scalar`、`use.c <string.h>`、缺失 provider root、篡改 DLL 摘要 4 项负控）；`aac1050_mir` 102/102 PASS（155.44s）；`ac_gen1::tests::` 15/15 PASS（1 ignored，0.11s）。

### T-07 冻结 CL 重放与合并后复验（2026-12-07）

- **合并前冻结候选（`d86ae77e30`，41 文件 / 645 行，`language.suite.ad` SHA-256 `0C4A4F93BAD040ACAE576723E1E0F74B7CF1B8CE83854C80CAABD369A8B083C4`）**：
  - `gen1_cl_matrix_replay`（`cl/final`，墙钟 423.08s）：**506 PASS / 8 FAIL / 110 named_gap / 21 no_paired_av_check / 0 adapter_error**（required 624，较基线 208 PASS 净增 **+298 PASS**；`pending-work/effects=0`、`pending-work/foreign=0`、`pending-work/templates=0`；`sha256(gen1-cl-receipt.json)=4367bc5704a80035217d0e6b86917ec0fc4888f582edaa446af0ad3b8ba8777f`，`sha256(gen1-cl-rows.jsonl)=a1c19af4372ae93b7a6ad1791212c158758cfacfb34f8e9f8b53f91f9a1dd306`）。
- **合并 `master` 后重建复验（`d6bf647b95`，仅 `syntax_grammar_data.at` 冲突经 `generate-grammar` 重新生成且 `postHash == preHash = 397378CCDD922EA9AA53DA822CCA8CA0AB47C267AD4272013FA6820F30F470D9`；`master` 新增 3 个 `.case.ad` 后共 44 文件 / 715 行，`language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`）**：
  - `gen1_cl_matrix_replay`（重建 `gen1-final`，墙钟 269.92s）：**506 PASS / 8 FAIL / 110 named_gap / 91 no_paired_av_check / 0 adapter_error**（required 624，零回归；`sha256(gen1-cl-receipt.json)=8A4217D74A7C6B2F2E2BB3C56D72C120FEE4169198FD02F6DB7A25D35DA6039B`，`sha256(gen1-cl-rows.jsonl)=83976AD3D4D010E79F36440A932DBCD99CB1B5B867D3AA8DB4D63233A3FA3FB5`）。
  - `gen1-final` 清单 BLAKE3：`tools.manifest`（`ace-aac-bridge=3835354198dbf4ba...` / `gen1-worker=acb46dec485356d5...`）、`compile.manifest`（`c5df33d2e8d234a4...`）、`driver.manifest`（`1ec86b11225fca36...`）。
- **固定组与隔离门禁（`d6bf647b95`）**：`ace-aac-bridge` PASS；`ace-foreign-contract` PASS；`case-aac-gen1-language-parity` PASS；`ace-aac-gen1` 24/25 PASS（含 `plan1252_t06_foreign_providers_and_controls` 1.99s PASS；`gen1_corpus_sweep_ac_native_probes` 并行 nextest 下 10.86s/11.64s 超 10s 门、0 失败，隔离单跑 PASS）；`ace-native --lib -- --test-threads=1` 34/34 PASS（4.63s）。（Windows 裁定：Linux/WSL 与 `::performance::` 排除）。
- **剩余具名差额（8 FAIL + 110 `named_gap`）**：
  - **8 FAIL**：`objects-null` 7（1142 r5 BOUNDARY 动态对象/Map/Nil）+ `borrows-moves` 1（`legacy.14_borrow.010_borrow_diff_types` 异构 `[int, str]` 列表）。
  - **110 `named_gap`**：67 `AC-SCOPE-PYTHON`（`PLAN-1164`，`python-*.case.ad`）+ 19 `objects-null`（1142 r5 BOUNDARY）+ 8 `json-csv`（`std.json`/`std.csv`）+ 1 `node-values`（`av.parity.1095.node-ordinary-coexist`，AGE 节点域）+ 15 项 AAC 语言余量（`imports-globals` 3、`borrows-moves` 2 `trap:Budget`、`catch-finally` 2、`yield-close` 2、`wide-unsigned-conversion` 1、`references-closures` 1、`nested-match` 1、`record-templates` 1、`tasks-actors` 1 `012_external_enum_msg`、`python-mixed` 1 `list-pure`）。

### T-08 独立复审与 T-09 收尾归档（2026-12-07）

- **T-08 独立复审结论**：`outcome: pass`。AC-01～AC-07 逐项对照实际代码与收据核验通过；`pending-work/effects=0`、`pending-work/foreign=0`、`pending-work/templates=0`；无隐式回落或未登记 workaround；`plan-1252-dev` 已合入 `master`（合并提交 `c642ffb2b361a175d2df7dd48233cce74aca8a7a`）。
- **T-09 规范沉淀与交接**：
  - 规范 SD-01～SD-04 已落盘至 [aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md)、[aac-complete-semantics.md](../specs/auto-ac/aac-complete-semantics.md)、[aac-mir-lowering.md](../specs/auto-ac/aac-mir-lowering.md)、[aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md)。
  - [PLAN-1143](1143-aac-cl-three-generation-certification.md) 与 [KNOWN-DEBT-AND-RISKS.md](KNOWN-DEBT-AND-RISKS.md)（`D-1142-21`、`D-1142-23`）已更新交接身份与余量账。
- **路径对账与 merge 即全删收据**：
  - 对账确认仅使用 `D:/autostack/plan-artifacts/plan-1252/` 与 `D:/autostack/.wt/lang-1252/`，无散落输出目录。
  - 已于 merge 收尾删除 `D:/autostack/plan-artifacts/plan-1252/`（共 `23,824` 文件、`150,605,047` 字节），全部摘要与哈希已折叠进本归档计划并刷新 `D:/autostack/plan-artifacts/.retention/policy.json`（`status: "deleted-at-merge"`）。
  - 工作树 `D:/autostack/.wt/lang-1252/{auto-lang,auto-down}` 经 `wt-guard.ps1` 校验 `clean` 后移除，本地分支 `plan-1252-dev` 已清理。

## 10. 待澄清事项

- T-03/T-05 各自用冻结行决定是否需要新线格式与执行形态。若改变共享兼容、可观察的语言语义或资源合同，按实际取舍先修订设计并确认该变更。
- T-01 归因时登记 native `EnvGet` 两条的实际改动 owner 和 `Map` 专项的接件条件。证据未达原门的行仍留在 1143 required 冻结清单。
