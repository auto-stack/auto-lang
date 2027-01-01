---
plan_id: PLAN-1583
status: done
feature_name: aace-collections-codegen-fastpath
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1562]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1583] AACE 托管集合代码生成减桩：标量快路径与叶函数免帧

## 0. 变更摘要

**r1 编制完成（2027-01-01，冷编译与单次缓存未命中加速，紧接 PLAN-1562）。** PLAN-1561 + PLAN-1562 将 76 模块 AAC 自编译由 `1,477.9 s` 压降至 `643.4 s`（`-56.5%`）后，Spark 100 Hz 采样（`parse76_arm-B.tsv`，31,578 样本）显示：**剩余 CPU 自耗时的 52.9% 集中于 Cranelift 对托管集合函数无条件发射的 C-ABI 运行库调用**——`mn_coll_frame_leave`（**24.51%**）、`mn_coll_share`（**15.24%**）、`mn_coll_frame_open`（**13.14%**）。源码核实 `crates/native/src/collections_lower.rs:860-988` 对每个函数（含纯标量叶函数）都发射 `mn_coll_frame_open`/`mn_coll_frame_leave`，且对每个非所有权标量参数与返回值（`I32`/`I64`/`Bool`/`Float`）都调用 `mn_coll_share`。本案在严格保持语言语义、错误/资源/泄漏守卫与 ABC 零改动的前提下，实施标量槽位直接读写与可证明无托管帧需求叶函数的免帧降级，将全量冷编译与单次 cache-miss 编译成本压降 **≥35%**。

## 1. 目标

在不改变任何语言语义、所有权/借用/释放计数、语言错误传播（`lang_err` / `Invoke` / `LangFail`）、资源限制陷阱（`-22`）及 ABC 格式的前提下，消除托管集合发射器对标量值与无托管分配叶函数的冗余运行库调用，使：
1. 76 模块全仓自编译 `B_AB/s_project` 在 PLAN-1562（`643.4 s`）基础上再降 **≥35%**（超噪声底，RSS 增幅 **≤+5%**）；
2. 中等工程 `M_AB/aac`（`auto-parser-auto`）再降 **≥30%**，同时所有由 AACE 编译出的用户原生程序同步受益；
3. 100 Hz 画像证实 `mn_coll_frame_open + mn_coll_frame_leave + mn_coll_share` 合计自耗时占比由 `52.9%` 显著下降（≥50% 样本消减）。

## 2. 架构方案

仅改动 AACE 原生集合发射器（`crates/native/src/collections_lower.rs` 及配套静态布局/分析辅助，不动 RACE、不动 ABC 格式、不放宽任何运行时所有权检查）：
1. **标量值直接读写（替代 `mn_coll_share`）**：审计 `crates/collections-runtime` 细胞内存布局（tag + payload 宽度与初始化约定）。参照 `collections_lower.rs:882-890` 对 `StrView`/`RecordView` 已采用的直接 `load/store` 先例，对 `MirType::{I32, I64, Bool, Float, Char, Unit}` 等无堆所有权的纯标量参数入口（L901）、返回值出口（L978）及槽位拷贝，生成内联 Cranelift `load/store`（保持细胞 tag/payload 位图与 `mn_coll_share` 100% 等价），消除外部 C-ABI 调用与寄存器溢出。
2. **静态叶函数免帧分析（跳过 `mn_coll_frame_open` / `mn_coll_frame_leave`）**：在 `collections_lower.rs` 发射单函数前执行确定性静态判定 `needs_managed_frame(m, f, lang_err)`：当且仅当函数同时满足 (a) `lang_err == false`（无语言错误展开槽）、(b) 全部参数、局部变量与返回值均为纯标量且不取细胞地址传给任何 `mn_coll_*` 堆分配/容器/所有权原语、(c) 不含可能触发 frame sweep 的调用/捕获/调度指令时，直接用 Cranelift 本地 `StackSlot`/SSA 值承载槽位，**零发射 `mn_coll_frame_open` 与 `mn_coll_frame_leave`**。任何含容器、字符串、记录、闭包、调用托管函数或 `lang_err` 的函数一律走原托管帧路径（fail-closed 保守判定）。
3. **托管帧热点减负（针对仍需帧的容器读函数）**：核实 `mn_coll_frame_leave` 扫描空槽成本与热路径只读 `List`/`Array` 参数 `mn_coll_share` 是否存在冗余（例如只读非逃逸视图借用计数），按 T-01 实测占比决定是否纳入或保持保守。

## 3. 技术栈

Spark Linux ARM64、Rust `ace-native`（`crates/native/src/collections_lower.rs`）、`ace-collections-runtime`、Cranelift、AACE `aac-bridge` 与 `gen-next`，禁止改动 RACE 前端或公共 ABI。

## 4. 需求分析与背景调查

[Design 85 §3](../design/85-aace-native-optimization.md#bridge) · [专项路线 §2/§4](../design/strategy/v06-ace-performance-roadmap.md#order) · [PLAN-1562 报告](../reports/plan-1562.md) · [PLAN-1521 报告](../reports/plan-1521.md)。

- **实测基线（2027-01-01，PLAN-1562 `master@d09b672ec8`）**：
  - `B_AB/s_project`：`643.42 s`（P50），`M_AB/aac`：`41.08 s`（P50），纯解析 76 模块 `343.77 s`。
  - 100 Hz 画像（`parse76_arm-B.tsv`，31,578 样本）：`mn_coll_frame_leave` `7,739 (24.51%)`、`mn_coll_share` `4,814 (15.24%)`、`mn_coll_frame_open` `4,148 (13.14%)`，三项合计 **16,701 / 31,578 = 52.89%**。
  - [专项路线 §2.2](../design/strategy/v06-ace-performance-roadmap.md#self-compile) 同时观察到同源 `apa-src` 在 Rust A2R 种子上约 `10.1 s`，在自举 Cranelift `compiler-1` 上约 `41.1 s`（约 4× 差距），主因即托管集合每函数每标量的运行库调用放大。
- **源码定位**：`crates/native/src/collections_lower.rs:860-874`（`mn_coll_frame_open`）、`L875-909`（参数循环调用 `mn_coll_share`）、`L971-987`（返回调用 `mn_coll_share` 与 `mn_coll_frame_leave`）、`L1043/1050/1706`（异常/退出路径 `mn_coll_frame_leave`）、`L2029/2259`（槽位共享）。
- **依赖与顺序**：依赖 PLAN-1562 已归档基线；排在 `PLAN-1485` 之前实施，先压低单次冷编译与 cache-miss 基线成本，后续 `1485 → 1486` 与 `1584 → 1585 → 1586` 均直接复用加速后的自举编译器。

## 5. 详细设计

1. **细胞位图等价不变量**：在 `crates/collections-runtime` 核对并固化标量细胞（`I32`/`I64`/`Bool`/`Float`/`Char`）的精确内存表示（布局、对齐、tag 字段与未初始化/零值哨兵）。任何内联标量读写必须产生与 `mn_coll_share` 逐位一致的细胞状态；若开启调试断言/泄漏计数，不得破坏 `MN-COLL` 活跃计数与 `TEST_OMIT_FRAME_FREE` 负控契约。
2. **叶函数免帧保守准入谓词 `is_frameless_scalar_leaf`**：
   - 仅当函数无 `lang_err`、所有参数与返回类型属于无所有权标量白名单、所有局部槽位均不逃逸到堆/托管调用、全部指令均为纯标量运算/控制流（无 `Call`/`CallClosure`/`Sched*`/容器操作/字符串/记录操作）时启用；
   - 保持与托管调用者完全兼容的外部函数调用约定（参数/返回仍按既有 `params[i]`/`output` 细胞指针协议读写，或仅对静态已知标量细胞做内联读写，**不修改跨函数私有 ABI**，从而保持与 1486 函数对象缓存的单元独立性！）。
3. **跨函数标量快路径（仍需托管帧的函数）**：对包含容器/调用的非叶函数，依然保留 `mn_coll_frame_open` / `mn_coll_frame_leave`，但参数入口（L901）、返回出口（L978）及指令内标量复制改走内联标量细胞读写，不再调用 `mn_coll_share`。
4. **开关与可对照性**：提供隔离的实验/环境变量开关（仅用于同版 A/B 配对与反控对比，默认行为待 V-03 达标且经独立终审后才切为默认），确保随时可与原路径做逐字节 ABC 与运行结果差分。
5. **路线与设计回填**：合入时回填 `docs/design/strategy/v06-ace-performance-roadmap.md` 与 `docs/design/85-aace-native-optimization.md`，不改变公开规范契约。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语言、ABC 或 AQ01/AR01 协议变更；仅优化 `collections_lower.rs` 内部对标量槽位与纯标量叶函数的 Cranelift 降级 | 保持跨函数细胞 ABI 与运行时所有权/错误语义 100% 等价 | AC-01～AC-03 |

## 6. 测试设计

全部待执行（立项后在专树 `.wt/lang-1583/auto-lang` 冻结命令）。新单测耗时均 `≤10 s` 且无隐式 Cargo 构建。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 细胞布局与免帧谓词单测 | `crates/native` 新增单测：核对内联标量读写与 `mn_coll_share` 对全部标量类型/边界值（0, -1, i32::MIN/MAX, i64, NaN/±0.0, bool）逐位等价；构造正例（纯标量叶函数）与 6 类反例（含 `lang_err`、含 `List` 参数、含 `Str` 局部、含托管 `Call`、含 `Invoke`、含 `TEST_OMIT_FRAME_FREE` 泄漏探针） | 正例 0 次 `mn_coll_frame_open`/`leave`/`share` 符号引用；6 类反例全部保守保留完整托管帧；泄漏计数为 0；单测 `≤10 s` |
| V-02 语义、错误处理与 ABC 全量等价 | 同源编译 D 10 例、`auto-parser-auto`、76 模块 `s-project` 及 `ace-native`/`ace-aac-bridge`/`ace-aac-gen1` 完整固定组（含 `spark_object_1390`、语言错误 `Invoke/LangFail`、资源上限 `-22` 负控） | 全部 ABC SHA-256 与 1562 基线 100% 逐字节一致；全部 ELF 执行值、诊断位置与错误码一致；零泄漏/零崩溃 |
| V-03 Spark `cpu15-18` 绑核配对与 100 Hz 画像 | 复用 1562 42 对冻结框架（`D_AA`/`D_AB` 20 + `M_AA`/`M_AB` 20 + `B_AB` 2 平衡 AB+BA，双臂同源 `runtime-release`）+ `parse76` / `apa-src` 100 Hz `nm -n` 采样 | `B_AB/s_project` 再降 **≥35%**、`M_AB/aac` 再降 **≥30%**、超噪声底、RSS `≤+5%`、`D_AB` 无退化；100 Hz 证实三运行库桩合计样本降幅 ≥50%；跨模式与坏 seal 负控拒收 |

```bash
cargo test --offline --locked -p ace-native --lib
cargo test --offline --locked -p ace-native --test spark_object_1390 -- --test-threads=1
cargo test --offline --locked -p ace-aac-bridge -p ace-aac-gen1-conformance --lib
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

## 7. 验收标准

- **AC-01 · work**：完成细胞布局审计与标量快路径/叶函数免帧实现，V-01 正反例与泄漏负控 100% 通过（`≤10 s`）。
- **AC-02 · work**：V-02 全量语料（D / M / 76 模块 `s-project`）ABC 逐字节一致、全部固定组与错误/资源负控全绿、零 RACE 改动。
- **AC-03 · work**：V-03 Spark `cpu15-18` 42/42 密封配对达标（`B_AB ≥35%`、`M_AB ≥30%`、超噪声、RSS `≤+5%`、0 剔除），100 Hz 画像证实运行库桩显著下降。
- **AC-04 · review**：独立终审（零导入复算全部 42 对原始密封证据、核 `collections_lower.rs` ABI/错误/泄漏边界与 100 Hz `nm -n` 样本），产出 `docs/reviews/plan-1583.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，复验受影响固定组，发布 `docs/reports/plan-1583.md`，更新路线并完成守卫清理。

## 8. 执行步骤

确认后从 Spark `master` 建专树 `.wt/lang-1583/auto-lang`（分支 `plan-1583-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1583`。

- [x] T-01 work · 审计 `collections-runtime` 细胞布局、`collections_lower.rs` 全部 `frame_open/leave/share` 调用点与 `s-project` 函数分布统计（叶函数比例与标量调用频次），冻结准入谓词，AC-01。
- [x] T-02 work · 实现标量槽位内联读写与 `is_frameless_scalar_leaf` 免帧降级，编写并跑通 V-01 单测与反控，AC-01。
- [x] T-03 work · 制备 A/B 同源 `compiler-1`（`runtime-release`）并完成 V-02 全量 ABC/诊断/错误传播与固定组回归，AC-02。
- [x] T-04 work · 执行 V-03 Spark `cpu15-18` 42 对绑核计量与 100 Hz 采样复核，AC-03。
- [x] T-05 review · 独立终审并提交 `docs/reviews/plan-1583.md`，AC-04。
- [x] T-06 merge · 合入 `master`、发布报告、更新路线、归档并守卫清理，AC-05。

## 9. 复审记录

- 2027-01-01 · `stage: new` · `PLAN-1583` · `plan_revision: 1` · `outcome: pass`（基于 PLAN-1562 实测 100 Hz 画像与 `collections_lower.rs:860-988` 源码审计编制）· `next: work`（待用户授权启动执行）。
- 2027-01-01 · `stage: work` · `PLAN-1583` · `plan_revision: 1` · `executing` · T-01。用户授权 `/goal` 按序执行 `1583 → 1485..1489 / 1584..1585 → 1586 → 1492 → 1522`；建立专树 `/home/zpm/autostack/.wt/lang-1583/auto-lang`（分支 `plan-1583-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1583` 并登记 `.retention/policy.json`。
- 2027-01-02 · `stage: work` · `PLAN-1583` · `plan_revision: 1` · `execution_done` · T-01～T-04（冻结提交 `plan-1583-dev@8ecca2bfa3`）。在 `crates/native/src/collections_lower.rs` 实现：(1) 纯标量槽位内联 `load/store` 与 Cranelift SSA `Variable` / 原生 `StackSlot` 槽位分区；(2) 只读/透传容器参数 `SlotLoc::BorrowedParam` 直接借用调用方细胞免 `mn_coll_share`；(3) 零托管槽零 scratch 无 `lang_err` 单元免 `mn_coll_frame_open/leave`。V-01 单测 5/5、`spark_object_1390`、`ace-aac-bridge --lib`、`ace-aac-gen1-conformance --lib` 48/48、`aace-module-dependencies --check --check-m8-isolation` 全绿；V-02 全部 D 10 例、6 语法错误用例、15 模块 `auto-parser-auto`（`a6a1dea62af00b44...`）与 79 模块 `s-project`（`68ac80b47b8cf491...`）ABC 逐字节一致且 0 `MN-COLL` 泄漏；V-03 Spark `cpu15-18` 42/42 密封配对（0 排除、双负控 `rc=1`）：`B_AB/s_project` `666.62 s → 382.24 s`（**-42.66%** ≥35%，MaxRSS `-0.16%`）、`M_AB/aac` `41.71 s → 24.08 s`（**-42.27%** ≥30%，MaxRSS `-1.48%`）、`D_AB/batch_total` `+0.25%`（噪声内无退化）；100 Hz 画像（`apa_arm-A.tsv` vs `apa_arm-B-v2.tsv`）三桩合计 `1,733 → 272`（**-84.3%**）。交付 T-05 独立终审。
- 2027-01-02 · `stage: review` · `PLAN-1583` · Round 1 `needs_fix`（发现 `needed_scratch_cells` 遗漏 `ArrayNew` 与多跳 `FieldSet`）→ 修复提交 `adb30b1203`（合入后 `55e31bf61a`）并证明 `compiler.elf` 100% 逐字节一致 → Round 2 `verdict: pass`（[docs/reviews/plan-1583.md](../reviews/plan-1583.md)，合入后 `4803f0c72e`）。
- 2027-01-02 · `stage: merge` · `PLAN-1583` · `done` · fast-forward 合入 `master@4803f0c72e`，发布 [docs/reports/plan-1583.md](../reports/plan-1583.md)，更新专项路线与 Design 85，归档至 `docs/plans/archive/1583-aace-collections-codegen-fastpath.md`，并完成专树、分支与材料目录守卫清理。

## 10. 待澄清事项

T-01 须核实 `collections-runtime` 细胞结构对 `I32`/`I64`/`Bool`/`Float` 的确切 tag 编码与对齐要求（以及 `mn_coll_type` 探针是否读取该 tag），确保内联读写后运行时类型检查与调试统计 100% 一致；若某标量类型需要特殊 tag 位，须在内联指令中完整写入。
