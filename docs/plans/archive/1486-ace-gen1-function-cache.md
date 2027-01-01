---
plan_id: PLAN-1486
status: done
feature_name: ace-gen1-function-cache
author: [Codex]
created_at: 2026-12-26
updated_at: 2027-01-02
plan_revision: 2
priority: P1
depends_on: [PLAN-1485]
supersedes_spec_components: [docs/specs/auto-ac/mir-native-cache.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/mir-native-cache, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1486] AACE · 跨 Bridge 请求复用已验函数对象与精确失效

## 0. 变更摘要

**调整，r2 待确认。** 既有编号与文件名保留。将函数级复用移到 AACE 自举和工程构建的 Spark 集合对象路径。只有上层未跳过本次请求、发射器真的少编函数且链接器消费了对应对象，才计函数命中。

## 1. 目标

降低工程函数体编辑、重开和撤销成本，另报编译器重建。独立验证命中、精确失效、冷建等价、失败后恢复以及多付的键计算、校验、磁盘和常驻内存代价。

## 2. 架构方案

宿主核配置与工具，显式授权实验私有库 → Bridge 校验当次 ABC、能力、入口及全部单元 → 为可证明独立的集合函数推导对象键 → 校验命中载荷或按原路发射 → 原序组装 AR01 → 宿主验当前响应并链接、运行。每个请求重建 wrapper、shim 和支持对象。

## 3. 技术栈

Spark Linux ARM64、Auto AAC、Rust Bridge、Cranelift、BLAKE3、ELF64 AArch64、LLD。只在 auto-lang 的隔离实验启用，保持 AQ01/AR01、SDK 格式、公开模式、认证、RACE 默认与 M8.5 验收不变。

## 4. 需求分析与背景调查

[Design 85 §3](../design/85-aace-native-optimization.md#bridge) · [分案顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [规范总览](../specs/overview.md) · [单元缓存](../specs/auto-ac/mir-native-cache.md) · [服务契约](../specs/auto-ac/aac-service-boundary.md) · [M8 SDK](../guides/m8-aace-cli-and-sdk.md)

- 在 `master@2753f8ddfe`，`tests/aac-gen1/src/bin/gen-next.rs::run_for_target` 可命中 stage1 ABC、已验 seed 或 stage2 整包。`crates/auto-lang-ace-host/examples/m8-aace-cli.rs::invoke_sdk_bridge` 对 build 用单次 worker 并核响应分段。其 `AaceCacheNamespace` 目录存在不能证明函数对象曾被消费。
- `crates/av/src/cache.rs::split_units` 重映射类型、常量和调用签名，携带全局表及能力。`crates/aac-bridge/src/execution.rs::spark_collections_objects` 还传入语言错误开关和调度目标表。`crates/native/src/cache.rs::CoffMeta::for_unit_elf_target` 绑定固定 flags 和运行库标签，旧 `mn-elf 1` 不足以描述本案。
- 接 [1485](1485-ace-native-emission-reuse.md) 的实际发射与准入证据。若 1485 全部否决，使用已验逐单元原路。沿 1520 负载和 1521 的身份要求，按 1491 实际结果绑定规则或明确关闭。与 1488、1489 串行变更同一循环，不动 1483、1490。

## 5. 详细设计

1. **先算可省上限。** 追整包未命中后的逐函数变更集、依赖扇出、可复用函数的发射时间。按同版原路、空库、热库、强冷分别计量。先冻结 1520 的样本、D 主指标、磁盘容量、单项和累计读写预算。
2. **隔离访问。** 仅可信父进程在实验入口显式指定本案 `$P` 下受管私有根及期望生产者。拒绝从用户程序、AQ01、环境默认值或陌生目录取得对象。工程和自举按用途隔离。先验证授权、ABI、所有输入和单元，含托管模式两种不同布局条件。不能依赖 1485 已保留某种复用。外部 provider、标量、CT、非 Spark 通道不尝试命中。
3. **对象键。** 由当前已验单元复算 owner、逻辑符号、函数体、签名、类型与常量、布局、调用接口、重定位目标、平台导入及全局表。绑定 MIR 语义与编码版本、规则版本与参数及变换结果、实际读到的调度表、错误模式、权限、目标和 ABI、CPU、有效 ISA、分配器、编译工具、运行库和调试策略。签名外读到的被调体也纳入。只有证明函数对象不读时才可排除 nonce、跨度等字段。工具与 SDK 身份独立于用户编辑。整源、完整 ABC 与请求摘要仍核当前绑定，不把它们一律塞入函数键。缺事实不复用。
4. **存储和发布。** 先核现有 ManagedStore 的分页、校验和冲突处理可否在净仓服务中复用。使用独立版本及命名空间，不重释旧键。由可信生产记录绑定键和对象摘要，核页、长度、符号、导入、ELF 机器号 183 与 RELA。先确认 `crates/av/src/elf_admission.rs::check_elf_unit` 覆盖真实集合对象。不能证明相容的载荷不缓存，不放宽既有校验。仅校验 ELF 结构不足以证明语义。
5. **消费与故障。** 复用同一份已核字节，经 `append_object` 送完整 AR01。宿主核本轮请求 ID、请求摘要、响应、逐段摘要及实际交给 LLD 的对象。候选仅写私有暂存，成功后原子发布，冲突不覆盖有效映射。可恢复坏件须拒用并隔离，按原路重建，复核下一次重开命中。取消、超限和写失败不发布半套结果，清理暂存及活引用。禁用缓存后原路可用。向 1488 交释放边界，向 1492 交各层命中、失效和回退数据，更新路线。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/mir-native-cache.md | 保持原 Linux 单元域。若采用，增列 Spark AACE 集合对象实验域的身份、失效、强冷和恢复 | 隔离旧键，防止错件消费 | AC-01、AC-02、AC-03 |

若否决，复审记录 SD-01 不适用并清空相应影响字段。

## 6. 测试设计

全部待执行。按 [M8 指南 §3](../guides/m8-aace-cli-and-sdk.md) 和 1520 在本案 `$P` 独立复建。显式指定同版 Bridge、已准入父代及各轮独立绝对路径。实验组的 gen-next 由驱动另传 1520 拟设的 `--experiment-parent "$RECEIPT"`。T-02 拟加 `crates/aac-bridge/tests/conformance.rs` 的 Spark 对象用例，T-03 拟为 `scripts/aace_native_cycle.py` 加 `cache` 套件。保留 `gen-next --no-cache` 作为全层冷建，预置热函数库并核实际零读取、零写入。函数热测仅在独立实验中禁用 seed、stage1 和 stage2，留下函数库，另测上层实际命中。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 · AC-01 | 新增集合工程以 caller 调 helper 和独立旁支。显式 `--ace-impl=auto build --verify-run`，空库、跨进程重开、同宽只改 helper 常量、撤销、强冷 | 真实 hosted 入口，预期 42→43→42。非内联且接口与其他有效依赖未变时，编辑重发 1、撤销重发 0。热命中禁调 CLIF 和机器码的探针通过，强冷必触发。逐个比对链接输入 |
| V-02 · AC-01 | 合法改签名并改 caller，另投错签名、换模式、改规则、换 SDK、缩权、改调度表及全局布局。再用 `gen-next --target linux-arm64 --compiler-entry` 编译 Compiler | 按独立手写依赖表核失效。非法调用和越权仍按原阶段拒绝，无缓存写入。另去掉 --compiler-entry 冷建 Boot 并核 `expected_boot_reduction()`。子编译器实编 42 探针，按实际受影响集合计数，不套用三函数数字 |
| V-03 · AC-02 | 更换同名函数体、页、导出、机器号、RELA 或整份旧响应，模拟并发同键冲突、取消、磁盘满、容量淘汰 | 首读不消费错误对象。旧良品可运行，恢复后强冷等价并再次命中。冲突、清理和淘汰可追踪，半成品不可见 |
| V-04 · AC-03 | 1520 原工程、集合工程和自举，分别跑编辑成功、准确拒绝、撤销、重启、批量 | 对照当次冷建的 ABC、诊断首错、ELF 行为与清理。分层列全量、可用、查询、命中、拒绝、重发、实链数和净耗时，整包命中时不计函数命中 |

~~~bash
cargo test --offline --locked -p ace-native --test spark_object_1390 -- --test-threads=1
cargo test --offline --locked -p ace-aac-gen1-conformance --bin gen-next stage2_cache_roundtrip_and_tamper_rejection
cargo t ace-native ace-aac-bridge ace-aac-gen1 ace-facade
python3 -B scripts/aace_native_cycle.py --suite cache --root "$P"
~~~

旧对象和整包用例仅核兼容。按实际触面追加 `cargo t auto-host-runtime` 或 `cargo t ace-av ace-spark-av`。核真实选中数，平台排除和工具受限分列，不计通过。

## 7. 验收标准

- **AC-01 · work** V-01/02 证明真实 AACE 编辑复用、失效和重启。分母无缺失，函数命中与实际跳过、消费逐个一致，合法配置和权限不串用。
- **AC-02 · work** V-03 坏件消费、越权和错误发布均为零。下一次真实重开与强冷行为一致，无未解释写入或资源残留。
- **AC-03 · work** V-04 按[门槛 D](../design/strategy/v06-ace-performance-roadmap.md#gates)核同版 A/A 噪声。成功编辑 P90 或峰值降 ≥15%，另一项和冷建各退 ≤5%。另报批量、磁盘和拒绝尾部。上限不足时复验原路和定量否决，未执行的候选专属检查显式列不适用。缺证或正确性失败不能作否决。
- **AC-04 · review** 独立复核实际跳过与链接载荷、负控灵敏度、恢复、遗漏、债务、警告、格式与 SD-01。
- **AC-05 · merge** 冻结受影响组并集和真实消费者复验，记录执行、排除、分段时间、提交与清理结果。

## 8. 执行步骤

r2 确认后从 Spark 已验 `master` 建 `~/autostack/.wt/lang-1486/auto-lang`、`plan-1486-dev`。登记 `$P=~/autostack/plan-artifacts/plan-1486` 及任务，簿记留主检出。

- [x] T-01 work · 接 1485。在 `execution.rs` 与 `gen-next.rs` 复核准入、整包命中和可省上限，冻结 V-01～04、容量与 D，AC-01/03。
- [x] T-02 work · 接 T-01。在 `cache.rs`、`collections_lower.rs` 和 Bridge 核 §5 键、域、真实对象及失效表，V-01/02，AC-01。
- [x] T-03 work · 接 T-02。串接 `m8-aace-cli.rs`、`gen-next.rs`、Bridge 实验和链接，实测 V-01～03，AC-01/02。已证上限不足时 T-02/03 仅核否决依据与原路。
- [x] T-04 work · 接 T-03。执行 §6 适用组与 V-04，核关闭与恢复，决定保留范围，AC-01～03。
- [x] T-05 review · 接 T-04。同树独立复核冻结提交、故障和成本归因，AC-04。
- [x] T-06 merge · 接独立通过。执行 AC-05、核批量到期，合回 master、更新路线、报告及适用 Spec，归档，守卫 clean 后清理专树与材料并对账。

## 9. 复审记录

- `stage: new` · `PLAN-1486 r1` · `outcome: pass`（草案编制）· `next: work`（当时待确认及前置满足）。原快照 `00e2119348`，调查基面 `595d7013f1`。原批获确认，未执行、未复审，无性能结论。旧路径停止调度。
- `stage: new` · `PLAN-1486 r2` · `outcome: pass`（仅编制）· `next: work` 须先确认 r2 并核 1485 结论。用户已决定转向 AACE，本案未获实施授权。确认时登记批准快照。
- 2027-01-02 · `stage: work` · `PLAN-1486 r2` · `executing` · T-01。承接 PLAN-1485 归档结论（`master@d78b60f27e`，4,137 单元实测 Cranelift `define_function` 占 Bridge 发射 93.01%，维持原路逐单元发射）；从 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1486/auto-lang`（分支 `plan-1486-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1486` 并登记 `.retention/policy.json`。
- 2027-01-02 · `stage: work` · `PLAN-1486 r2` · `execution_done` · T-01～T-04（冻结提交 `plan-1486-dev@47a49a888b`）。在 `crates/aac-bridge/src/fn_cache.rs` 实现隔离域 `aace-spark-coll-fn-elf/1` 函数级 ELF64 `.o` 缓存（全量准入优先含托管双参布局、账本 + `check_elf_unit(..., 183, Some(sym))` + 导入校验、坏件零消费隔离重建、原子 `persist_noclobber` 发布、容量淘汰与 `forbid_emit` 跳过探针），串接 `m8-aace-cli.rs`、`gen-next.rs`、`SD-01`（`mir-native-cache.md`）与 `--suite cache`。Spark `cpu15-18` 端到端实测：4,137 单元 `compiler-1` 热命中 `4,137/4,137`（`forbid_emit=true` 零发射），Bridge **`65,919 → 9,515 ms`（-85.57%，省 56.40 s）**、整链 **`378.91 → 322.11 s`（-14.99%）**、单件篡改拒用重建 `4,136/1`、四份 ELF 逐字节一致（`76c548ea...`）；`boot-1` 160 单元热命中 `160/160`、`--no-cache` 零读写；D 2 模块 CLI 证实 `clean(0/2)→reopen(2/2)→body(1/2)→undo(2/2)→sig(0/2)→cold(零IO)` 逐字节一致（同时诚实归因短进程自哈希 130 MB debug Bridge 约 +2 s 开销，待 PLAN-1586 常驻会话消除）。交付 T-05 独立终审。
- 2027-01-02 · `stage: review` · `PLAN-1486 r2` · `verdict: pass`（[docs/reviews/plan-1486.md](../reviews/plan-1486.md)，合入后 `be4c6f38f9`）。
- 2027-01-02 · `stage: merge` · `PLAN-1486 r2` · `done` · fast-forward 合入 `master@be4c6f38f9`（含 `SD-01`），发布 [docs/reports/plan-1486.md](../reports/plan-1486.md)，更新专项路线与 Design 85，归档至 `docs/plans/archive/1486-ace-gen1-function-cache.md`，并完成专树、分支与材料目录守卫清理。

## 10. 待澄清事项

T-01/02 由 Bridge 和缓存负责人核可信生产者、对象格式及净仓依赖。无法证明身份或需要改变公开协议时，在改动前提出具体缺口并另行裁定。不得靠跳过验证、扩容或引入 RACE 源码前端实现复用。
