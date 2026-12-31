---
plan_id: PLAN-1535
status: archived
feature_name: m9-borrow-move-consistency
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
plan_revision: 9
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1532]
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md, docs/specs/auto-ac/aac-mir-lowering.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-complete-semantics, auto-ac/aac-mir-lowering]
current_step: 7
total_steps: 7
---

# [PLAN-1535] M9 · 统一同步借用与移动检查

## 0. 变更摘要

沿用 1086 的可变实参检查、1338 的移动与异常清理、1514 的 SDK 重放。补齐 AAC 在检查和运行两条路径上对同一绑定的判断、精确诊断和受检资源事实，给 1536 留出跨挂起检查入口。

## 1. 目标

`mut` 形参可在调用内合法写回，返回后原值可读。独占冲突和移动后读在发布前准确拒绝。重置建立新代，异常退出保留清理义务。失败调用不留下部分借用或移动。

## 2. 架构方案

由 Auto 语义层按原调用、声明槽和绑定检查整次访问。检查与 MIR 降低共用结论，MIR 仍独立验证槽位及控制流。保留原始位置，供后续按具体实例读取。不增公开协议，不改 ABC 布局或 RACE 默认。

## 3. 技术栈

Spark Linux ARM64，Auto AAC、生成式前端、离线 SDK 和纯 Auto AAV。Python 3 只驱动用例及核对实测。执行与制备按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)。

## 4. 需求分析与背景调查

依据[规范总览](../specs/overview.md)、[Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product)和[产品批次](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)。[1532](archive/1532-m85-final-closure-and-dual-track-signoff.md) 已签收 `v0.6-M8.5@8fa5460e5f`。本案与 1533 的实例展开、1537 的 AAV 执行并行，仅写语言仓。

**已有实现与可复用项**

- [1086 原文](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 与 [1338 四例](../../scripts/m8_b4_safety_amp_verify.py) 的 `FROZEN_SOURCES` 为判据。[语义规范 §2、§5](../specs/auto-ac/aac-complete-semantics.md) 已区分早期文本审计和按绑定查重。[MIR 规范](../specs/auto-ac/aac-mir-lowering.md) 要求独立校验后才发 ABC。
- [1529 §9](1529-m9-spark-borrow-boundaries.md) 专树 `~/autostack/.wt/lang-1529/auto-lang`，`plan-1529-dev@763ed5ec93` 复审通过，核定实现 `c65faf209c`，汇总 `f1279a9a8f`。可用 `git show c65faf209c:tests/m9/borrows/cases.json` 核原文、摘要与跨度。沿用 `model.py` 的 F-01 拒绝不留状态反例及 `replay.py` 的逐件核对方法。22 例、9 反控只说明模型。预研未合入，不改原树，不沿用其成功判定或工具摘要。
- [CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 的 `run_aac_compile` 分送 `verify` 与 `mir`。[驱动](../../tests/aac-syntax/semantic_driver.at) 的 `project/project_tail` 仅在 MIR 路径执行部分改写。`mut-reborrow` 检查报 `hir.mutability 36..49`，运行却得 42。移动后读检查漏报，运行由 `verify_base_with_blame` 归到函数 `44..143`，原报告缺阶段。旧 SDK 重包仅作对照。

## 5. 详细设计

1. [binding.at](../../aac/semantics/binding.at) 的 `bind_source/map_argument_slots/param_is_mut` 提供声明及实参映射。衔接 [typecheck.at](../../aac/semantics/typecheck.at) 的 `validate`，在 [resources.at](../../aac/semantics/resources/resources.at) 增加按绑定的受检访问。保留 `AAC1049_RESOURCES` 的旧审计入口，不以文本匹配代替绑定。实参按源码顺序求值，按声明槽检查。全组成功后提交资源变化，缺证、重复独占、冲突或燃料耗尽均不得部分提交。
2. [core_hir.at](../../aac/hir/core_hir.at) 的 `lower_place_write` 区分普通参数、可变参数和局部变量。[lower_base.at](../../aac/mir/lower_base.at) 的 `lower_call_instruction/release_borrow/emit_invoke_if_guarded` 保留调用及异常路径的借用结束和清理。[verify_base.at](../../aac/mir/verify_base.at) 的 `verify_initialization/verify_base_with_blame` 将失败操作追到原文，合流时仅所有可达前驱均已初始化才准读。保留独立 MIR 拒绝。
3. 本波独写 `tests/aac-syntax/semantic_driver.at`。在 `project/project_tail/observe` 衔接原文、重解析后的绑定与 HIR 两路检查。按模块、源版本、原文 UTF-8 半开区间、所选声明和有序实参记录绑定、代次、所有者、共享或独占、最后使用、移动、重置和清理义务。已决、冲突、未知、耗尽分列。失败工程无新成功事实、缓存或产物。
4. 给 1536 留出改写前捕获检查、位置回传、挂起事实接入点，允许在既有资源和改写模块内扩展，无需再改驱动。交接时给 1534 标出驱动调用点。泛型展开归 1533，异步检查归 1536，跨实例消费归 1538。此案只签同步静态义务及实跑结果，分配平衡不证明逐资源实际释放。

合入更新路线本案状态及 [D-1529-01](KNOWN-DEBT-AND-RISKS.md#L8644) 的同步部分。跨挂起与执行义务保留，1539 以同一候选合验。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` §2、§5 | 从有界审计和局部查重补到按绑定、代次检查整次调用，失败不提交 | 同步检查与运行一致 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-ac/aac-mir-lowering.md` §1 | 从槽位拒绝补到原操作定位、重置与异常清理义务 | 保留独立 MIR 拒绝和原始位置 | AC-02、AC-03 |

## 6. 测试设计

以下待执行。T-01 拟建 `tests/m9/product/1535/replay.py`。按共同门禁由本案源码重建候选，显式设绝对路径 `CLI`、`SDK`、`AAC1053_GEN1_DIR`，每轮新建输出目录。逐例运行 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" check --project "$PROJ"`，再用独立缓存跑 `run`，拒例另跑 `build --project "$PROJ" --out "$OUT"`。在实际 Auto 检查函数和 HIR 消费处取证，逐例核对原报告、CLI 收据、受检记录与 ABC 摘要。测试驱动不得自行推导事实。

```bash
P="$HOME/autostack/plan-artifacts/plan-1535"
python3 -B tests/m9/product/1535/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/candidate"
python3 -B scripts/m8_b4_safety_amp_verify.py --run --cli "$CLI" --sdk "$SDK" --aav-bin "$SDK/bin/aav" --aa2r-bin "$SDK/bin/aa2r" --out "$P/b4"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-syntax ace-aac-gen1 ace-aac-frontend ace-aac-bridge
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
```

| 用例 | 实际判据与反控 | 验收 |
|---|---|---|
| V-01 | 1086 `mut-reborrow` 检查 clean，调用 `83..94` 对 `88..93` 独占、结束后回读，AAV 得 42。普通只读参数和不可变局部不能因此获写权 | AC-01 |
| V-02 | `mut-alias-rejected` 首参 `114..119`，第二参 `121..126` 报 verify / `verify.mut-conflict`。对照两个不同绑定、可写与只读形参混用和具名重排。核 1089 生成器的可变前缀和分支转交各得 42，借用越过 yield、逃逸、缺显式转移、不可变绑定均须拒绝。补重名写回、借入记录初始化与写字段、已转交迭代器再用及重新赋值。用同一 Auto 检查函数注入第二参缺失、已有独占、重复借用，核拒前后所有者、读者、独占和末用完全一致，解除冲突后可重试 | AC-01、AC-03 |
| V-03 | `s1338_move_reinit` 两代分别消费后得 12。`s1338_try_finally_cleanup` 得 20，核 try 失败、catch、finally 的 g、e、tail 清理归属。三条合法原例均核 AAV 零存活 | AC-02 |
| V-04 | `s1338_neg_use_after_move` 的 `msg.len()` 报 verify / `mir.use-after-move 132..141`，`s1338_neg_immutable_write` 保持 verify / `verify.immutable-write 35..36`。再核分支仅一路重置仍拒、两路重置可读。补无 move 标记的拥有值赋值后再读。独立 MIR 反控须实际进入槽位检查 | AC-02、AC-03 |
| V-05 | 在拒例前加入多字节注释，核模块和字节位置随动。合法后改错再恢复，核无旧事实冒用。降低检查预算至确实耗尽，未知及耗尽不获授权。验证 1536 可取得改写前节点及映回位置 | AC-03 |
| V-06 | [1528 §9](1528-m9-spark-instance-edits.md) 具体版 `get(a A)` 连续取同一槽，保留视图并得 42。对照 `get(move a A)`，区分裸实参与显式移动、一次与两次消费，依 §10 核准规则验收。消费后非法再用不得到 AAV 才中止 | AC-01、AC-02 |

固定组覆盖 AAC 装配、Gen1、可移植前端和桥接消费。先制备组内所需工具，Windows 专属腿及未启用特性单列。Spark 以候选 CLI 和 1514 实跑补足，组内未选用例不计通过。按共同门禁记录源码、工具和依赖身份、实跑与排除数、分段耗时、首败和复验。新日常单例及包装各不超过 10 秒，制备及真实集成单列。

## 7. 验收标准

- AC-01 work · V-01、02、06 通过，合法写回、非法别名及拒绝后重试均有绑定级证据。
- AC-02 work · V-03、04、06 与 1514 的既有四项合同成立，诊断阶段和原操作一致，重置不复活旧代。
- AC-03 work · V-02、04、05 与 §6 适用检查通过。编译拒绝时无新 ABC、ELF、执行值或 AAV 调用。显式路径 RACE、旧 project.rs 调用为零。1536 能独立接入。
- AC-04 review · 在同一专树冻结提交独立追查 V-01～06 和 SD-01～02，核固定组、支持边界、遗漏和绕过，定稿规范影响字段。
- AC-05 merge · 冻结候选复核适用组并集及定向集成，核周期批量是否到期，按共同门禁合回、沉淀、归档及守卫清理，核实交件可由 Git 重建。

## 8. 执行步骤

r1 获确认后从含 1532 的最新 `master` 建 `~/autostack/.wt/lang-1535/auto-lang`、`plan-1535-dev`。登记 §6 的 P 和依赖，主检出只做簿记。各步按 §6 同号用例执行，在 §9 记实。

- [x] T-01 work · 核基线、依赖和 SDK，建 §6 驱动，复现 V-01～04、06 旧结果，锁原文和预期，AC-01～03。
- [x] T-02 work · 接 T-01，在 binding.at、typecheck.at、resources.at 和 core_hir.at 落实整次调用检查和写权限，核 V-01、02、06，AC-01。
- [x] T-03 work · 接 T-02，在 lower_base.at、verify_base.at 补代次、清理和拒绝定位，核 V-03、04、06，AC-02。
- [x] T-04 work · 接 T-02、03，在 semantic_driver.at 两路接入并交出 §5 的捕获入口，核 V-01～05，AC-01～03。
- [x] T-05 work · 接 T-04，重建候选跑 §6，提交用例与实现，记录交件和剩余边界，AC-01～03。
- [x] T-06 review · 接 T-05，停写独审冻结提交及证据，问题回原树修复再审，AC-04。
- [x] T-07 merge · 接 T-06，按 AC-05 复验、合回、更新规范和路线，归档后核对清理实况并结清。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1535 r1 · `outcome: pass`（仅计划制订）· `next: work` 待确认。用户已同意首批立项。未建实施树、制备或运行产品验证。

2026-12-30 · `stage: work` · r1（用户批准 `54d07862eb` §1～8）进入执行。基线 `54d07862eb`，`~/autostack/.wt/lang-1535/auto-lang` / `plan-1535-dev`。同组只读 Parser `ec94e23571`、Down `ec81459e1b`。材料和可删缓存 `~/autostack/plan-artifacts/plan-1535` 已登记。独立终审和合入门待执行。

**T-01 改前实测。** Spark aarch64，rustc 1.100.1，Cargo.lock SHA-256 `4b2c13cc23f5244fa4b8c0a67fb325b1fead0e404c27512b9e91932f10a3bdb9`。签收参照 `plan-1510/sdk-v1` 经 `scripts/m8_sdk_package.py --validate-sdk` 通过，清单 SHA-256 `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447`。专树 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=10 RUSTC_WRAPPER= cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 退出 0，42.749 s，CLI SHA-256 `ac0f92542638a0face75adf7f70e10b5b372263a619674fbf9180e043160e83a`。原有 Rust 告警另核。

- V-01～04、06 · `tests/m9/product/1535/replay.py` 改前探查共 12 项 × check/run 24 次，4.647467 s。1086 合法 check 报 hir.mutability 36..49，run 42。冲突正确拒于 121..126。1338 返回 12、20，不可变写入拒于 35..36，移动后再读 check 漏报，run 报 semantic / mir.use-after-move 44..143。具体只读版两次 42，显式 move 形参接裸实参一次通过、两次执行中止。普通记录 .move 在 check 漏报，run 误归 0..79。按 D-04 与 1533 分工，保持声明模式，在绑定后区分复制、借入和转移。执行器的结果不用于推导源码是否合法。

**T-02～04 在途。** `679ea290c1`、`2bf1f977dd`、`95352724fb`、`4fcb3d827c`、`0d45a1f994` 分阶段核形参绑定、资源事务和转移。原生桥拒绝首次 MIR CLONE，转为 HIR 按字段复制，需要拥有值时保住原读取槽。it03 临时 SDK 39 条重放 5.399 s，另跑原生 9 条 0.658 s，均退出 0。混合 mut 改写后，原始 213..222 被误报为 255..264，须按原文重映。

- 固定组首次正式制备 `prepare_m7_c1_three_gen --out "$P/m7-c1"`（专树 Parser 按其收据要求 detached `58dfaa8437`，与 `ec94e23571` 的生成器目录同字节）216.140 s 退出 1。release Gen1 已制备 94.83 s，Gen2 Compiler 子进程 83.433 s 输出 trap:ListIndex，无报告。两轮临时诊断均使用本案独立副本与同一 s-project，首轮 get/set/borrow（编译 62.927 s，执行 94.945 s）同样 trap，次轮编译 63.262 s，执行 80.012 s 定位至生成解析器 p_child_push 经 paged_push2 触及 List.push 上限，工具退出 0 不计通过。原输出保留，本轮不签发认证。

**T-02～04 候选 `61ad4ccc4e7204533f39162fcae941448f565e7c`。** Gen1 单文件 1 步刻意耗尽以分辨语法阶段与资源阶段。8 个文件只有改过的 desugar_source.at（429632 B，18.5527 s）触发分页越界，原版 423001 B 18.6324 s 能进入语义拒绝。`1d93918fc0` 把新增多可变实参的检查和成组写回放回 resources.at，沿用既有改写辅助函数，未改 Parser、原判据和容量。现 423029 B 18.5834 s、resources.at 0.5529 s、semantic_driver.at 2.075 s 均正常进入预期的 resource.semantic。多参写回限直接、无返回值、可复制记录的语句调用。含资源或复杂控制流不能据此放行。异步所有者 1536 从 `before_resource_rewrite` 取得原始绑定。

- 双路径共用检查，先核整组绑定冲突、读取和转移再写回。需要拥有普通记录时按字段复制。解码前独立核 MIR 的已初始化槽，读取错误映回原表达式。专树冷制备 it04/debug 36.539 s，SDK 构建/校验 0.551/0.109 s，清单 SHA-256 `fb51fe5411b92f74afdc065e82cd22ffe9e571fd1846eab7696312b6e76e60b3`，AAC `e9e5d131c6ef2ac85428d3cf7582c3dc3d8775b15833b90ac45721bd67030905`。三代制备中的 Gen1 宿主 release 是含 PT_INTERP 和 PT_DYNAMIC 的种子，尝试打包已被校验器拒绝，未用于 SDK 验收。
- V-01～06 · §6 驱动 `--baseline` 12 × 2 次复现旧行为（1.284 s），it04-replay1 46/46（18 合、28 拒）加 controls，6.774936 s，总 6.841861 s，单项最长 2.690588 s。check 合/拒 18/28、run 22/30、build 拒 28，RACE 与 project.rs 均为 0。仅合法运行有 ABC，AAV 零存活。60 个直读报告，原先 255..264、443..452 映回 213..222、269..278，后者位于模块 1。MIR 独立负例拒于 72..73，事务 -231/-116/-116/-13 均保持原状并能重试。另 `--native` 9/9 共 0.730 s，其中 7 例 CLI、2 例在同一 ABC 上用 B4 具名能力桥，后者不计作 CLI build 通过。模块依赖与 M8 隔离 3.099 s、CRLF 感知的 diff 检查通过。

**T-05 分项。** Parser 同组 `ec94e23571` 离线制备 plan022-gen-bin 41.825 s，随后回到 C1 锁定的 `58dfaa8437`。首轮 m7-closures 135.258 s，因改写路径有变化另制备。独立 `prepare-gen1 --mode release --cold` 67.761 s，`it04/{debug,release}` 同级，按 §6 跑 spark_gen1 5/5（7.69 s）、spec_param_hir 4/4（1.41 s），编译 6.82 s，总 15.977 s。另核省略实现选项且指向不存在 SDK 的 check，RACE 1、AACE 0、SDK 未探测，0.098 s。

- 新空根 `$P/v2/m7-c1` 中 release Gen1 96.48 s、Gen2 Compiler/Boot 并行各 283.52/292.20 s。用静态 Gen2 Compiler SHA-256 `ae03dff4311f57698f8b8b325048e311a3faf10347a66be74bc6e34fb400cb23` 重建独立包 `$P/gen2-01/sdk` 0.573 s、校验 0.105 s。同组 46 例及 controls 总 6.022 s，另 9 原生总 0.659 s，均退出 0。
- `it04/sdk` 的 B4 原入口 291.854 s、报告 `--validate-report` 0.055 s，无回落。AA2R 用与 SDK 同字节的 `plan-1510/prep/aa2r/aa2r`，以同目录恢复件执行恢复测试。外部工程输出在本案 B4 内。AV 1338 8、M6 6、CTE 57、AAV 9、ForeignView 7、AA2R 10 实跑通过。Windows PE 1338 七例在当前主机早退，不把包装报告的 7 计为实跑，Spark 原生以独立 1338 入口为准。

**补查后重开 T-02～04，原候选不签收。** 第二轮三代制备中，Gen3 编译器和 Boot 分别 1374.58/1422.32 s，Gen2/Gen3 编译器、Boot 及两份 ABC 逐字节相同，编译器 ABC `0e9070c535cac1b87f63617b99475a023ab89ee11282790b9eaddce91ae4959b`，Boot ELF `146dd6f67f11adae9b7bdb74be23863b472d9bd4947d970319b8bffc7cbf2b02`。it04 和 gen2-01 另查源码（3.04 / 2.66 s），均复现赋值右侧读取被提前记为新代、无 move 的可变工程错位 135..136（原 93..94）、具名或带括号单参数写回得 40（应为 42）、成组带括号拒绝。为避免认证混用新源码，完成两代比对后停止本案 v2 剩余制备，1828.649 s，退出 143，无认证收据。新候选从空目录重做。

- m7-closures-02 126.172 s。单跑语法/可移植前端/桥三组，制备 13.864 s，执行 204.501 s。语法 13/13、桥 13/13，前端 154/167，条件排除 3。13 处缺少显式制备的 M4 重放包。用 `m4-generated-replay` 补准备时又发现 scalar 核心闭包未装配新增的 app.resources 依赖（15.764 s 拒绝）。共用诊断码应放到已有共享依赖，并完整重放。

**T-02～04 修复候选。** `9a4730bab78a85245d1dcecd7bb88945f3f9788a` 按赋值完成次序记代，按已解析的参数绑定展开具名实参和括号，在改写前核原文 HIR，不再要求有 move 才检查返回借用。共用的 -232 放入既有 binding 依赖。`18e1751adb73b7c6507d2f7ef41b8a33627f898b` 加 12 个用例，脚本 SHA-256 `aca279522d614125ea3c6011186049569c164252aa10ed922cbbd7e61e368011`。it05 工具更新 5.816 s、冷 debug 31.750 s、组包和校验 0.561/0.129 s。六个原形重放 3.5727 s，copy1→RESET2→get2，三路 93..94，单参 42、双参 45。反序具名双根分别写回，结果 102。

- it05-replay1 58/58（25 合、33 拒）及 controls，7.072956 s（最慢 2.756963 s），总 7.137011 s。155 份 CLI 收据，check 25/33、run 29/35、build 0/33，AACE 184 次，RACE/project.rs 0，29 个 ABC 均 AAV 零存活，72 个直读报告。it05-native1 12/12（10 CLI、2 B4）0.721775 s，总 0.785547 s。baseline-05 旧 12 × 2 共 1.015987 s，依赖/隔离和 diff 检查通过。M4 六个原生观察包在本案独立制备（生成 auto、scalar、age-h0、age-component 与手写 auto、scalar），均 8.336～12.146 s。更新 `m4-generated-replay` 2.758 s，`prepare-generated scalar` 22.976 s 通过。

**第三轮制备保留。** 冷 release 69.319 s，M7 闭包 123.096 s。跨模式与形参 5/5、4/4，整命令 14.118 s。v3 正式制备独立空根，Gen1 release 96.51 s，Gen2 Compiler/Boot 283.81/294.43 s。Gen2 组包 0.556 s、校验 0.111 s，58 及 12 项重放 6.110/0.678 s。语法/前端/桥三组第二次制备 8.803 s，执行 119.523 s，语法和桥各 13/13。前端 165/167，排除 3，缺失的 generated-auto 包另用 27.815 s 制备。另一例 `m4::consumer_replay::v01_alias_and_borrow_generated_observation_and_gen1_checked_result` 报 verify.ownership-required 103..104，须联合修复。20:36:23 在 Gen3 停止已不可能独立交付的 v3，685.381 s 退出 1（本案 SIGTERM），保留原始证据，无正式认证。

### 首波联合候选 · 两案分别验收

1535 单独应用绑定检查时，1533 尚未修复的泛型展开会给 1088 的 `identity<IntBox>(v)` 误加 move，导致固定组原文被拒。不能让 1535 先以 1088 失败的状态合入，也不能放松显式移动规则。保持第一波顺序与独立专树，两案在已签收的 1537 主线上以同一产品源码验收，分别制备、复审，须两者均通过才一次快进。后续仍以各自的前置独审及主线交付为准。

- `master@28cc4acaee`，1535 的 `18e1751adb` 等价重放到 `48f2b6f0ec`，再叠加 1533 的 `93c094d27a` → `e5946ff7c9`、`a3735e3e69` → `d53e7bc8d884787b946f26316d35f51ff9090870`。9 + 2 项 range-diff 全等，分段核二进制补丁逐字节未变。两树同版、缓存和 SDK 各自独立，未取用另一案的临时文件。
- 两树再同步 `e0aca3a19ffa19bf4c265d8c4d051a31bcaf00f2`，仅加 1535 两个资源用例的 CLI 原生验证并核与 B4 同一 ABC。三代制备的源码、锁和工具输入相同。

**联合验收一。** 两树分别显式构建新 CLI 和 `prepare_m7_aav`，CLI SHA-256 `31257a9d33f1713406aa4bcf765657198f4d2876952d349a1b2141f26be8fbe9`、AAV `960613f0b71a5041a8e2bee0435e3af893e661f3bb2da8e975b599847dba0136`，后者与 1537 交付一致。1535 树编译 6.657 s、AAV 制备 10.338 s，CLI 2/2 共 3.676 s、依赖隔离 2.900 s。双模式冷备 `pair04/{debug,release}` 31.565/75.146 s。debug SDK 组包/校验 0.513/0.123 s。58/58 和 controls 整命令 7.627 s，原生 12/12 整命令 1.035 s，所有正例均走 CLI，两条资源样本另核 B4 原生与 CLI 的同一 ABC。

- `$P/v4/m7-c1` 中 release Gen1 94.52 s，Gen2 Compiler/Boot 287.84/300.37 s。静态 Gen2 SHA-256 `b4685fdcda9083350b7a39569c828f71bae3bf2ee56cb1fed800963dfff94260`，`$P/gen2-04/sdk` 组包/校验 0.535/0.125 s，清单 SHA-256 `d97eb4175a1661fac10573a96e39946e366985f2ea7ec51ed306201d725780ec`，同样 58 + controls、12 项 8.099/1.107 s。

**联合验收二。** 另一树 `f893d237ecf510202eb664220e62711fa83dc8b4` 增加模板重解析的真实绑定表探针，核同名局部。同步本树，制备所用产品源、编译器、锁文件和依赖没有改变。M7 六闭包新建 129.824 s，Spark 跨模式 5/5（7.91 s）、形参 4/4（1.41 s），含编译 4.78 s 整命令 14.158 s。

- 以静态 Gen2 SDK、新 AAV 及 CLI 重跑 B4，16.812 s，`--validate-report` 0.073 s，摘要 `f4f5cd0a8e40dc55975c1f5d21f661f916635428ffc84e481571c9ddf6a34407`。AV 1338 8、M6 6、CTE 57、AAV 11、ForeignView 7、AA2R 10，均无失败或忽略。包中 AA2R 与签收制备件逐字节一致，仍按同目录恢复件运行。Windows PE 1338 七例不计 Spark 实跑。

**联合验收三。** `syntax03` 预制备 8.961 s，执行总 41.401 s，驱动 41.050 s。`ace-aac-syntax` 13/13（2.634 s）、`ace-aac-frontend` 167/167（37.268 s，原忽略 3）、`ace-aac-bridge` 13/13（1.112 s），1088 回归通过。原忽略为 M4 的 `v03_handwritten_delimiter_records_native`、`v01_handwritten_control_native_parity_two_file`、`v03_generated_project_native_prepared_driver`。含 Gen1 的 `final04-prep` 制备 13.231 s。`git -c core.whitespace=cr-at-eol diff --check 28cc4acaee HEAD` 通过，`core_hir.at` 与 `lower_base.at` 保留原始 CRLF。

**撤回候选。** 补查 `$P/mixed06`、`mixed07` 发现不同根的可写与只读记录同传时 `104..118` 错拒 `verify.resource-unknown`。`let x = "abc".clone(); let y = x; return x.len()` 无显式 move，check clean，run 报 `mir.use-after-move 57..64`。三组逻辑表达式的非 void 写回变体两路均报 `hir.unsupported`，没有运行值，未证明短路行为。主动终止本案 `v4` 旧候选 Gen3（SIGTERM，1063.63 s），未进独审，不计三代通过。新候选全套重制。

**r3 同步检查。** `4eae78ab2d` 按实参原顺序传入共享与独占记录，按声明槽生成写回字段，只写回 mut。`4575a6bcc96d7a1512c47d2a24a385540242932e` 让 verify 和跟踪按控制流核函数体槽位，去掉只查 move 标记的前置筛选。原 `c36db403f0`、`14766a9e09` 两提交 range-diff 等价，叠加 1533 宿主计数修复 `d2ea52ea93`。

- `$P/slot06` 为中途驱动制备，`slot07` 为两处修复后的 debug（构建 5.668 s、冷备 32.297 s、SDK 0.498/0.126 s）。原 CLI 实测 `$P/mixed09` 不同根传参得 42，隐式移动后再读两路一致拒于 57..64。`slot07-replay` 67/67（29 合、38 拒）及 controls 总 8.086 s，`slot07-native` 16/16 总 1.131 s。含四组混合及具名反序，三组同根冲突、只读形参非法写和隐式转移拒绝。保持可复制记录、直接语句、无返回值的多参边界。T-05 使用新 CLI 及本轮双模式、三代、原生和固定组。

**T-05 · 联合候选 v5。** 产品 `4575a6bcc96d7a1512c47d2a24a385540242932e`，两专树同步到 `d8fd1e8a18f668c6579369128f2268ce5d5d0545`，其间仅改 1535 测试调度。两树各自构建，CLI SHA-256 `8e6820ca49153083e5f2b02731b9005837ad9cdf7a308151eba6dde8413a26a5`，AAV `960613f0b71a5041a8e2bee0435e3af893e661f3bb2da8e975b599847dba0136`。新三代目录 `$P/v5/m7-c1`，静态 Gen2 编译器 `f519423abb81a4079b6cce94a83e54074a0b87ee119b39f374fcad905fccd708`、Boot `56157fcf3bcb2c5fc2ae2a1ed734f1151c26ba7c32167782bc1b8dd54c20b5dd` 两树相同。默认省略实现选项使用不存在的 SDK，RACE 1，AACE、project.rs 均 0，未探 SDK。

- CLI 编译、AAV 制备 7.695/10.608 s，单测 4/4 总 4.640 s、隔离 2.977 s。默认入口 0.087 s。同期 `pair05` debug / release 冷备 39.176/76.192 s，debug SDK 组包、校验 0.577/0.133 s。三代 Gen1 124.12 s，Gen2 Compiler/Boot 287.81/297.55 s。`$P/gen2-05/sdk` 组包、校验 0.525/0.132 s，清单 SHA-256 `8f77a7caab6a33fea1341ada228da34ddcd46aadfc4fc4b16c6d99927747eda2`。
- **首次超时与修复。** `joint-05-replay` 用 §6 的 `tests/m9/product/1535/replay.py` 跑上述 debug 包，67 条和反控断言完成，最慢 controls 3.576903 s，包装 10.375447 s，总 10.505 s，退出 1。六个工作线程累计用时 59.423144 s，含同一工程内的串行子项。新脚本 SHA-256 `76a30830fd88f397633c22aeb60cba70bc03971a838c3eae9b9dcab1a36dc8de` 在 20 核 Spark 把独立工程的并发上限改为 10，保留工程内次序、缓存隔离、所有原例和 10 s 上限，基线和原生仍为 6。
- 同包 `joint-06` 重放 67/67 及反控，包装 5.770222 s，最慢 controls 3.374135 s，总 5.836 s。另 `--native` 16/16，包装 1.098783 s，总 1.178 s。Gen2 `g2-05` 两组分别 67/67 及反控、16/16，包装 5.253803/0.914942 s，最慢 2.759789/0.516573 s，总 5.335/0.991 s。
- Gen2 B4 重新实跑及校验 14.659/0.077 s，报告 SHA-256 `f8a401d76c26d6e52da3335f72558102a56877e0ba849a2f89a6d0d02d6e192e`，三阶段通过，错误放行、最大存活、RACE 调用和 project.rs 调用均为零。

**T-05 · 覆盖复核。** Gen2 记录 178 份 CLI 收据，check 29 合 / 38 拒、run 33 合 / 40 拒、build 38 拒，含独立编辑与恢复，另有正向原生 16 例。六个 M7 闭包重制总 126.996 s。Spark 编译 4.75 s，`spark_gen1` 5/5 7.78 s、`spec_param_hir` 4/4 1.43 s，总 14.012 s。四组 `final05-prep` 18.627 s。

**v5 自举与首败。** Gen3 编译器 1363.31 s、Boot 1415.17 s，Gen2/3 的两个 ELF 及各自 ABC 逐字节相同。分代迁移探针 12/12。Gen1 CL 251.60 s，运行 247.671149 s。

- 对照已签收的 PLAN-1509 `cl-full/gen1-cl-rows.jsonl` 核 821/821 原序。752 实跑，复用 0。PASS 从 646 降至 644，named_gap 从 102 升至 104。原有四 FAIL 均为 1084（wrong-object-value-type、missing-object-key、nil-arithmetic-script、null-boxed-callee），另 69 项无配对 AV。1346 move-then-read-rejected、1086 use-after-move、1145 move-transfer-value 及 repeat-move-keeps-source-live 的阶段由 mir 前移到 verify，未改判据或状态。1089 的 borrow-mut-prefix 与 branch-forwarded-iterator 由通过改为编译拒绝。两树均在确认该回归后主动撤回 Gen2/3 语料重放（SIGTERM），固定组未执行，不签收 v5。
- r4 重开 T-02、04。`$P/iter-base`、`iter-controls` 直跑 Gen2 SDK。前者可变前缀误进同步多参改写，`verify.resource-unknown 235..255`。分支转交的迭代器实参 move 在生成器改写中丢失，run 报 `verify.ownership-required 304..309`。在资源模块划清写回责任，由 `aac/semantics/desugar_gen.at` 处理生成器，原绑定仍须检查。保留原 CL 分母、状态门及拒绝对照。

**r4 迭代器修复与交接。** `65c4830855d2ffc4973806a750a04d6258322484` 在真 ~Iter 形参的转移模式上启用原绑定核查，转为列表表示时两端对称处理。仅带直接 yield 的迭代生成器在绑定和冲突检查通过后，由原生成器路径处理借用前缀、直接消费和挂起。保留同步多参写回边界。模块和隔离检查 3.911 s 通过。测试 `f1a3f17ea494a06a4da2cdf6793aa9aa151d12b0` 增六项，两个原文正例核 check + 预制 `$CARGO_TARGET_DIR/release/abc-av-run`，分支转交另核 AAV。两个原文生成器反例核 run/build resolve，两个绑定变异核 check/run/build 原位拒绝。

- 迭代 debug `it08` 组包前构建 6.419 s、冷备 31.193 s，组包和校验 0.542/0.110 s。实测 CL 执行器均得 42。分支转交在 CLI 的 run/build 均得 42。缺转移报 `verify.ownership-required 264..269`，不可变绑定报 `verify.immutable-write 242..251`，原跨 yield、逃逸仍在执行前拒绝。增加用例后 `it08b` 73 例含分项及反控、16 原生 6.004/1.138 s。此轮在最后两处编辑错误传播补全前启动，仅作迭代证据。
- 可变前缀原文在旧 1510 和 it08 生成相同 ABC。AAV 第 86 步 TRAP，原生桥拒绝 `bridge.capability`，详 [D-1535-01](KNOWN-DEBT-AND-RISKS.md#L8657)。两项均不计入通过。v6 完整重制 `$P/v6/m7-c1` 的 Gen1 104.39 s。

**T-05 · v6 复核。** 冻结 `f1a3f17ea494a06a4da2cdf6793aa9aa151d12b0`。与 v5 相比，CLI、AAV 摘要和默认 RACE 计数一致。三代用 v6 新根。两专树的 Gen2 编译器 SHA-256 都是 `2c5a791924200e97ddf41e886f69211332f453416891b3068355964ac45b5643`。

- `pair06` CLI / AAV / CLI 单测 4/4 / 隔离 0.382/10.307/0.270/2.816 s，默认入口 0.090 s。debug/release 冷备 31.227/68.187 s，debug SDK 组包/校验 0.506/0.107 s。第二代编译器和 Boot 283.71/293.15 s。`$P/gen2-06/sdk` 组包和校验 0.506/0.123 s，清单 SHA-256 `882572d2bcfe09ae74a86c1edcdaf98724f1c3adb558de38cb3f1821602b8763`。
- debug 和 Gen2 各 73 例及反控，另各 16 原生。前者 6.209530/1.005658 s，总 6.290/1.089 s。后者 5.353921/0.896206 s，总 5.422/0.964 s。Gen2 主套件 check 31 合 / 40 拒、run 34 合 / 44 拒、build 42 拒。生成器两正例用预制的语料执行器，额外 AAV 和原生边界见 D-1535-01。B4 三阶段全过，整命令 28.319 s，校验 0.054 s，报告 SHA-256 `d990705fcbc737853d2b94866fde75b92e4149f4eef72ab27837d8788af1434d`。M7 六闭包 125.871 s。Spark 编译 6.22 s，5/5 7.69 s、4/4 1.38 s，总 15.345 s，`final06-prep` 四组 18.799 s。

**T-05 完成。** Gen3 编译器/Boot 1341.97/1394.41 s，CL 三代 247.684923/340.880140/340.689596 s，制备总 2616.426 s，`m7-c1-receipt.json` SHA-256 `5868d5a62e3bf21bf3502659b04ecae922ad70bf601253ae93ceb1b9ce8b8a1c`。两份 ELF 和对应 ABC 分别 `cmp` Gen2/3 相同，Boot ELF SHA-256 `8b3f9f67f2d3974804865b58242b4edeb39fa235abb172a378c2210db02ca577`，Compiler/Boot ABC 分别为 `8d59d709626a206abf44e44259c8818aa14c89d211e5196d85b0497c545509f2`、`d14b93f0853d2b2ba96d34e0fb1423ad73c3b5d33443d35c05c86c9b661c65ac`。迁移 12/12。每代 821 行，752 实跑，0 复用，646 PASS、4 既有 FAIL（1084）、102 named_gap、69 无配对，三代 14 字段逐行同一。与 1509 相比只有前述四处阶段 mir → verify，1089 两处恢复 PASS。AMP 57、宏 26、1338 合计 21。Spark 142 请求中 8 源拒、133 返回、1 观察拒绝，含宽退出。已核顶层收据及 frontend、三代行表汇总、AMP 收据摘要。Gen1 日常组的 13 个原忽略为 Windows PE 11、显式 Spark 链接 1 和需已准入镜像的 gen-next 探针 1。排除项未计通过。

- `cargo t ace-aac-syntax ace-aac-gen1 ace-aac-frontend ace-aac-bridge` 以 final06 的 prepared.json 执行。列出 293、实跑 277、通过 277。各组 13/84/167/13，墙钟 2.552/15.410/36.270/1.085 s，nextest 1.652/10.925/35.535/0.189 s。前端原忽略 3 同 syntax03，合计 16 排除。驱动 55.373 s，整命令 55.936 s。驱动未单列清理时间。冻结后进入独审。

**r4 T-06 独审未通过。** `ab93db7c97` [复审记录](../reviews/plan-1535.md) 对 `f1a3f17ea4` 复验 73 项与 16 原生。独立变体发现迭代器移交后再次使用漏拒、借入记录通过局部或赋值进入拥有位置及改写生成名冲突。AC-01～04 未通过。r5 重开 T-02～05，在原树修复，保留首败并重验三代及完整固定组。

### r5 首轮复审修复与开发验证

- F-01 由 `4a2a8c17ae` 保留迭代器形参及实参转移，`c9bf236e13` 逐模块逆推每次改写。实参与旧代读取的 MIR 检查沿用原来的独立初始化交集。以第一轮工程逐一重建 28 份，check、run、build --verify-run 走独立目录。it09 已拒绝重复转移及读取，但报改写后 `346..351`、`334..356`。it10 在原文的第二次 `.move`（306..311）和 `first.next() ?? 0`（293..310）报 verify / mir.use-after-move，单边重置同拒（345..362）。新所有者、直接重置、双边重置分别 42、19、19。按已有转移操作和完整回退表达式核对源码字节，替换开发阶段未实测的整实参和单调用估计值。记录不跨实例或编译期展开后重建的输入集，泛型定位另由 1534 处理。
- F-02 由 `6fd97f1b96`、`4630a67da9` 覆盖借入记录的局部、重赋、写字段、列表字面量、push、insert、set 及分支直接返回。普通记录从参数视图逐字段物化，含资源记录及资源子字段进入拥有位置时按源操作拒绝。F-03 为多参与单参写回统一避让用户命名，`f4c6c338c0` 及后续修正按绑定迭代检查嵌套字段，分组写回不接受持有资源的记录。测试由 `830c4d2385`、`4630a67da9` 固化。
- 邻近扩查另跑 21 份输入。1510 签收 SDK 与 it10 均可重现普通记录列表与分支返回原生拒绝、资源记录非法转存、单参重名，it10 又见嵌套资源分组写回误放行。it14 复验这些问题均已修正。嵌套字段只读路径同基线仍有原生缺口，见 [D-1535-02](KNOWN-DEBT-AND-RISKS.md#L8662)。探索输入中的全局声明语法、未定类型 Option、普通记录误加 move 均未签正例。
- 制备按前述 release 工具及 debug 冷建流程，日志 `$P/itNN-*.log`，秒数按整命令。it10 编工具 6.603、冷建 44.216、组包/验包 0.540/0.125，28 份 4.395，21 份 3.048（1510 2.667）。95 日常及反控/28 原生内计 8.539/1.963，均退出 0，外层 10.066/2.041，第一项超 10 秒不签。三次冷建 it11/12/13 均在新遍历函数报 source.syntax，退出 1，分别 3.815/3.771/3.568 秒。调整局部名和参数排列后 it14 冷建 32.700，组包/校验 0.499/0.102，21 份 2.825。20 核机将独立工程池上限 10 调到 15，工程内时序、预算与拒绝断言不变。重放 109 日常（48 正、61 拒）及反控 6.532，最慢 3.069，总 6.601，34 原生 2.264，最慢 0.649，总 2.332。均退出 0，未把制备或已知 1089 前缀陷阱计作日常通过。
- 两树冻结 `a9214f4135d894493991773990c8bf3e06a1ba88`。1533 两个提交变基后分别为 `89b1aaa189`、`a9214f4135`，range-diff 均等价，二进制差异逐字节相同。1533 首次启动制备前 PID 3494997 在 1540 专树冷建，检查退出 72，未执行认证。

**联合候选 v7 首败、v8 修复。** v7 两份独立制备都有 Gen1，Gen2 均报 `resource.source`，未产出 ABC。1533/1535 Gen1 100.20/98.65 秒，Gen2 编译 39.29/39.26 秒，整命令 158.066/148.138 秒，均退出 1。1533 启动前两次占用检查退出 72，确认 PID 3494997 仅为 1540 的独立制备，路径、缓存分离，错开重编译，未触碰其他任务，未执行 1520。单模块上限 524288 B，`core_hir.at` 524740 B，超 452 B。1535 在 `38bd8c2bd569cbf3fbf30f83694e11cf52da918b` 将表达式构造、记录转存与参数判断分到同目录的 core_ops、core_records，迁移函数体原样，原模块 521265 B，限制不变。依赖与 M8 隔离 2.978 秒，违例 0。1533 快进到相同提交。在各自的 `$P/v8/m7-c1`、`$P/pair07`、`$P/gen2-07` 重新制备，沿用 v6 命令和依赖，按新目录逐项重跑。两树 Gen2 编译器 SHA-256 均为 `4aa260a51149ebd12143315dc5e1b619873eec802b4e682bffc4f40ba19a8fe2`，桥及开发运行库各自制备，清单独立签验。

- v8 Gen1 94.74 秒，Gen2 编译/Boot 285.91/297.50 秒。pair07 CLI、AAV、CLI 单测、依赖分别 0.479/10.672/0.276/3.013 秒。冷建 debug/release 40.287/71.575 秒，debug 组包/验证 0.509/0.103 秒，Gen2 0.511/0.115 秒。默认入口 0.098 秒仍为 RACE。
- `joint-08`、`g2-07` 各 109 日常及反控、34 原生通过。debug 内计 7.425/2.264 秒，最慢 3.834/0.625 秒，总 7.507/2.346 秒。Gen2 内计 5.852/1.833 秒，最慢 2.878/0.509 秒，总 5.932/1.901 秒。B4 full 与报告复核 28.850/0.053 秒，误接收、两阶段最大存活、第二阶段外调、RACE 和 project.rs 均 0，报告 SHA-256 `173c03fb568cf4cc3bc921afb4bbd7e4ff158d55a2a55f1249bb5deb7f319199`。本节 v8 命令均退出 0。

**v8 固定点与语料首败。** 两树 Gen2 与 Gen3 的编译器、Boot ELF 及两份 ABC 均逐字节相同，重定位探针各 12/12，三代各 821 行、752 实跑、无复用，均为 644 PASS、4 既有 FAIL、104 named_gap、69 未配对。两个原通过样本退化为 `verify.ownership-required`。M8 有序语料校验拒绝 `f200b5f6d0af10c805433c0e9dcece2e69ca23475461d32645c00e9d240dea54`，两命令均退出 1。因此未跑对应固定组，不以固定点或定向通过代替。未改样本、期望、基线、适用项。
- 1533 `trace08` 重放原文 `legacy.99_plan231.001_nested_mutfn` 与 `002_direct_drain`，分别在 918..918、833..833 拒绝（观察器两例合计 14.847 秒）。这两处是生成的接收者写回插入点。新检查把从返回记录取回持有资源的接收者视为复制资源字段。1535 在 `8cc8453210` 改用单元素列表显式交回持有资源的记录，保留对借入记录子字段的拒绝。测试补取用/丢弃方法返回值、源名称冲突及单个 mut 参数带返回。未特判生成名称。
- 两树同步到当时最新主线 `97e1ca695d3bb01e83508efe312e4dfb2656b84f`，相对 28cc4acaee 的非文档变化仅为 1541 新增 AA2C 七文件。变基前后 30 提交 range-diff 均等价，全量二进制差异相同。v9 冻结 `c0dbf4aa8d3cbea9c222e4256b56d1b2b3dbf220`。
- 本树 v8 Gen3 编译/Boot 1371.62/1427.01 秒，CL 内计 259.727/356.928/357.360 秒，总制备 2624.773 秒。M4 工具 3.591 秒、scalar/auto 23.466/28.418 秒，六个原生观察包同版复用 0.088～0.221 秒。6 个 M7 闭包 123.20 秒，总 126.337 秒，Spark 编译 5.42、5/5 与 4/4 执行 8.33/1.53、总 15.326 秒。final07-prep 18.497 秒。
- it15 调试冷建 32.308 秒。两份 SSE 在 `ac_gen1::tests::gen1_cl_matrix_replay` 各自原文、预期下行结果 PASS，但仅制备编译器，缺 driver.manifest，命令 3.806 秒退出 101，不签收。另跑日常 6.571 秒退出 1。非空返回的 mut 参数原改写在显式 return 后形成两个连续 break，最小复现在第二个 break 报 hir.unsupported。改为只运行一次的循环，保留提前返回与返回后写回。it16 冷建 33.164 秒，9 份近邻 2.075 秒（8 份两端 42，手写双 break 负控保持拒绝），113 项及反控 7.324 秒，38 原生 2.695 秒。两个 SSE 的产品 CLI 空数组检查、AAV 陷阱、原生桥能力拒绝与上轮 v6 现象一致，不能算产品三端通过。

**2026-12-31 · 冻结 v10。** 1535 的 v9 在制备 Gen1 release 时失败（30.36 秒，整命令 48.782 秒，退出 1）。对保留的 generated-compile/main.rs 执行 `rustc --edition=2021 --emit=metadata` 重现 E0308（22.008 秒，退出 1）。generated.rs:134966 要求 A2xStr，返回了借入的 &str。源函数 writeback_type 显式克隆类型文本，未改生成物或放宽检验。两案同一基面 `97e1ca695d3bb01e83508efe312e4dfb2656b84f`，候选 `e62a11a4807b37ee246a5a6b1359ed755ccbf8f9`，核对各自 `$P/v10/m7-c1`、`pair08`、`gen2-08`、`joint-09`、`g2-08`、`m7-closures-08`、`final08`。两树 Gen2 编译器 SHA-256 `c90e526f511d76e77802173f46ae26a24969ddee4db125760b0b09e53520f5d2`。实跑命令与 v6 相同，路径按本段替换。下述秒数按实际分段记，整命令含启动与写盘。
- Gen1 102.59，Gen2 编译/Boot 286.93/295.71。以完整 Gen1 release、`AAC1054_CL_SUITE` 仅取两篇 SSE 原文及其预期，`ac_gen1::tests::gen1_cl_matrix_replay` 实跑 2/2，源码与预期 SHA-256、结果、通道、代码及阶段均与 v6 相同，收据可信，总 1.307，退出 0。另列产品差异 [D-1535-03](KNOWN-DEBT-AND-RISKS.md#L8675)。
- CLI、AAV、CLI 测试 4/4、隔离 7.819/10.555/4.673/3.016。1542 构建 PID 3845744 占用时检查退出 72，错开后 debug/release 冷建 32.367/69.398。debug 组包/验证 0.535/0.122，Gen2 0.519/0.103。RACE 默认 0.073。各 113 日常及反控、38 原生均通过。debug 内计 7.357/2.521，最慢 3.736/0.623，总 7.439/2.603。Gen2 内计 6.294/2.099，最慢 2.934/0.540，总 6.373/2.166。B4 full 与复核 28.724/0.054，误接收、存活、第二阶段外调和两种回退均零，报告 SHA-256 `55c6b3a49b723a6946203295393658fd3716c79a1c1b1eeace2f1754d0a73c5b`。
- M4 工具 3.115，scalar/auto 包 23.101/27.881，六个同版原生观察包 0.083～0.191，`M4_GENERATED_REPLAY_ROOT=$P/v10/generated-replay`。六个 M7 闭包 122.10，总 124.942。Spark 编译 5.16，5/5 与 4/4 执行 7.83/1.37，总 14.420。final08-prep 18.514。上述实跑退出 0。

**T-05 · v10 认证。** 冻结联合提交 `f46de70b785664ddb8a081b2e6fdd898caeb49e9`，相对 e62a11a480 仅为 1535 的 M4 独立测试夹具补四行实模块输入，不涉及编译器源码、依赖、语料、SDK、1533 所选测试或自举。上述输入相同的收据沿用。两树均核 `cmp` Gen2/3 编译器、Boot ELF 及两份 ABC，逐字节一致，分代迁移探针各 12/12。三代每代 821 行原顺序，实跑 752、复用 0，14 个字段跨代一致。646 PASS（含两条 SSE 及 1089 两条生成器正例），4 个既有 1084 FAIL，102 named_gap、69 无配对，均不补绿。与 1509 相同输入的 821 行仅 1346、1086 和两条 1145 的移动诊断阶段从 mir 提前至 verify。AMP 57/26，1338 的 AV、原生和宿主分别 8/7/6，Spark 142 次、源拒绝 8、实际返回 133、观察拒绝 1、宽退出 1。
- Gen3 编译/Boot 1345.74/1394.46 秒，CL 三代内计 248.438/341.931/341.111 秒。C1 总 2609.639 秒，退出 0，收据 SHA-256 `6ab2e1d3cd895d588a3e4be6739370fbc42e1ef31e67df6bad1620bbf1fbb37b`。final08-run 56.431 秒退出 1，仅前端 `core_records_registers_witness_enums_and_skips_zero_witness_specs` 因未装入 core_ops 报 source.module-missing。M4 的 spec_param_hir.rs 加真实 core_ops 与 numeric_literal 内容，未改断言。rustfmt 整文件检查仍报既有格式差异，比较前后格式化文本差异仍恰为这四行，新增行无格式偏差。专测 1/1（169 未选）运行 1.63，总 4.867 秒。
- 同四组重建 `fixture08-prep` 4.049 秒，`fixture08-run` 列 293，实跑并通过 277，原 Gen1 忽略 13、前端忽略 3 与 v6 相同。语法/Gen1/前端/桥分别 13/84/167/13，组墙钟 2.539/15.390/36.224/1.116 秒，nextest 1.616/10.826/35.451/0.190 秒。驱动 55.330 秒，总 55.828 秒，清理未另计，均退出 0。

**2026-12-31 · r5 T-06 第二轮独审未通过。** `0c0aa8ab84` [独审结论](../reviews/plan-1535.md) 复验 `f46de70b78`。首轮修复按局部、赋值和字段逐例验证，遗漏变体载荷也是拥有位置。普通记录传给 Some、Ok、具名枚举后 AAV 正常，原生拒绝。含资源记录仍可随变体逃逸。F-04 只比较独立写回遗漏复合表达式求值顺序，前参读和后参修改被交换，短路右侧仍有副作用。F-05 只核了改写前拒绝，漏验多参改写失败后 resources 仍发布成功记录。

### r6 第二轮复审修复

保留 T-01 与前两轮全部记录。重开 T-02～05，T-06 独立重审。共享 HIR 修复归 1535，1533 验收具体与泛型、普通与资源、借入与显式移交，覆盖直接返回及中间封装。1535 将表达式写回放回求值点，核正序、换序、短路、循环及异常，查询验至改写后。两树同一修复版重建并分别复验。原门槛与预研四树不变。

- **F-02 / F-04 / F-05 · 开发对照。** 1535 专测提交 `540442dd53`。同 §6 另跑 `tests/m9/product/1535/regression.py` 及 `--native`，各用独立输出。旧 `gen2-08` 重现写回错序和拒绝后误发成功记录。it17 核旧 113 项和 38 原生，临时单批探查 37 个工程共 10.126 s，单项 1.42 s 内。先读再改 40，反序 42，短路假 0。计算实参、非空返回的拒绝在 resources 也生效。it17 仍漏循环、字段，it18 仍误拒临时记录及遗漏 else-if，it19 读写冲突、spec 与循环修复后新测 62 项 6.023 s、46 原生 3.049 s，单项最大 1.946722/0.439286 s，46 份 ABC 对齐。测试脚本自身 baseline 参数缺失和正则转义首败已改正。it20 复测同一根先借再经方法修改时仍漏拒，需在类型检查完成、成员已绑定后再查方法接收者。

- **T-02～04 · `2031a095d4`。** Some、Ok、Err、枚举、spec 见证均在形成拥有值处检查。复制普通记录、拒绝借入资源、保留显式转移。写回改写为原文插入区间，重解析后按声明绑定，将所需语句留至 HIR 真正求值点，并校验恰好消费一次。按源码序求值，视图和写入目的地保留原根，循环头、短路、条件臂和异常路径各自生效。与原文绑定的资源查询结果只在改写、重解析、类型及槽检查通过后发布。显式 return 和复杂多参调用一致拒绝。
- it21 方法由成员解析后再核，先借后写在原文 `157..158` 拒绝，不同根 42。调试编译与制备 5.667/31.867 s，组包校验 0.493/0.132 s，原 113 日常和反控、38 原生 6.770/2.455 s。九项相邻对照 3.051 s。新测初次因接收者名限定 parser 在 5.575 s 报错，按方法绑定修正，it21b 日常 64 项 5.494 s，原生 47 项 3.058 s。原始逐项计时各见 times.json。显式 try 的两项用同 ABC Rust AV 值 40/42 核求值，AAV 和 SDK 桥的既有拒绝另列，不计通过。

**T-05 · v11 产品与集成。** 两树以 `7dbd22d6c61de9438ef3434edb32ab2873e5790f` 为基面，37 提交 range-diff、全索引二进制补丁逐字一致，含 AA2C 至 1545。审查基准 `0e106df3563c0ca53460045f04d968ab8d63e4bb`。各自在 `$P/pair09` 制备 debug/release，在 `$P/gen2-09` 独立装包校验，Gen2 编译器 SHA-256 `c6401d95f3f3d70cf25b220eae40ff02e056a2df591ba1f4abacf56d3eb76ac5`。CLI 4/4，依赖检查和默认 RACE（1/0、未探测 SDK）通过。Rustfmt CLI 与追踪器、五份 Python 语法、CRLF 差异检查通过。

- Gen1 发布版 95.18 s，Gen2 编译器及 Boot 287.02/295.72 s。初次 pair09 在 CLI/依赖后发现 1533 正编译，由占用检查退出 72，待该步结束续跑，未删失败记录。两模式 32.533/72.240 s。两份清单 SHA-256 `252220845f7bb25a9dd83ee03b526e45c385467ab5b95058b413e3839970a5e4` / `17a3e1c5399756fab5c68548bae58711848fed9e1cfdb35cdf8c1acc200acfbd`。各 113 + 反控（8.125/6.403 s）、38 原生（2.613/2.233 s）、64 写回与拒绝（6.400/4.812 s）、47 原生（3.284/2.662 s）。逐个核两包各 85 对 ABC 摘要、返回值及零存活。核对脚本首次比较结束后 heredoc 结尾错误，修正后原收据重核退出 0。it21 新方法测试初次误限接收者名，调整为按实际成员解析后通过。
- B4 full 26.787 s，校验 0.066 s，六例与三个阶段 all_passed，报告 SHA-256 `f3a6166a0de810697ddb0b8a9f0c3457582288133affe8be7e2d09748079aee9`。M4 制备 2.773/23.215/27.979 s，六原生入口各 0.098～0.200 s。M7 闭包 125.354 s，Spark 5/5、4/4，内测 7.64/1.38 s、整命令 14.038 s。四组制备 18.059 s。既有告警与上轮相同。异常执行与合并表达式查询差异据 1510、gen2-08、it21 对照另列 [D-1535-04、05](KNOWN-DEBT-AND-RISKS.md)。旧 gen2-08 输出目录已存在，重放包装拒绝覆盖，直接核原件。

**2026-12-31 · T-05 冻结 `0e106df3563c0ca53460045f04d968ab8d63e4bb`。** 三代制备整命令 2624.287 s，Gen3 编译器和 Boot 1369.82/1414.21 s。收据 `$P/v11/m7-c1/m7-c1-receipt.json` SHA-256 `4b5bdb822aaff421c6b131c6e6f68dea44f5ee4126685e39aa23dcff26f6c7c1`。每代 821 行、14 字段一致，752 实跑、复用 0，646 通过、102 具名缺口、1084 既有 4 失败，另 69 未配对。对 1509 只有 1346、1086、1145 两项共四条诊断从 mir 提前至 verify。12 个探针、AMP 57+26、1338 8+7+6 通过。Gen2/3 编译器与 Boot 的 ELF 及 ABC 各自逐字一致，两棵树一致。Boot SHA-256 `f5dbc824b0545172c3a6496c78a240b14e2e70329515142c2f1949ba3143302b`。固定组 `$P/final09-run.log` 直接复用同树制备，build/list 与清理未分项的按完整墙钟计。语法、Gen1、前端、桥 13/84/167/13，293 项中通过 277，条件排除 16，无新增失败。驱动 56.033 s、整命令 56.597 s。AC-01～03 转独审，T-07 未始。

**2026-12-31 · r6 T-06 · stage: review · needs_fix。** [第三轮独审](../reviews/plan-1535.md#round3) `aa85694163` 核 `0e106df356`。AC-02 及原 F-01～03、05 成立，AC-01、03、04 受阻。前次以构造器代表所有按值返回的表达式，以显式参数代表所有借用，漏掉函数返回的普通记录、文本字段的真实 MIR 视图类型及隐式接收者。F-04 续在原本合法的独立根调用中出现 hir.unsupported / mir.type 和越界位置。F-06 接收者未参加本次查重，内层独占同一接收者也漏拒。

### r7 第三轮复审修复

重开 T-02～05，保留 T-01 和所有失败。按实参是否已完成求值、借入根是否仍活跃和消费槽类型核对值、投影、构造与函数返回。按绑定把接收者和显式实参一起检查，覆盖共享与独占、不同根与同根、嵌套顺序、合法重试和原文定位。对照二审、三审原件及同源候选。T-06 需在两树用同版独立复验。

**2026-12-31 · r7 T-02～04 · 第三次修复。** `cf17ad767d` 增加 `tests/m9/product/1535/receivers.py`，参数同 replay，日常和 `--native` 分开。旧 gen2-09 包首版 27 项中 23 失败、原生 17 中 4 失败（1.768 / 1.042 s）。`19380ac9c3147bed3c224a605e25af27a467b5ec` 按已解析方法把直接接收者作为隐式槽 −1 与显式参数放入同一检查组，含外层共享根与空实参调用。具名方法的合成参数沿用具名格式。非标量字段链保留绑定，已完成的计算按真实值槽暂存，保留字段读取的 MIR 视图类型和调用实参求值顺序。绑定、类型检查、资源检查与 HIR / MIR 拒绝均逆用改写区间。`view-2` 原两次共享读取连同 `a.value()` 的接收者共验三条 ACCESS、各自声明和原文。

- **首败与重放。** it22 调试制备 32.281 s。旧 view-2 计数漏一条接收者，replay 7.034 s 红。空参仍有 args 节点导致 `sum(c,c.tick())` 与 `p.sum(p.tick())` 在普通检查漏拒，regression 5.902 s、新集 3.838 s 红。另 6 例对照 2.423 s，显式实参和自由函数路径均正确。改用 `no_call_args`。it23 制备 32.617 s，三集 6.809/5.448/3.877 s，原生 2.503/3.111/1.530 s 通过。近邻 12 项 4.663 s 发现原有非法 `c.s.view`、`d.s.view` 仍报改写坐标。it24 重建 5.684+34.704 s，打包和校验 0.508/0.105 s。近邻四路 4.420 s，type.member 回到 169..177、192..200。不同根普通值和字段两端 42，同根 proxy 和显式副本两端 40，仍借入的同根字段在 179..184 拒绝。replay / regression / receivers 日常 113 加反控、64、31 项 6.838/5.571/3.887 s，原生 38、47、19 项 2.484/3.064/1.432 s 均通过。31 项含 19 正、9 拒和 3 个同缓存恢复序列。保留原证据，T-05 在两树同版复验。

- **T-05 进行中。** `19380ac9c3` 的 pair10 debug 与 release 38.633/69.213 s，AAV `960613f0b7`，CLI `8e6820ca49` 4/4，依赖检查 2.841 s，RACE 默认 0.073 s。调试与 Gen2 清单 SHA-256 `60411708459f…`、`b22b3db74c45…`，Gen2 编译器 `b56016579575a4c99084983fafe832995470deea060e9c930477745acf840a2d`，与 1533 一致。两案桥和调试静态库独立制备，各用自身清单。两版按 §6 跑 replay（含反控）日常 7.899/6.421 s、原生 2.583/2.126 s，regression 日常 6.294/4.767 s、原生 3.247/2.618 s，receivers 日常 4.233/3.319 s、原生 1.462/1.250 s，全部通过。B4 full 和复核 27.061/0.066 s，报告 `b35b73383bd0ae1f942d986f91387f0dd69392709bf0eedaf85fa383f6d3418c`，三段均过，错放行、RACE、旧 project.rs 均 0。M4 制备 2.727/23.437/28.016 s，六原生入口各 0.084～0.194 s。M7 闭包 125.451 s，Spark 5/5、4/4（内测 7.69/1.39 s，整命令 13.842 s）。固定组制备 18.357 s。三代和固定组执行另记。

**2026-12-31 · stage: work · T-05 冻结。** r7，`plan-1535-dev@19380ac9c3147bed3c224a605e25af27a467b5ec`，专树和依赖同上轮。三代制备整命令 2627.997 s，Gen3 编译器和 Boot 1380.13/1424.56 s，`$P/v12/m7-c1/m7-c1-receipt.json` SHA-256 `69ab2e33840511b993548df4826682fbeaf126516d85dd22b0726160069af9ea`。三代逐行对齐 821 行 14 字段，每代实跑 752、复用 0，646 通过、102 具名缺口、1084 原有 4 失败，另 69 未配对。对照 1509 仅 1346、1086、1145 两项合计四条诊断从 mir 提前到 verify。12 探针、AMP 57+26、1338 8+7+6 均通过。编译器、Boot 的 ELF 及各自 ABC 均 Gen2/3 逐字相同，跨树一致，Boot SHA-256 `f6651d944cc7e9a11c64407ddaefb247479b1471d1e43ef305b39573218720e5`。固定组复用本树制备，`$P/final10-run.log` 未拆分 build/list 与清理，语法、Gen1、前端、桥 13/84/167/13，293 项中 277 通过、16 条件排除。驱动 113.618 s、整命令 114.185 s。既有告警同上轮，范围 diff 空白检查通过。AC-01～03 转第四轮独审。合入复验待 T-06 通过。

**2026-12-31 · r7 T-06 · stage: review · needs_fix。** [第四轮独审](../reviews/plan-1535.md#round4) 单独提交在 `plan-1535-dev@f7bcbfbe411833b22f034a6dbf72904d66ad2a79`，核 `19380ac9c3147bed3c224a605e25af27a467b5ec`，基面 `7dbd22d6c6`。合入前可用 `git show f7bcbfbe41:docs/reviews/plan-1535.md` 查全文。AC-02 的指定条目通过，AC-01、03、04 受阻。replay、regression、receivers 日常与原生六批重放通过。F-04 续和 F-06 续见 [D-1535-06](KNOWN-DEBT-AND-RISKS.md#L8710)。上一轮覆盖了完整实参加括号和按值返回，未覆盖基底加括号、字段接收者及返回值继续借入原根。F-07 见 [D-1533-02](KNOWN-DEBT-AND-RISKS.md#L8716)，连未调用模板都可能让改写前检查缺失，单独重放具体方法不足以验证实例路径。

### r8 · 退回联合修复

保留 T-01 和各轮实测。重开 T-02～05，T-06 须按同版重新独立复审。下一轮须对照普通源码、仅增加模板、真实实例及展开后原文，覆盖接收者、借入返回、异根与写回顺序。验收阈值不变。当前未合入、未发布规范、未交下游。用户已再授权最多三轮修复，本轮为追加授权第 1 轮。

**2026-12-31 · stage: work · T-02～05 冻结（v13）。** `plan-1535-dev@9fbfecc857fa4276bc5da6048875988b411f33ed`（基面 `c20a1270b6`，与 `plan-1533-dev` 逐提交一致），专树 `/home/zpm/autostack/.wt/lang-1535/auto-lang`，只读依赖 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`。共享修复 `da39e5f74d` 修复括号基底与字段链接收者冲突（`resources.at`）、活动 `str` 视图返回与临时借用释放（`resources.at`, `typecheck.at`, `core_hir.at`, `core_ops.at`, `lower_base.at`）以及模板展开前后的资源移交（`semantic_driver.at`）；1535 专测 `3214a458cf` 新增 `tests/m9/product/1535/combined.py`（33 项 + 4 组同缓存编辑恢复，原生 13 项）并更新 `receivers.py`。
- 编译器指纹 `476ffb174d046a4d447920864953311e4ddb4a0dd0b484c9fa4cbaab349fb1ba`。CLI 单测 4/4、依赖隔离检查通过、默认 RACE（`ace_impl=rust`, `sdk_probed=false`, `1/0`）通过。`core_hir.at` 523,970 B ≤ 524,288 B 上限。
- Debug SDK（`pair11/sdk`, digest `ed8a2b264db6…`）与 Gen2 SDK（`gen2-11/sdk`, digest `46e80a08eb7e…`）8 组全通过：`replay` 8.09s / 6.62s、`--native` 3.42s / 2.60s；`regression` 6.73s / 5.10s、`--native` 3.77s / 3.00s；`receivers` 4.54s / 3.49s、`--native` 1.73s / 1.21s；`combined` 4.88s / 3.96s、`--native` 1.53s / 1.02s（均 ≤ 10s）。
- B4 full（`$P/b4-11`）通过且校验有效（`all_passed=true`, `valid=true`，报告 SHA-256 `34d21dec0c829211c4885db81e6262aa64f5b8176f497832fcc84b103bc25a0c`，错放行/存活分配/外部调用/RACE/project.rs 均 0）。
- M4 生成回放 2+6 组、M7 闭包 6/6（123.21s）、Spark 集成 `spark_gen1` 5/5（7.98s）+ `spec_param_hir` 4/4（1.45s）均通过。三代自举 `$P/v13/m7-c1`（2636.68s）收据 SHA-256 `8b1b17f16c74d7c0a1a83390654fd551f73ea52b9b91df6799a32f576069dfda`，三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP 57+26、1338 8+7+6 均通过；Gen2=Gen3 编译器 SHA-256 `887778c21ebf016d30f979110691088601c5c14cffafb40147ed5aa001547ae9`、Boot SHA-256 `06d0ab2bd71633e57473837821173c2644b3cb43e6abe5cfd9c07eec19f93c43`（与 1533 跨树字节一致）。
- 固定组 `$P/final11-run`：**277/277 通过**（`ace-aac-frontend` 167 / 109.07s、`ace-aac-gen1` 84 / 16.96s、`ace-aac-syntax` 13 / 2.81s、`ace-aac-bridge` 13 / 1.18s，条件排除 16，驱动 130.07s）。AC-01～04 转第五轮独立复审。

**2026-12-31 · stage: review · 第五轮独审 `needs_fix`。** [第五轮独审](../reviews/plan-1535.md#round5) 核 `9fbfecc857`：原 F-06 续与 F-07 已闭合，8 组套件全通过；对抗探针发现共享层 `da39e5f74d` 三项阻断（F-08a：`aac-for-cond-stmt` 遗漏；F-08b：活跃 `str` 视图期间显式/隐式移动与直接赋值漏检；F-08c：同块死 `str` 视图前后端生存期不一致）。进入追加授权第 2 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v14）。** `plan-1535-dev@6953a64168ed02a3ab4cfbe90d317e2b5d871b5f`（已变基至 `master@bf110fcb6d`，与 `plan-1533-dev` 逐提交一致）。共享修复 `ccb4a5cc57` 统一词法块 `str` 视图生存期、补齐 `aac-for-cond-stmt` 与外层循环扫描、补齐 `bound_group` 与 `check_statement_conflicts` 对显式 `.move`、隐式 `Str` 移动（`let`/`var`/赋值/调用/构造/`push`）和直接写入（`assign`/`place`/`path`/`index-assign-stmt`）的拦截，并加固 `m8-aace-cli.rs` 信号终止判败；1535 专测 `01439f6357` 在 `combined.py` 新增 21 项 F-08a/b/c 回归与正控（共 54 项 + 4 恢复 / 原生 17 项）。
- 编译器指纹 `ba47ef6aaa934205bfac28699359e3f0db0a42520e8437726926cd7055bfb09a`；`core_hir.at` 523,970 B ≤ 524,288 B；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair12/sdk`, `252aa091d112…`）与 Gen2 SDK（`gen2-12/sdk`, `ff12afd8c23a…`）8 组全通过：`replay` 8.02s / 6.78s、`--native` 2.64s / 2.12s；`regression` 6.50s / 4.90s、`--native` 3.37s / 2.67s；`receivers` 5.26s / 3.33s、`--native` 1.47s / 1.21s；`combined` 6.54s / 5.03s、`--native` 1.45s / 1.11s（均 ≤ 10s）。
- B4 full（`$P/b4-12`）通过且校验有效（`all_passed=true`, `valid=true`，报告 SHA-256 `ad287fca65cc622a9fe2d991d6043ac71f06ec7e797edfb64169af2c9eda8951`，错放行/存活分配/外部调用/RACE/project.rs 均 0）。
- M4 生成回放 2+6 组、M7 闭包 6/6（130.76s）、Spark 集成 `spark_gen1` 5/5（8.40s）+ `spec_param_hir` 4/4（1.48s）均通过。三代自举 `$P/v14/m7-c1`（大核 `5-9`，2716.42s，收据 SHA-256 `c125cf4a9aa71342b37afaa354d6485dac00489f61cdc3067901d8866f0cc273`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP 57+26、1338 8+7+6 均通过；Gen2=Gen3 编译器 SHA-256 `f5556a9bcb6380b7a210eb111a007c883c696168afd8145563259db6c63d7189`、Boot SHA-256 `2ecc4b2ca5a5944a31b8bffa36a4fc947f3db4585902e6ca95cf8ce5c02ff77b`（与 1533 跨树字节一致）。
- 固定组 `$P/final12-run`：**277/277 通过**（`ace-aac-frontend` 167 / 38.32s、`ace-aac-gen1` 84 / 16.98s、`ace-aac-syntax` 13 / 2.68s、`ace-aac-bridge` 13 / 1.29s，条件排除 16，驱动 59.32s）。AC-01～04 转第六轮独立复审。

**2026-12-31 · stage: review · 第六轮独审 `needs_fix`。** [第六轮独审](../reviews/plan-1535.md#round6) 核 `6953a64168`：原 F-08a/c 及 F-08b 原始复现已闭合，8 组套件与固定组（277/277）全通过；对抗探针发现四项遗漏（F-09a：`return x.move` 误豁免；F-09b：同调用 `str`+隐式 `Str` 移动同根；F-09c：`ctor-expr` 与 `array-lit`；F-09d：含资源记录隐式移动）。进入追加授权第 3 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v15）。** `plan-1535-dev@ef5196a7fe4d5fb64e0849699a650b2fd25b0b52`（已变基至 `master@30d29bbbbf`，与 `plan-1533-dev` 逐提交一致）。共享修复 `63f3ae19bb` 传入 `types` 表并引入通用 `type_moves_on_value`，移除 `is_direct_return_expr` 豁免，补齐同调用 `moved_reqs`、`ctor-expr`、具名位置构造器 `named-arg`、`array-lit`/`auto-array-lit` 与集合修改接收者；1535 专测 `accef7d04c` 在 `combined.py` 新增 13 项 F-09a/b/c/d 回归与普通记录正控（共 67 项 + 4 恢复 / 原生 18 项）。
- 编译器指纹 `77f075d0623845ecd0ecb7a5c1523f3c96debf2bed6ad5005f9e463bd2099484`；`core_hir.at` 523,970 B ≤ 524,288 B；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair13/sdk`, `1c38acc368fb…`）与 Gen2 SDK（`gen2-13/sdk`, `6b1e0f1c865c…`）8 组全通过：`replay` 6.86s / 5.54s、`--native` 2.39s / 1.96s；`regression` 5.69s / 4.17s、`--native` 3.05s / 2.36s；`receivers` 3.85s / 2.97s、`--native` 1.39s / 1.11s；`combined` 6.61s / 4.87s、`--native` 1.32s / 1.05s（均 ≤ 10s）。
- B4 full（`$P/b4-13`）通过且校验有效（`all_passed=true`, `valid=true`，报告 SHA-256 `f2c92b22902da16c64ade145624149cfaf03cabe473663c6517ebfa26307423e`，错放行/存活分配/外部调用/RACE/project.rs 均 0）。
- M4 生成回放 2+6 组、M7 闭包 6/6（130.70s）、Spark 集成 `spark_gen1` 5/5（8.46s）+ `spec_param_hir` 4/4（1.49s）均通过。三代自举 `$P/v15/m7-c1`（大核 `5-9`，2659.62s，收据 SHA-256 `bdc826123ec6bafbbd893b6b7d05167677232ec140bf7f99e15e5b3a632f25a5`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP 57+26、1338 8+7+6 均通过；Gen2=Gen3 编译器 SHA-256 `08ce4b044cb55d21df1e1241f90528e3d80b2a16dece7e3bc0f16bcbc268ea48`、Boot SHA-256 `f77c9e918286335d7a5c2b4f8f382323a45a3961711ae0ed265ae3d3ed01a63b`（与 1533 跨树字节一致）。
- 固定组 `$P/final13-run`：**281/281 通过**（`ace-aac-frontend` 167 / 36.55s、`ace-aac-gen1` 88 / 15.66s、`ace-aac-syntax` 13 / 2.53s、`ace-aac-bridge` 13 / 1.12s，条件排除 16，驱动 55.92s）。AC-01～04 转第七轮独立复审。

**2026-12-31 · stage: review · 第七轮独审 `needs_fix`。** [第七轮独审](../reviews/plan-1535.md#round7) 文档提交 `plan-1535-dev@800c02361e7ed023b24820b6cb05c8783e5c0747` 核 `ef5196a7fe4d5fb64e0849699a650b2fd25b0b52`（基面 `30d29bbbbf`）：原 F-01～F-09 已全部闭合，8 组专测（≤ 5.55s）、B4 full、三代自举与固定组 281/281 全通过；176 项双 SDK 对抗探针新发现三项独立遗漏（**F-10a**：同调用双隐式 `Str` 移动 `foo2(s, s)` 漏检；**F-10b**：`verify_base.at::verify_initialization` 仅对 `OP_MOVE` 置已移动，未覆盖 `CALL`/`RECORD_NEW`/`VARIANT_PACK`/`FIELD_SET`/`LIST_PUSH`/`LIST_SET`/`LIST_INSERT` 后的非 `OP_MOVE` 移后使用；**F-10c**：单参 `take(expr)` 解析为 `take-atom` 绕过 `binding.at::map_call` 与 `bound_group`）。SD-01/SD-02 暂缓签核。用户再授权最多三轮修复，本轮为再追加授权第 1 轮。

**2026-12-31 · stage: work · T-02～05 冻结（v17，含 v16 首败）。** `plan-1535-dev@c00dd9e0638985e67c8a422e9ba133b7cc319327`（已变基至 `master@24738e7fe6`，与 `plan-1533-dev` 逐提交一致）。共享修复 `e2f18be1b5` 闭合 F-10a（`resources.at::bound_group` 允许两项 `moved_reqs` 同根报 `verify.mut-conflict`）、F-10b（`verify_base.at::verify_initialization` 接入 `apply_instruction_moves` 跟踪 `CALL`/`RECORD_NEW`/`VARIANT_PACK`/`FIELD_SET`/`LIST_PUSH`/`LIST_SET`/`LIST_INSERT`/`CALL_CLOSURE` 隐式移动）与 F-10c（`binding.at` 与 `resources.at` 接通单参 `take-atom`）；1535 专测 `351ca8cbe5` 新增 `tests/m9/product/1535/implicit_moves.py`（39 项日常 + 6 项原生回归与正控）。
- **v16 首败与修复。** 冻结前 v16（`0b55762c0a`）Debug 10 组全通过，但三代自举 `$P/v16/m7-c1` 中 Gen1 在 `legacy.99_plan231.001_nested_mutfn` 报 `trap:Budget`（645 PASS / 103 named_gap，而 Gen2/Gen3 均为 646/102）。`c00dd9e063` 在 `verify_base.at` 增加标量快路径、按槽位缓存 `slot_moves_cached` 与复用 `param_range`，并在 `binding.at`/`resources.at` 消除热路径多余 `kind_is` 扫描；v17 完整重跑全部门禁通过，无回归。
- 编译器指纹 `896415715e0639a1a2205dba8a837512af760a9be43aa0fc00cdc6edf6b0c2f8`；`core_hir.at` 523,970 B ≤ 524,288 B；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair15/sdk`, `3903a17c5ab1…`）与 Gen2 SDK（`gen2-15/sdk`, `a0775f2d96a5…`）10 组全通过：`replay` 6.82s / 5.71s、`--native` 2.55s / 2.12s；`regression` 5.63s / 4.19s、`--native` 3.17s / 2.60s；`receivers` 3.89s / 2.97s、`--native` 1.46s / 1.22s；`combined` 6.23s / 4.95s、`--native` 1.40s / 1.14s；`implicit_moves` 2.24s / 2.04s、`--native` 0.34s / 0.35s（均 ≤ 10s）。
- B4 full（`$P/b4-15`，同字节 `plan-1510/prep/aa2r/aa2r`）通过且校验有效（`valid=true, errors=[]`，报告 SHA-256 `78e693d92d997e6c4188ebcaa9ccd509cddf93ab4c1abb8eb7f2c3199561649e`）。
- M4 生成回放 2+6 组、M7 闭包 6/6、Spark 集成 `spark_gen1` 5/5（8.07s）+ `spec_param_hir` 4/4（1.39s）均通过。三代自举 `$P/v17/m7-c1`（大核 `5-9`，2625.89s，收据 SHA-256 `8baa14cdc976852eeded9a72c13e21406488ff3c78d53c25a7d045777246ffb8`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP、1338（142/8/133/1/1）均通过；Gen2=Gen3 编译器 SHA-256 `7841032aed37d1f78f4ebfcd620ba133ae08e4d0a498248646f0135bd4c96336`、Boot SHA-256 `3a8992fe24902a86400cd8772ab2dd6a5cf343590a62a20c0c86073b5b4a3262`（与 1533 跨树字节一致）。
- 固定组 `$P/final15-run`：**281/281 通过**（`ace-aac-syntax` 13 / 2.68s、`ace-aac-gen1` 88 / 16.22s、`ace-aac-frontend` 167 / 36.52s、`ace-aac-bridge` 13 / 1.17s，条件排除 16，驱动 56.64s）。AC-01～04 转第八轮独立复审。

**2026-12-31 · stage: review · 第八轮独审 `needs_fix`。** [第八轮独审](../reviews/plan-1535.md#round8) 文档提交 `plan-1535-dev@0dc8a5cbb5`（原 `1c0d86b949`）核 `c00dd9e063`：原 F-10a/b/c、10 组套件、B4、三代与固定组 281/281 全通过；130 项对抗探针发现三项局部遗漏（**F-11a**：`verify_base.at::lane_is_owned` 未对所有变体直接判拥有，致纯标量载荷枚举/Option/Result 隐式移动漏检；**F-11b**：`call_param_moves_arg`、`call_closure_instruction` 与 `resources.at` 漏闭包形参/调用移动与活动视图冲突；**F-11c / F-11d_07**：`desugar_source.at::collect_mut_param_calls` 与 `rewrite_mut_groups` 漏 `take-atom`，且未被 `desugar_mut_params` 改写的非 void 循环/返回记录 `mut` 形参静默丢写回）。进入再追加授权第 2 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v18）。** `plan-1535-dev@71c74a97e6b914781b978dc0e87834c526e9dd3e`（已变基至 `master@de0c8ac339`，与 `plan-1533-dev` 逐提交一致）。共享修复 `177359b4ec` + `71c74a97e6` 闭合 F-11a（`verify_base.at::lane_is_owned` 对 `closure`/`list`/`option`/`result`/`enum` 直接返回 1）、F-11b（`call_param_moves_arg`、`call_closure_instruction`、`create_closure_instruction` 移交捕获及 `resources.at` 闭包形参与 `lambda-expr` 捕获活动视图检查）、F-11c（`desugar_source.at`、`resources.at`、`core_hir.at::discarded_call` 接通 `take-atom` 的 `mut` 写回与 `resources` 快照）及 F-11d_07 / F-07b（`verify_base.at::check_instruction` 改写后拒绝向 `parameter_slot()` 的 `FIELD_SET`，配合 `core_hir.at` `control==15` 保留改写前快照并保留 `before_rewrite` 兼容 `m9_1533_trace`）；1535 专测 `d005f686fc` 将 `tests/m9/product/1535/implicit_moves.py` 扩至 71 项（含 11 项原生正控）。
- **首败记录（已复跑闭合）。** `v18/m7-c1` 初次误设 `ACE_LINUX_ELF_LINKER=/usr/bin/ld`（GNU ld）致 1093 Rust 静态库两例（`rust-length-not-strlen`/`rust-empty-value`）触发 65536 B stdout 上限（644 PASS / 2 adapter_error）；改回 rustup `ld.lld`（`d15019606d78…`）于 `$P/v18b/m7-c1` 全通过。初次 `pair16/gen2-16` SDK 误打包 `plan-1510` 旧版 `aav` 致 B4 `m7_aav_full_diff` 两例 `m9_1537_*` 失败；换用现行 post-1537 `aav`（`960613f0b71a…`）重建全部 SDK 后全量重跑通过。
- 编译器指纹 `654e3aba98e3ca21dfd08ab6dea4c3811fa81f73eb4ae45bf21b786fd184cc0a`（三路一致）；`core_hir.at` 524,184 B ≤ 524,288 B，`desugar_source.at` 427,379 B；CLI 单测 4/4、依赖隔离（0 违例）与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair16/sdk`, `0f983e8189d8…`）与 Gen2 SDK（`gen2-16/sdk`, `213673ac1faa…`）10 组全通过：`replay` 6.70s / 5.40s、`--native` 2.44s / 1.98s；`regression` 5.54s / 4.24s、`--native` 3.09s / 2.47s；`receivers` 3.81s / 2.97s、`--native` 1.39s / 1.15s；`combined` 6.28s / 4.81s、`--native` 1.31s / 1.04s；`implicit_moves` 4.00s / 3.26s、`--native` 0.46s / 0.36s（均 ≤ 10s）。
- B4 full（`$P/b4-16`，同字节 `plan-1510/prep/aa2r/aa2r`）通过且校验有效（`valid=true, errors=[]`，报告 SHA-256 `5f4ccfbb688b7019ce86a01a7832e74661c37e62b1aa0b9e8cf2beeacab34a14`）。
- M4 生成回放 2+6 组、M7 闭包 6/6（132.28s）、Spark 集成 `spark_gen1` 5/5（2.73s）+ `spec_param_hir` 4/4（0.81s）均通过。三代自举 `$P/v18b/m7-c1`（大核 `5-9`，2663.55s，收据 SHA-256 `14c381eed9c91a8bb38edd0c7c11cc424bd4595c4d36a0bf00daacf2bf54f9b7`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP、1338（142/8/133/1/1）均通过；Gen2=Gen3 编译器 SHA-256 `3ae983a7f1c321509a1b30f3c9da9c070309748515777ec4f1e07cead589ada8`、Boot SHA-256 `1d37c4db509d25afde6923a65659c2bcae13f9fa95e35e9274385f217ac2fd97`（与 1533 跨树字节一致）。
- 固定组 `$P/final16-run`：**281/281 通过**（`ace-aac-syntax` 13 / 2.58s、`ace-aac-gen1` 88 / 15.80s、`ace-aac-frontend` 167 / 36.56s、`ace-aac-bridge` 13 / 1.18s，条件排除 16，驱动 56.17s）。AC-01～04 转第九轮独立复审。

**2026-12-31 · stage: review · 第九轮独审 `needs_fix`。** [第九轮独审](../reviews/plan-1535.md#round9) 文档提交 `plan-1535-dev@fdbacc44ea`（原 `be6372c559`）核 `71c74a97e6`：原 F-11a/b/c/d_07、10 组套件、B4、三代与固定组 281/281 全通过；113 项双 SDK 对抗探针发现三项局部遗漏（**F-12a**：闭包调用同调用兄弟 `str` 视图与 `Str` 移动冲突未检；**F-12b**：`closure_callee_param_chain` 取首子节点而非 `pf` 致字段/嵌套字段/列表下标闭包调用绕过活动视图检查；**F-12c**：`verify_base.at` 未跟踪拥有载荷 `variant_project_instruction()` 的二次移出）。进入再追加授权第 3 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v19）。** `plan-1535-dev@37b756ac144cdaa8c1cd6d3f8acae8b3336a6047`（已变基至 `master@19f4b125e1`，与 `plan-1533-dev` 逐提交一致）。共享修复 `94ab377cdd` 仅改 `resources.at` 与 `verify_base.at`（`core_hir.at` 与 `desugar_source.at` 零新增字节）：优先读 `facts[pf]` 解析字段/下标/IIFE 闭包调用签名（F-12b）、新增 `check_sibling_arg_conflicts` 拦截同调用兄弟视图/双移冲突（F-12a，并使 `Pair(s, s)` 提前在 `verify.mut-conflict` 精准报错）、在 `verify_base.at::verify_initialization` 引入 `payload_moved` 位图对齐 `av-core/src/ownership.rs:1993-2025`（F-12c）；1535 专测 `9701ffbe85` 将 `tests/m9/product/1535/implicit_moves.py` 扩至 89 项（含 13 项原生正控）。
- 编译器指纹 `6675e8253e464843df5bdb1be51893bfd99675a1fd7e570630b28f084bf297d3`（三路一致）；`core_hir.at` 524,184 B ≤ 524,288 B，`desugar_source.at` 427,379 B；CLI 单测 4/4、依赖隔离（0 违例）与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair17/sdk`, `ea33363d89ea…`）与 Gen2 SDK（`gen2-17/sdk`, `8cb108df4b71…`）10 组全通过：`replay` 8.43s / 5.46s、`--native` 2.70s / 2.03s；`regression` 6.44s / 4.11s、`--native` 3.54s / 2.46s；`receivers` 4.31s / 2.96s、`--native` 1.50s / 1.19s；`combined` 8.11s / 4.87s、`--native` 1.57s / 1.04s；`implicit_moves` 5.54s / 3.94s、`--native` 0.59s / 0.38s（均 ≤ 10s）。
- B4 full（`$P/b4-17`，同字节 `plan-1510/prep/aa2r/aa2r`）通过且校验有效（`valid=true, errors=[]`，报告 SHA-256 `7bd3a10acbd782070ba09544d77b93ad8371e3f18b5eca63dab2bdb9fb6e9c3a`）。
- M4 生成回放 2+6 组、M7 闭包 6/6（132.71s）、Spark 集成 `spark_gen1` 5/5（2.74s）+ `spec_param_hir` 4/4（0.82s）均通过。三代自举 `$P/v19/m7-c1`（大核 `5-9`，`ld.lld`，2674.80s，收据 SHA-256 `52d9177384effbff592f9349bec9f4d59266896bfc4f8626f214c6bdcb6afcc0`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），12 探针、AMP、1338（142/8/133/1/1）均通过；Gen2=Gen3 编译器 SHA-256 `e579c2ddc3eb1b67481fe186d25acbb074892e2cb1f2f07b32e78c91b12452b9`、Boot SHA-256 `310cb82ce058ffcccbe4bffb38789871b2da4d658373cc6294bb8faca21dc956`（与 1533 跨树字节一致）。
- 固定组 `$P/final17-run`：**281/281 通过**（`ace-aac-syntax` 13 / 2.67s、`ace-aac-gen1` 88 / 15.98s、`ace-aac-frontend` 167 / 37.51s、`ace-aac-bridge` 13 / 1.16s，条件排除 16，驱动 57.37s）。AC-01～04 转第十轮独立复审。

**2026-12-31 · stage: review · 第十轮独审 `pass`。** [第十轮独审](../../reviews/plan-1535.md#round10)（`plan-1535-dev@b4c4ef3221` → 等价 `45ff8623da`）核 `37b756ac14`：AC-01～04 与 SD-01/SD-02 全部通过，13/13 SDK 套件 ≤ 6.35 s，97 项四路双 SDK 对抗探针 0 误放行、0 Gen2/Debug 差异，F-12a/b/c 全部闭合。

**2026-12-31 · stage: merge · `landed` / `canonical_verified` / `archived`。** 与 PLAN-1533 联合快进合入 `master@4a92bb82f2636f0528c67d39f6a9368cdefb22f7`（74/74 `range-diff` 全等，`diff --check` 与 `aace-module-dependencies.py --check --check-m8-isolation` 通过）。SD-01/SD-02 已落地 [aac-complete-semantics.md](../../specs/auto-ac/aac-complete-semantics.md) 与 [aac-mir-lowering.md](../../specs/auto-ac/aac-mir-lowering.md)，交付报告 [plan-1535.md](../../reports/plan-1535.md)，`D-1535-06`、`D-1533-02` 及 `D-1529-01` 同步部分已关闭，`D-1535-01`～`05` 维持 OPEN；路线图已更新并归档至 `docs/plans/archive/`（`5edc6a09c0`）。

**2026-12-31 · stage: merge · `cleaned`。** 守卫检查通过（零未提交改动、零符号链接、74/74 提交全落主）。移除专树 `/home/zpm/autostack/.wt/lang-1535/{auto-lang,auto-parser,auto-down}`（3.125/0.011/0.029 s）及空组目录，删除已合入分支 `plan-1535-dev`（`4a92bb82f2`）；清理 `/home/zpm/autostack/plan-artifacts/plan-1535` 共 255,722 文件 / 36,633,801,029 B / 0 符号链接（9.325 s，完成于 `2026-12-31T19:11:16+08:00`），并更新 `plan-artifacts/.retention/policy.json` 为 `deleted`。本案编号非整十，不单独触发周期全量批量回归。

## 10. 待澄清事项

T-01 由 1535 与 [1533](1533-m9-generic-parameter-ownership.md) 执行人核裸实参传 `move` 形参的既有语义，按具体声明、所有权合同和真实调用指令锁定 V-06。若不足以裁决，交语言负责人确认最小差异，暂缓依赖该结论的实现。运行值或中止本身均不能决定合法性。
