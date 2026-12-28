---
plan_id: PLAN-1491
status: drafting
plan_revision: 2
feature_name: ace-mir-local-transform
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-28
priority: P1
depends_on: [PLAN-1490, PLAN-1520]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md, docs/specs/auto-ac/aac-mir-lowering.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/aac-mir-lowering]
current_step: 0
total_steps: 6
---

# [PLAN-1491] AACE 中端 · 用 Auto 实现一条受检 MIR 局部变换

## 0. 变更摘要

r2 待确认。优化只在 AACE 实做。1490 提供调查结论，1520 在当前 AAC 自举与产品负载上重新筛选。仅当 1490 有合法候选且 1520 复核后保留一条时启动本案。取消 r1 在 Rust 直接 AC 中实现规则的安排，保留原编号及编制历史。

## 1. 目标

让 Auto 写成的 AAC 在编译下一代及原生用户工程时，能显式启用、关闭和核验同一条函数内、基本块内规则。分清生成某代编译器时的收益与该代实际改写用户程序时的收益。未达标保留原路。

## 2. 架构方案

生成式前端 → Auto 受检 HIR → 原始 Typed MIR 验证 → 原生实验请求可选改写 → 候选重验 → ABC → 既有 Bridge 复核与对象发射 → 链接、执行。AAC 负责前提判断、改写和重验。宿主只传选择、校验来源、调度与取证。保持 MIR/ABC、AQ01/AR01 格式、ABI、后端配置、公开模式、正式认证、恢复路径及产品默认。

## 3. 技术栈

Spark Linux ARM64，`aac/hir`、`aac/mir`、Auto 编译驱动、`gen-next`、`m8-aace-cli`、离线 SDK、`ace-aac-bridge`、LLD。限 auto-lang。无 RACE 优化、直接 AC 变换、通用 SSA、跨块改写或新机器后端。

## 4. 需求分析与背景调查

- 依据[规范总览](../specs/overview.md)、[Design 85](../design/85-aace-native-optimization.md)、[专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order)、[AAC lowering](../specs/auto-ac/aac-mir-lowering.md)、[服务边界](../specs/auto-ac/aac-service-boundary.md)、[认证](../specs/auto-ac/aac-certification.md)及[M8 CLI](../guides/m8-aace-cli-and-sdk.md)。M7/M8 已交基础能力，新增规则须重新验证。
- `master@2753f8ddfe` 上，`tests/aac-syntax/semantic_driver.at` 的普通 MIR 和 CT 都可用 control 4。`aac/hir/core_hir.at::emit_base_mir` 调 `lower_base`、`verify_base_with_blame`、`encode_base_abc_with_foreign`，control 12 是诊断旁路。现有 Rust Gen1 配置只管种子制备，无法证明 AAC 命中。
- `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 的 build 和 run 均可请求 `mir`，仅 build 经 `invoke_sdk_bridge` 链接。`tests/aac-gen1/src/bin/gen-next.rs` 的 `compile_project` 和 CLI 的 `run_aac_compile` 都清空环境。gen-next 可命中 Stage 1 ABC、外部种子或 Stage 2 对象，普通父件校验绑定源码指纹。SDK 打包脚本有历史件默认路径。
- [1490](archive/1490-ace-mir-hotspots.md) r1 取证与 1483 r1 实验按原范围独立保留。[1520](1520-aace-native-baseline.md) 提供同源基线、过渡种子和重放输入。1521 在本案定案后串行接入后端配置。1492 只组合实际保留项，[1522](1522-aace-optimized-bootstrap-recovery.md) 负责最终全链自举与恢复。

## 5. 详细设计

1. **候选及前提。** 冻结 1520 选中的真实函数、块、槽、类型、位宽、动态成本、最小正例及相邻反例，登记规则版本、参数、预期命中和主指标。验证首次求值成功、值及结果仍有效。遇不明别名、写入、重绑定、调用、移动、借用结束、释放或控制流边界放弃。保持求值顺序、首错位置、陷阱、可见事件、预算和清理。
2. **原生选择。** 在 1520 的实验入口增加显式规则选择。仅 `--ace-impl=auto` 的原生 build 与实验 gen-next 的原生编译请求，经清空环境后的白名单向 Auto 驱动传入用途、版本、参数及本次见证标识。普通调用缺省关。未知版本、错用途、显式开启却缺身份须拒绝。禁止靠 `mir`、control 4 或继承环境开启。check、run/AAV、CT、事件、AA2R、生成器及诊断旁路均不采用。
3. **Auto 改写。** 在 `emit_base_mir` 原始验证成功后、编码前调用 Auto 规则。优先复用现有模块，若新增 `aac/mir/local_transform.at`，同步 `tests/aac-syntax/src/native.rs::semantic_compiler_tail_modules` 及实际显式清单，核 `gen1_modules`、`gen1_compile_modules`、M4 独立装配、快照和恢复源闭包。重编全部受影响的嵌入者，保持生成式五模块及零手写语法机。只为命中者创建隔离候选，防止共享页写穿。重跑 `verify_base_with_blame`，核签名、块出口、错误边、全局及初始化、外部契约、权限和释放责任，Bridge 仍按原合同重验。保留原 fuel、截止及每函数 16 MiB 验证分析上限，失败不得发布候选或旧结果。
4. **证明谁做了改写。** 由已验上一版 AAC 经 1520 隔离过渡生成具备本案能力的实验 Gen1，分别在关、开两组用本组 Gen1→Gen2→Gen3 编译相同源码。记录过渡各代与试验代号对应关系。每代核父件、生成前端、源码闭包、命中与拒绝位置、改写前后 MIR、真实 ABC、Bridge 请求与回复、对象、运行库、链接和 ELF 摘要。原始表示与候选差分须独立解释到指令，诊断取证与无探针计时分轮。每组内部比较 Gen2/Gen3 的 Compiler、Boot、对应 ABC。两组间比较语义，允许已解释的改写字节差。另以**同一新 Gen2** 关开编译同一产品输入，隔离生产者自身速度差异。
5. **防止误用旧件。** 实验 gen-next 冷建强制 `--no-cache`，禁用旧 ABC 种子和两阶段复用。规则、用途、源码、父代、目标及工具身份绑定 ABC 来源与 Bridge passes，复用时纳入 Stage 1 键，Stage 2 另绑实际 ABC、请求及后端。命中重验来源，禁用时实证零读取。实验父件与清单隔离，普通准入、`aac-cert` 与恢复不得接纳实验身份。SDK 显式传本案新工具，校验包清单和实际子进程，按实验身份隔离缓存目录，每轮新输出。成功验证后才发布，失败清场，旧良品可独立重开。

### 规范增量

| delta_id | 操作 | 目标 | 变更与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | 从普通原生请求扩至显式实验选择、生产者与缓存隔离，防止错代或普通消费者误用 | AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-ac/aac-mir-lowering.md` | 在原验证与编码之间增加一条 Auto 规则及候选重验，明确拒绝与清理义务 | AC-01、AC-02 |

否决且未保留实验能力时按实际差异标注不适用。路线及 Design 85 的结论单独更新。

## 6. 测试设计

以下均待执行。按 1520 在本案登记目录 `$P` 重建同版工具、运行库、输入及独立工作目录。T-03 扩展拟建的 `python3 -B scripts/aace_native_cycle.py --suite mir --root "$P"`，记录真实子命令、退出码和分母。至少覆盖下表。

| 验证 | 入口、输入与可区分断言 | 关联 |
|---|---|---|
| V-01 | 新 AAC 编译最小样本、1520 真实热点和逐项破坏前提的邻近样本。独立解码 ABC 并核原生执行，关时与原始一致，开时仅指定位置改变，反例零改写。文本候选核空串、ASCII、“你好”标量 2 与字节 6、非 BMP、投影及跟踪，标量候选核位宽、溢出、除零和短路 | AC-01 |
| V-02 | 隔离注入非法原 MIR、候选坏槽、异签名、结构合法同型错值，分别由原检查、重验、接口核对、独立执行预期拦截。核别名、移动、末次释放、越界、异常、耗尽和取消的诊断、顺序与余额。失败不得误发射或误报成功 | AC-01、AC-02 |
| V-03 | 分组实跑 1520 拟设的 `gen-next --experiment-parent "$RECEIPT" --target linux-arm64 --no-cache`，Compiler 加 `--compiler-entry`，Boot 单列。核 §5 各代来源与组内固定点，普通入口拒绝所有代次实验清单。预置旧 seed、缓存和同名旧 ELF，换父件、规则版本、对象或摘要，验证未读、拒绝或重建，再验撤销、重启、发布失败后实际重读旧良品。实改源码必须改变预期结果 | AC-02 |
| V-04 | `scripts/m8_sdk_package.py --build-sdk` 显式指定 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir --out` 各路径。重定位后实跑 `m8-aace-cli --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" build --project "$PROJ" --out "$ELF" --verify-run` 的实验开关，核热点、两模块 compute=42、改值与无效名称拒绝，独立执行新 ELF，RACE 调用 0。重放 check、run 的 i32:42 与存活 0、CT、emit-rust 的 value:42、前端生成及正式准入，污染环境不能开启。错配 SDK、缺见证和伪造零命中须被发现 | AC-01、AC-02 |
| V-05 | 按[共同门槛](../design/strategy/v06-ace-performance-roadmap.md#gates)先测 A/A，再同后端同源交错开关，各臂至少 10 个有效样本。分报自举与真实产品、命中/未命中、动态成本、分析重验、编译、执行、端到端、峰值、体积及噪声。保留超时、排除、失败及复跑 | AC-03 |

work、review 核 `cargo t ace-aac-frontend ace-aac-gen1 ace-aac-bridge ace-facade` 和真实 Spark 实验链。另跑 `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`、`cargo test --offline --locked -p auto-host-runtime --lib aace_cli`、`python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`。按实际共享触面补完整组，例程、平台排除与未执行项单列。merge 复验冻结并集，批量回归单独核到期。

## 7. 验收标准

- **AC-01 · work** V-01、02、04 证明唯一规则由 Auto 实施，真实负载正例有可复验命中，反例误改、语义差额及漏检均为零。按路径如实报告零命中，不认领收益。
- **AC-02 · work** V-02～04 覆盖生产与消费、代次、组内固定点、缓存、失败清理与关闭恢复。零串件、越权、错发、泄漏或回落。普通路径保持兼容。
- **AC-03 · work** V-05 同后端目标运行时间或实际分配字节的预定主指标中位降 ≥10%，端到端改善超过噪声，编译时间及峰值中位增幅各 ≤5% 才推荐。完整实测可支持否决，须复验关态。缺测、错值或无来源不得结案。
- **AC-04 · review** 独立重放 V-01～05 关键正反例，核代次与改写差分、重算原始数据、排查漏项、告警和绕行，核 SD-01/02。
- **AC-05 · merge** 冻结提交验证通过，实际结论交 1492 与后续验收，完成适用规范、报告、归档和清理对账。

## 8. 执行步骤

r2 确认且前置满足后从 Spark 已验 `master` 建 `~/autostack/.wt/lang-1491/auto-lang`、`plan-1491-dev`。登记 `~/autostack/plan-artifacts/plan-1491` 的归属、用途和状态，核平台、依赖、基面及跟踪器。按 AGENTS 在同树依次实施、复审，主检出只作簿记。

- [ ] T-01 work，接 1490 结论与 1520 唯一候选。复核 §4 入口和种子，冻结 §5 前提及 V-01～05 预期、分母和判据，关联 AC-01～03。
- [ ] T-02 work，接 T-01。在 Auto 驱动、`core_hir.at` 与 MIR 模块实施原始验证、规则、重验与装配，执行 V-01～02，关联 AC-01、02。
- [ ] T-03 work，接 T-02。接通实验 CLI、gen-next 和 mir 套件，重建各代、SDK 并跑 V-01～04，闭合 AC-01、02。
- [ ] T-04 work，接 T-03。执行 §6 固定组与 V-05，记录取舍、撤销及关态重放，闭合 AC-03。
- [ ] T-05 review，接 T-04。独立复审冻结提交、实验与反控，记录 `docs/reviews/plan-1491.md`，裁决 AC-04。
- [ ] T-06 merge，接 T-05 通过。复验并集、合回 master、沉淀适用规范和结论、归档，按守卫清理专树与材料并核登记，闭合 AC-05。

## 9. 复审记录

`stage: new` · `PLAN-1491` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（用户确认且 1490 有唯一合法首选、1482 已交）。依据 `595d7013f1` 与 §4 设计。实施、试验及独立复审未执行。

r1 见已确认批次 `00e2119348`。r2 确认后替代原直接 AC 实施范围，r1 无已完成执行项。1483、1490 在途记录及授权范围不变。

`stage: new` · `PLAN-1491` · `plan_revision: 2` · `outcome: pass`（仅编制）· `next: work`（待用户确认 r2、1490 结论和 1520 唯一合法候选）。仅获 AACE 方向及修订授权，尚未实施、测试或独立复审。

## 10. 待澄清事项

1520 负责复核 1490 候选。任一阶段无合法候选，1491 保持未实施，1492 引用否决证据。新发现的范围外规则另案。若候选依赖跨块推理、新权限、放宽资源或更改正式认证，T-01 记录缺口并先修订、确认该范围。信息不足不能判为零收益。
