---
plan_id: PLAN-1482
status: executing
feature_name: ace-cranelift-config-identity
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1481]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 3
total_steps: 6
---

# [PLAN-1482] Cranelift 原生配置从 Gen1 制备到实际消费的身份校验

## 0. 变更摘要

让 Spark 实验明确指定 Gen1 函数对象的原生配置，逐单元从实际 ISA 读回，并在缓存、发布和真实消费处核对。交给 1483 比较性能。本案只验证接线与隔离。

## 1. 目标

同一 `debug` 模式下能区分优化级、寄存器分配器、权限和中端规则身份。错配不得执行、发布或冒充本轮命中。保留省略模式与显式 `debug` 等价、`release` 生成与认证、旧调用方及默认 RACE。

## 2. 架构方案

在 Gen0 制备侧冻结请求和有效配置，沿直接 AC 原有准入链传至每个函数。按稳定身份查询整件，未命中才降级。命中复核原生产记录和本轮工具。实验消费者从调用方取得独立预期，拒绝靠待验目录自证身份。

## 3. 技术栈

Spark Linux ARM64、Rust、Cranelift 0.126.2、regalloc2 0.13.5、AAPCS64、ELF、LLD、BLAKE3、既有清单和 JSON 收据。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [专题 §2–3](../design/strategy/ace-cranelift-optimization.md) · [顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [服务边界](../specs/auto-ac/aac-service-boundary.md) · [认证](../specs/auto-ac/aac-certification.md) · [1449](../reports/plan-1449.md)

- 规划快照 `master@595d7013f1`。规划时仅获规划授权。确认且 1481 合回后限 `auto-lang` 专树，沿用其观察入口和样本。AACE 显式启用，`aace-dev` 只读。与 1472 核对 Worker、Linux 发射及现有 M6 消费差额，保留 CT、外部调用与宿主权限边界。
- `crates/native/src/emit.rs::make_isa_for_target` 指定 `none`，`make_isa_for_desc` 设 `is_pic=false`，分配器依赖库默认。`make_isa_speed` 固定 WinMsvc。`linux_lang.rs::build_stdlib_ac_linux_inner` 逐单元发射，另建平台支持件与包装器。此链当前没有接入[函数对象缓存](../specs/auto-ac/mir-native-cache.md)，接入归 1486。
- `tests/aac-gen1/src/lib.rs::prepare_direct_debug` 的 `KeyInputs` 含源码、制备器、运行库和链接器，缺少独立的原生配置。`direct_ac.rs::requested_caps` 在构建闭包内读取，需核暖命中时的缩权行为。`prepared_cached_at` 与 `tests/aac-syntax/src/m4_checked_events.rs::compile_entry` 均按目录和预期模式复用成功与失败。
- [1449 指南](../guides/gen1-build-modes.md)规定正式 v3 和两种模式。事件读取者独立核清单和 ELF，未读取完整工具及收据。`aac-cert` 两条 Gen1 入口只接受 v3 `release`。这些边界须分别验证。

## 5. 详细设计

1. 由 1481 驱动启动带当前嵌入源码的实验子程序，经库内受控测试接口给私有 `prepare_direct_debug` 传不可变配置。同一源码快照各配置使用同一子程序二进制，仅请求参数不同。正式 `prepare-gen1` 选项不变。查询前核准并规范化 `AAC1448_REQUEST_CAPS`，保留仅可缩权的限制。绑定目标、CPU 特性、ABI、有效 ISA 选项、Cranelift 与分配器版本、优化级、分配算法、预算、请求权限及中端规则集、版本、参数（本案关闭）。有序、定长或长度前缀编码，区分未知和已关闭，保留直接 AC 空 `rustc_args`。
2. 经 `direct_ac.rs::build_direct_ac`、`linux_lang.rs::build_stdlib_ac_linux_for_target_traced` 的配置化内部路径，在原始降级、授权、单元与接口准入后传给 `closures_lower.rs::emit_unit_elf_for`、`emit_admitted_for` 和 `emit.rs` 的目标构造。既有签名保默认。实读函数 ISA 的目标、共享标志及 ISA 标志，逐项和预期对比。记录单元标识、读回数与摘要。启动包装、平台 shim、预制库、用户程序 Bridge 分列。未知值、目标拒绝或读回不符，记录单元和阶段，停止发布，禁止换路。
3. `tests/aac-gen1/src/preparation_cache.rs` 的 `KeyInputs::key`、`ExpectedEntry`、清单解析与写出、缓存恢复、冷建写回、命中发布及 `tools.manifest` 的 `compiler_key` 同步绑定配置。收据保存本轮身份、原生产身份、实际授权与单元读回摘要。命中核 `produced_by` 来源，重验本轮 Worker/Bridge，工具单独替换只更新工具身份。损坏隔离后重建，原子发布失败回滚。另交 1486 可复用的原生字段，避免把整件源码键当函数键。
4. 提案保留正式 v3 前缀与 `release` 认证链。新普通直接 AC 记录默认身份，历史 v3 只按既有普通合同读，不能满足显式实验请求。实验件用独立格式标识和专用键域，仍为 `debug`。旧读取器须拒绝。制备驱动在产出目录外持有预期配置、键与已核 ELF 摘要，实验消费显式传递并严格匹配。禁止字段缺失或被剥离时重试旧解析。缺失、重复、冲突和未知关键字段均拒绝。
5. `lib.rs::admit_preparation`、`prepared_*`、`src/bin/gen1-worker.rs` 与事件 `compile_entry/admit_producer_entry` 在实际调用前重核，进程内复用须验证预期及当前产物，修复后重新准入。事件侧保持独立读取，实验驱动另核完整链。普通 `gen-next`、`aac-cert` 不接收实验件。核 `tests/aac-syntax/examples/m4-checked-events.rs` 手写夹具、`tests/aac-gen1/examples/m6-foreign-admission.rs` 和已落地的其他消费者。
6. 落地后更新[专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order)、专题和制备指南，列出可重放命令和兼容表。配置取舍归 1483，性能与自举结论分开。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 1449 模式绑定 → 补直接 AC 的配置与授权身份、缓存和独立实验准入，保留 v3 正式认证 | 防止同模式错配复用和实验件降格 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按[通用流程](../design/strategy/v06-ace-performance-roadmap.md#workflow)及[制备指南 §2](../guides/gen1-build-modes.md)准备运行库、链接器和工具，构建时显式加 `--bin ace-aac-bridge`。在 `$P` 下并列制备普通 `debug`、`release`，另备 `baseline-a2r`。测试驱动的 `identity` 套件拟由 T-02～03 扩充。

~~~bash
set -e
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite identity --root "$P/identity")
cargo test --offline --locked -p ace-aac-gen1-conformance --lib --bin prepare-gen1 --bin gen-next --bin aac-cert
for mode in debug release; do
  export AAC1053_GEN1_DIR="$P/$mode" ACE_GEN1_MODE="$mode"
  cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
  cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::checked_events -- --test-threads=1
done
cargo t ace-native ace-aac-gen1 ace-aac-bridge ace-aac-frontend
~~~

- V-01 / AC-01　普通默认与显式 `debug` 同键。实验 A 为 `none + backtracking`，B 为 `speed + backtracking`。若 B 明确不受支持，保留其拒绝，另取实际可用且身份不同的第二组完成隔离测试。用真实 AArch64 ELF 验每一函数读回。故意让一个单元实际用 A、请求 B，另传无效算法。均在发布前具名失败，不启动新件。
- V-02 / AC-02　同根新输出依次 A 冷、A 命中、B 冷、A 重启命中、A 强冷。单改 CPU 特性、中端版本、算法验证键隔离。暖命中后撤去必需权限应在授权处报 `mn.unsupported.host.unauthorized`，不执行旧件，恢复成功。交叉换 ELF、清单、工具键或收据，测试缓存损坏隔离、重建后再次命中、并发同键、取消与写失败，重开旧良品核摘要和实际值。
- V-03 / AC-03　同进程同路径 A→B→坏件→修复与新进程重演。Worker 和事件入口核匹配正例及预期 A 实到 B、删除实验字段、改写为 v3、重复字段负控，拒绝时编译器调用为零。核 `14`、Counter 两次 `(7,7)→(12,5)` 和错载荷拒绝。按 [1469 §6](archive/1469-m6-aace-gen1-foreign-admission.md) 在本案 P 下准备 1093，导出 `M6_PROVIDER_ROOT="$P/ref/providers" M6_PROVIDER_APPROVAL="$P/approved.json"`，两模式重放 `cargo test -p ace-aac-gen1-conformance --example m6-foreign-admission -- --test-threads=1` 和实际 M6 交点。
- V-04 / AC-03、04　`gen-next` 核正式和错件。`aac-cert evaluate` 与 `emit-cs --gen gen1` 的 Gen1 准入各验 v3 `release`、错优化级、普通与实验 `debug`、两行清单和对照。仅合规 v3 `release` 通过该层，核实命中 `validate_gen1_release_preparation`，前置材料缺失不算拒绝证据。完整三代认证留 M7。按[计量](../design/strategy/v06-ace-performance-roadmap.md#measure)对照 1481 默认路径，单列身份开销、命中与冷建。性能选型留后案。

## 7. 验收标准

- AC-01 · work　成功轮函数 ISA 读回覆盖 100%，零错配、零缺失，错误注入全部被捕获。原发布模式仍仅两种，未扩大 ABI、预算或权限。
- AC-02 · work　V-02 五轮命中序列为否、是、否、是、否。所有身份负控零错误命中，失败零半套发布、零旧良品损坏。重建后首次重读可用，残留逐项核销。
- AC-03 · work　V-03/04 中每个实际读取者均有合法与拒绝证据，零误接纳、零越权执行，恢复后独立预期全符。结果和失败阶段可复查。
- AC-04 · review / merge　独立复核前三项，通过冻结受影响并集和真实入口，排除、首败、重放与已有平台缺件分列。SD-01 与合入代码一致，归档和清理完成。

### T-01 · 兼容表与冻结点（2026-12-26）

用户确认的是 00e2119348 r1。1481 已交，选型仍归 1483。实核 `Cargo.lock` 的 cranelift-codegen 0.126.2 与 regalloc2 0.13.5。Gen1 函数路径为 direct_ac → linux_lang 的平台分支 → closures_lower → emit → ObjectModule。源级权限原在未命中闭包读取，原读者中有按目录和模式永久复用成功与错误者。修复覆盖两者；1472 外部调用、1479 异步端口、shim、wrapper、Bridge 的用户对象仍走各自原链。只在 Spark 专树开发与验证。

| 制备与读者 | 接受 | 拒绝 |
|---|---|---|
| 普通制备及消费 | 省略与显式 debug 同键，直接 AC 新件记录默认配置和权限，普通历史 v3 按原合同。release 保留固定 rustc 参数 | 试验件、错模式、错工具、错清单、坏收据、被篡改的可执行件 |
| 显式实验 | 独立子进程、同一制备器，调用方在目录外传入配置、键、ELF 及清单等身份，Worker 及事件读者各自重验。仅 debug，独立格式及键域 | 目录自证、错件、回退 v3、缺失、冲突、重复或未知关键字段、权限扩大或缺授权，不能在失败后改走普通准入 |
| gen-next 和 aac-cert | 前者仍限正式路径，后者两个入口只接纳合规 v3 release | 实验件不晋级。认证另拒普通 debug、错优化级、两行及 A2R 对照 |

V-01 冻结按实际 ObjectModule 的每函数目标与 flags 读回，全覆盖且注入真实单元错配。V-02 冻结 A 冷 → A 命中 → B 冷 → A 命中 → A 强冷及 §6 破坏恢复。V-03 同进程与跨进程复验 14、Counter 正反例、1093，拒绝时编译器调用零。V-04 核 gen-next 及两个认证入口、冻结未改代码的普通对照，冷热分报，限身份开销观测，无性能选型。

### T-02 · 真实 ISA 及发布前拒绝

专树基面 92c13c0069，auto-down ec81459e1b。17:25:38 全机查到 PLAN-126 及随后 1480 构建测试，等待至 17:26:29 空闲。改动前按 1481 指南制备工具合计 97.831 s，省略模式强冷和显式 debug 命中同根各三轮，时间 25.798/23.021/23.159 s（中位 23.159），202/188/163 ms（中位 188）。键 36d08a0338ca、ELF 88ca3363da11。以下均用 jobs=12、32 MiB 栈及同一运行库和 LLD。

d2721afc37（T-02 与相邻缓存及消费者接口原子接线）及 2e514ddbc7。V-01 在完成上述实现后、提交前运行。17:38:57 查到 os-117 构建，17:39:41 空闲。由 `target/release/examples/gen1-cycle prepare-experiment OPT backtracking normal CACHE DIR` 启动，A 冷、A 命中、B 冷三次收据 17.986/0.184/20.467 s。两种配置均实读 2,373/2,373，A 键 exp1-418ef40549d、ELF 88ca3363da11，B 键 exp1-0880f9f7a05、ELF b3587330a276。Worker 全部返回 14。错误算法 invalid_regalloc 被真实设置器拒绝。B 强冷注入第 2 个实际单元错用 A，20.407 s 报 `[emit] mn.admit.isa`，`d_p3_appm10_core_index_index_add index=1 opt_level: expected speed, actual none`，两个负控均未发布。单轮计时不能据以选型。

首次 `cargo test -p ace-native --lib gen1_codegen::tests` 2/2，过滤 67，0.06 s，整 37.785 s。Gen1 四目标首编 E0525（闭包消费冻结配置，15.026 s），改为复用副本。重放库 27/28，首败由旧夹具按前缀替换两次 rustc_args 引起（整 4.814 s），按精确字段修改夹具，保持拒绝断言。再跑库 28/28，新增认证反例误带 release 参数，被更早拒绝（整 4.215 s），修正为真实空参数实验清单。后续库 28、aac-cert 2、gen-next 7 全过，另 1 忽略，prepare-gen1 二进制测试列 0，整 3.718 s。事件库 1 过、6 过滤，整 40.410 s，m4-checked-events example 8 过，整 3.053 s。正式 V-02～04 见后续记录。

### T-03 · 配置读回、换件与恢复（2026-12-26）

17:42:44～17:43:52 等 auto-video、1490 释放窗口。首轮 identity 在无效算法参数拒绝时未得到非零 RSS（进程 1.207 ms，rc=1，整轮 98.038 s 作废）。改将这种快速退出单列为拒绝证据，仍要 rc=1、匹配具体参数、无 stdout 和产物，正式样本资源要求不变。17:46:12～17:47:01 等 auto-video，17:48:54～17:54:14 等 1480 及 auto-video。期间核对复合降格、撤权、生产字段、release 实参冲突、模式及读回计数，补反例。双树干净、无链接，17:53:35 按已交主线 0c1a11c8fb 重放 5 条至 f64715b9fa，range-diff 全等。1480 运行库改变，同源 A 的 ELF 从 88ca3363… 变 dc7ddbbb…，不跨基面汇总。

`cargo test --offline --locked` 按 §6 重跑 Gen1 四目标，库 29、aac-cert 2、gen-next 7 过，另 1 忽略，prepare-gen1 列 0，整 24.543 s。事件库 1 过、6 过滤（22.679 s），m4-checked-events 示例 8 过（3.186 s）。专树构建运行库 0.447 s、dev 18.891 s、release 46.673 s，另建 release examples 2.277 s。按 §6 重放 `--suite identity --root "$P/identity2"`，17:56:13～17:59:29，195.449 s，rc=0，complete。实测如下。

| 顺序 | 键及 ELF 前缀 | 命中 | 每件读回 |
|---|---|---|---|
| A 生成、A 再开 | exp1-3000e78cd / dc7ddbbb6eed1 | 否、是 | 2373/2373 |
| B 生成 | exp1-4acd0653e / dc562589211e0 | 否 | 2373/2373 |
| A 重启、A 强冷 | 同原 A | 是、否 | 2373/2373 |

- V-01　拒绝无效算法（1.258 ms），故意错用 none 时在 emit / mn.admit.isa 报 index=1、d_p3_appm10_core_index_index_add、expected speed，零错误发布。
- V-02　暖后只留 platform.mem 在 authorize / mn.unsupported.host.unauthorized 因 platform.file 拒绝，取消后仅留本轮 PID 173420 的一个隐藏暂存，归 P 合并时清理。恢复命中并核 14。单换两工具均与生产摘要不同，编译器命中，实核 14。改坏缓存的有效 JSON 读回数，隔离、重建并立即命中原摘要，核 14，无锁残留。并发同键两进程命中 [false,true]。库内另注入 entry-write、round-publish 两种故障。
- V-03　A、B 都实跑单文件 14 和事件工程。同进程同路径切换到坏件再修复，另开进程复验。错 pin、缺 pin、缩权、降格、剥标记、交叉交换、重复和未知项等 14 组，Worker 各以 gen1.preparation 拒绝且本次 nonce 的 compile=null，独立事件读者同拒。Counter 负控、M6 及真实认证见 T-04。

## 8. 执行步骤

确认后从已验 `master` 建 `$HOME/autostack/.wt/lang-1482/auto-lang`（`plan-1482-dev`），登记 `P=$HOME/autostack/plan-artifacts/plan-1482`。主检出只作簿记，按任务号同步可用跟踪器。

- [✅] T-01 work · 接 1481，核 §4 的生产与消费路径、权限读取时点和真实锁版本，在 §5 冻结兼容表与 V-01～04 预期，AC-01～03。
- [✅] T-02 work · 接 T-01，改 §5.1～2 的 `direct_ac.rs`、Native 构造和 `tests/aac-gen1/examples/gen1-cycle.rs`，验证 V-01、AC-01。
- [✅] T-03 work · 接 T-02，接 `preparation_cache.rs`、`lib.rs`、Worker 和事件读取者，补换件与恢复用例，V-02/03、AC-02/03。
- [ ] T-04 work · 接 T-03，跑 §6 命令和 V-01～04，核认证、M6 交点、默认开销与资源，提交专树，AC-01～03。
- [ ] T-05 review · 接 T-04，同树独立复验错配发射、暖后缩权、降格和恢复，查遗漏、告警与 SD-01，核 AC-01～04，写 `docs/reviews/plan-1482.md`。
- [ ] T-06 merge · 独立通过后冻结 §6 并集，核批次到期，合回 `master`，沉淀 SD-01、`docs/reports/plan-1482.md` 与路线，归档、按守卫清理及对账，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1482 r1` · `outcome: pass`（草案已备）· `next: work`（待确认及 1481 合回）。未实施、未实测、未复审。确认时登记批准快照。后续记录首败、重放、分段计时、资源、条件排除及债务。

用户已确认批次 00e2119348 r1。2026-12-26 以已交付 1481 的 master@7f02da7324 为基面，专树 ~/autostack/.wt/lang-1482/auto-lang，分支 plan-1482-dev。材料归已登记 P。当前进入 T-01。

## 10. 待澄清事项

T-01 由制备与消费负责人核定实验格式和跨进程预期传递办法。若现有读者不能可靠区分旧件与实验件，先保留拒绝、提交反例及修订方案。不得通过放宽普通或认证准入解决。
