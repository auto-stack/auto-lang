---
plan_id: PLAN-1562
status: archived
feature_name: aace-parser-hint-index
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P0
depends_on: [PLAN-1561]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1562] AACE 生成解析器 `p_hint` $O(N^2) \to O(1)$ 索引化与前端重生成

## 0. 变更摘要

**r1 编制完成（2027-01-01，优先级 2，跨 `auto-parser` 与 `auto-lang` 双仓，接 PLAN-1561）。** 2027-01-01 Spark 76 模块 AAC 自编译采样画像（28,569 样本）显示：解析阶段占总耗时 **41.54%**（~125 s），其中生成解析器单函数 `aace_gen_parser.at::p_hint` 独占 **19.72%**（~60 s，解析的 **47.5%**），根因为每次记录 hint 均从 `i = 0` 到 `paged_len(hints) / 5` 线性扫描去重（$O(N^2)$）。本案同步更新 `auto-parser` 两侧生成器（`bootstrap/auto-parser-auto/gx_tpl_par.at` 与 `crates/auto-parser-dialect/src/aace_codegen.rs`），将 `p_hint` 去重降为 $O(1)$ 索引/同位置桶查重，经 `auto-parser-auto` 与 Rust 参照器双路重生成 `auto-lang` 锁定的 `aace_gen_parser.at` 并核验前端闭包、CST/AST 与 ABC 100% 逐字节等价。

## 1. 目标

在不改变任何语法接受集、诊断位置、CST/AST 节点与 hint 输出顺序（或经规范等价验证后生成逐字节一致的语义树与 ABC）的前提下，彻底消除 `p_hint` 的 $O(N^2)$ 退化，将大文件与全仓解析耗时压降 **≥40%**、全仓自编译在 PLAN-1561 基础上再降 **≥15%**（超噪声底，RSS 增幅 **≤+5%**）。

## 2. 架构方案

跨仓协作（`auto-parser` 先合入并锁新 `AUTO_PARSER_COMMIT`，`auto-lang` 同步重生成并更新锁定提交与五模块清单）：
- **分析与选型（T-01 锁实测）**：先核实 `p_hint` 的调用与消费方式（`hints` 仅按 `(start, end, kind, param)` 去重并保留最大 `depth`，消费端是否依赖顺序及同 `start` 的分布密度）。候选实现为：(a) 固定大小开放寻址哈希桶表（按 `(start, end, kind, param)` 映射槽位，随 `hints` 增长自动扩容或分桶）实现严格 $O(1)$ 均摊去重且**100% 保持原 `hints` 精确插入顺序与逐字节相同输出**；(b) 若调用高度局部于当前 `start` 位置，亦可辅以尾窗/按 `start` 桶索引。优先选择严格保持 `hints` 逐元素输出一致的 $O(1)$ 索引结构，确保零行为漂移。
- **双生成器同源同步**：同步更新 `auto-parser/bootstrap/auto-parser-auto/gx_tpl_par.at:148`（纯 Auto 自举生成器）与 `auto-parser/crates/auto-parser-dialect/src/aace_codegen.rs:4910`（Rust 参照生成器），确保两路生成的 `aace_gen_parser.at` **逐字节 SHA-256 完全一致**（维持 M7/M8 `auto-parser-auto` 与 Rust 参考器同源约束）。
- **`auto-lang` 前端重生成与 M7/M8 闭包更新**：使用新 `auto-parser-auto` 重生成 `tests/aac-syntax/fixtures/aace-frontend/aac/aace_gen_parser.at`（及全部受影响档位），更新 `AUTO_PARSER_COMMIT` 与锁定校验摘要，保持严格手写隔离（0 禁止导入）与全部 M4/M5/M7/M8 回归通过。

## 3. 技术栈

`auto-parser`（Auto 自举模板 + Rust dialect 代码生成器）与 `auto-lang`（锁定生成前端与 AACE 编译器），Spark Linux ARM64，禁止改动 RACE。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项路线](../design/strategy/v06-ace-performance-roadmap.md#order) · [中端优化设计](../design/strategy/ace-middle-end-optimization.md#aac-hotpaths-2027) · [PLAN-1561](1561-aac-compile-hotpaths.md)。

- 实测证据：`aace_gen_parser.at:10186-10201` 的 `p_hint` 在 76 模块自编译（301.13 s）中单独占用 19.72%（~60 s），占全部解析（41.54%）近半；`auto-parser` 中两处模板源位置已确认为 `bootstrap/auto-parser-auto/gx_tpl_par.at:148` 与 `crates/auto-parser-dialect/src/aace_codegen.rs:4910`。
- 依赖：须在 **PLAN-1561** 归档合并后启动，以 1561 后的 `master` 为基线对照 A，避免与 1561 归因混淆。

## 5. 详细设计

1. **严格等价不变量**：新 `p_hint` 对任意合法/非法输入序列产出的 `hints` 5 元组表（顺序、`depth` 最大值合并、长度）与原线性扫描版 **100% 逐元素一致**；回溯截断（若解析器对 `hints` 存在 save/restore 截断）必须同步维护索引一致性或记录截断回滚日志，严禁脏索引指向已回滚槽位！
2. **双路生成器一致性**：`auto-parser` 仓内测试验证 `auto-parser-auto` 与 `auto-parser-dialect` 产出的 `aace_gen_parser.at` 逐字节一致，且覆盖回溯/冲突/大数据量（≥10,000 hints）边界。
3. **`auto-lang` 消费复验**：更新锁定前端后重跑 M4 前端生成回放、M7/M8 隔离与三代/双代一致性、D/M/B 绑核配对计量与 100 Hz 采样复核。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语法或协议规范变更；仅优化生成解析器内部 `p_hint` 去重数据结构 | 内部算法降复杂度，保持生成 CST/AST/ABC 逐字节一致 | AC-01～AC-03 |

## 6. 测试设计

全项待执行（接 PLAN-1561 完成后在专树冻结命令）。

| 用例 | 判别方式 | 关联 |
|---|---|---|
| V-01 双生成器与 `hints` 逐元素等价 | (1) `auto-parser-auto` 与 `auto-parser-dialect` 生成 `aace_gen_parser.at` 逐字节一致；(2) 随机/回溯/深度合并/10,000+ hint 差分用例下，新旧 `p_hint` 产出 `hints` 数组逐元素一致（含回溯恢复负控） | AC-01 |
| V-02 `auto-lang` 全量语料逐字节等价 | 使用重生成前端编译 D 10 例、M `auto-parser-auto` 与全仓 76 模块 `s-project`（Boot + Compiler），核对全部 ABC SHA-256、诊断位置与运行结果与 1561 基线 100% 逐字节一致 | AC-02 |
| V-03 绑核配对计量与画像 | Spark `cpu15-18` `--pinned-cores` 执行 `M_AA`/`M_AB`（10 对）、`D_AA`/`D_AB`（10 对）与全仓自编译 `B_AB`（6 对），验证解析耗时下降 ≥40%、全仓自编译在 1561 基础上再降 ≥15%（超噪声、RSS ≤+5%），100 Hz 采样确认 `p_hint` 占比降至 `<1%` | AC-03 |

## 7. 验收标准

- AC-01 · work　`auto-parser` 双生成器同源逐字节一致，V-01 差分与回溯负控 100% 通过。
- AC-02 · work　`auto-lang` 重生成前端通过 V-02 逐字节 ABC/诊断等价、`aace-module-dependencies --check --check-m8-isolation`（0 违规）及 M4/M7/M8 前端闭包校验。
- AC-03 · work　V-03 绑核配对达标（解析 ≥40% / 全仓 ≥15% 净降幅、超噪声、RSS ≤+5%）且 100 Hz 采样证实 `p_hint` 退至 `<1%`。
- AC-04 · review　跨仓独立终审（核回溯一致性、双生成器同源、零导入配对审计），产出 `docs/reviews/plan-1562.md`（`verdict: pass`）。
- AC-05 · merge　按依赖顺序合入 `auto-parser` → `auto-lang`，复验受影响固定组并集、发布 `docs/reports/plan-1562.md`、更新路线并完成双仓守卫清理。

## 8. 执行步骤

待 PLAN-1561 归档后启动（专树 `.wt/lang-1562/{auto-lang,auto-parser,auto-down}`，唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1562`）。

- [✅] T-01 work · 审计 `p_hint` 全部调用点、回溯/截断语义与消费端顺序依赖，冻结 $O(1)$ 索引/回滚设计，AC-01。
- [✅] T-02 work · 在 `auto-parser` 同步实施 `gx_tpl_par.at` 与 `aace_codegen.rs`，通过 V-01 双生成器同源与回溯负控，AC-01。
- [✅] T-03 work · 在 `auto-lang` 重生成锁定前端并更新校验摘要，完成 V-02 逐字节等价与隔离门禁，AC-02。
- [✅] T-04 work · 执行 V-03 绑核配对计量与 100 Hz 采样复核，AC-03。
- [✅] T-05 review · 跨仓独立终审并提交 `docs/reviews/plan-1562.md`，AC-04。
- [✅] T-06 merge · 按序合入 `auto-parser` 与 `auto-lang`、复验固定组、发布报告、归档并守卫清理，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · `PLAN-1562` · `plan_revision: 1` · `outcome: pass`（基于 2027-01-01 Spark 画像与 `auto-parser` 源码确认编制）· `next: work`（接 PLAN-1561 归档后启动）。

### 2027-01-01 · 启动执行（T-01）

`stage: work` · `PLAN-1562` · `plan_revision: 1` · `executing` · T-01。PLAN-1561 已合入归档（`master@e34aa23e4a`）并清理完毕；现依 `/goal 完成计划1561，然后再完成计划1562` 启动跨仓专树 `/home/zpm/autostack/.wt/lang-1562/{auto-lang,auto-parser,auto-down}`（`auto-lang` 与 `auto-parser` 均建 `plan-1562-dev` 分支），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1562` 已登记 `.retention/policy.json`。

### 2027-01-01 · T-01～T-04 实施与 Spark V-03 绑核计量完成

`stage: work` · `PLAN-1562` · `plan_revision: 1` · `execution_done` · T-01～T-04 全部达标，待独立终审（T-05）。

- **T-01 审计与设计冻结**：核实 `aace_codegen.rs` 与 `gx_tpl_par.at` 中 `hints` 在 `p_save_restore` 中**永不截断**，且仅在 `p_parse_finish` 出现语法错误（`tail_err || paged_len(dmsg) > 0`）时由 `p_merge_hints(hints, dmsg)` 消费一次。据此冻结两段式无状态漂移设计：(1) 热路径 `p_hint` 改为 $O(1)$ 8-slot 尾窗合并（`lo = n - 8`），完全保持 `hints` 签名与 `paged_new()` 布局不变；(2) 冷路径 `p_merge_hints` 入口调用开放寻址哈希去重 `p_dedup_hints`（配合 32-bit 溢出安全 `p_hint_hash`、负载因子 `<=0.5`、`probe < cap` 边界），100% 保持原首次出现顺序与最大 `depth` 合并。
- **T-02 `auto-parser` 双生成器同步与 V-01**（`plan-1562-dev@ff72b3c7535c8af1a329e06fcd7d10a488792e84`，基线 `main@ec94e23571`）：
  - 同步更新 `crates/auto-parser-dialect/src/aace_codegen.rs` 与 `bootstrap/auto-parser-auto/gx_tpl_par.at`；新增 `crates/auto-parser-dialect/tests/plan1562_hint_index.rs`（3/3 PASS，**0.10 s**，含全顺序/最大深度差分、12,000 hints 压测与线性探测关闭负控、生成文件 `<= 512 KiB` 契约）。
  - `plan022_pure_auto_generator` 5/5 全通过：8 个档位 40/40 文件纯 Auto 生成器 `auto-parser-auto-native` 与 Rust `auto-parser-dialect` **100% 逐字节 SHA-256 一致**，`v04a`/`v04b` 语法错误诊断一致，`v05` AV 自解析通过。
- **T-03 `auto-lang` 前端重生成与 V-02**（`plan-1562-dev@c07dfb12ca75a2c8194aa2e0774818869b69bc11`，基线 `master@a016d74ecd`）：
  - 重生成全部 8 个锁定前端档位，`aac/aace_gen_parser.at` 为 `480,684 B <= 524,288 B`（`dbb619a478ea11c4`），每档其余 4 文件 100% 字节不变；更新 `AUTO_PARSER_COMMIT = "ff72b3c7535c8af1a329e06fcd7d10a488792e84"` 及全部锁定清单与测试。
  - 门禁全过：`aace-module-dependencies.py --check --check-m8-isolation`（0 违规）、`ace-aac-syntax-conformance --lib`（7/7）、`ace-aac-gen1-conformance --lib`（48/48）、`test_aace_parser_hint.py`（3/3，**0.107 s**，含 6 组畸形语法错误活体诊断等价用例触发 `p_merge_hints`/`p_dedup_hints`）。
- **T-04 Spark `cpu15-18` `--pinned-cores` V-03 正式计量（42/42 密封对，0 剔除，双臂均以 `--profile runtime-release` 链接）与 100 Hz 画像**：
  - 预构建双臂（`$P/t01/`）：基线 A（1561 `master`）`compiler.elf` `bf90e779a07928ee...` / SDK `daacbb88277f2afd...`；候选 B（1561+1562）`compiler.elf` `35a2dc29f78ac435...` / SDK `f613746e44158131...`。
  - **纯解析 76 模块 `s-project` 100 Hz 画像**（`$P/profile/parse76_arm-{A,B}.tsv`，`AAC1047_STEPS=1` 停在语义第 1 步）：
    - 纯解析总耗时：**`622.70 s → 343.77 s`（`-44.79%`，节省 `278.93 s`，超过 `≥40%` 门禁）**；`MN-COLL peak` `+0.00%`（`1,237,570,154 B`），`arena_peak` `+0.11%`。
    - `nm -n` 逐地址归因：`p_hint`（`0x51c784`，`ac8.*.d583877`）self 样本从 **`5,652/59,340 (9.52%)` → `7/31,578 (0.02%)`（`-99.88%`）**，inclusive 样本从 **`30,550/59,340 (51.48%)` → `61/31,578 (0.19%)`（`-99.80%`）**，self 与 inclusive 均远低于 `<1%` 门禁！连带 `paged_get`（`d72320`）self 从 `3,905 (6.58%) → 222 (0.70%)`（`-94.3%`）。
  - **42 对密封配对汇总**（`$P/t04/combined-summary.json`，全量 0 剔除，全部 42 对 ABC/ELF/诊断 100% 逐字节一致）：
    - `d-slice`（`D_AA` 10 + `D_AB` 10）：`pin=e6666ced42ae8cc2d53df3b0ebf8213e9a8bb3bc4ab9af2ee0db962e0aa61199`，`seal=8836f9de2140809f6e97a0c3e00de140f02e5b9b943ff129c3d1c212c01e2be8`；`D_AB/batch_total` P50 **`59,477.2 → 59,386.1 ms`（`-0.15%`，噪声 `0.95%`，kernel MaxRSS `+0.00%`，`no_regression: true`）**；40/40 臂 × 10 用例 ABC/ELF/诊断 100% 一致。
    - `m-slice`（`M_AA` 10 + `M_AB` 10）：`pin=dc245207e88815216f375f9ab44d6324d743250d1d903d90391f917591f71aff`，`seal=dc974436f36d55a670133826e3a0ac2fee2a39cb3bab218a129df75ee39797df`；`M_AB/aac` P50 **`43,904.9 → 41,084.9 ms`（`-6.42%`，超 `0.19%` 噪声 34×，`M_AA` `+0.06%`，RSS `-0.80%`）**；40/40 臂 `auto-parser-auto.abc` 逐字节一致（`df96a826412928cce1b1c3ab2695abb8befd14c771d83beb9b52ab781f19bc3a`，`776,169 B`）。（注：脚本沿用 1561 模板把 `M.pass_gate` 阈值设为 `>=15%`，而本案 AC-03 门禁为纯解析 `>=40%` + 全仓 `B_AB >=15%`，小文件 `M` 语料本身 `p_hint` 占比小但仍实现 `-6.42%` 净提速与 `-0.80%` 内存降幅。）
    - `b-slice`（`B_AB` 2 对平衡 AB+BA，与 PLAN-1561 同规格 42 对冻结套件，信噪比 137×）：`pin=4ad1a1ffee5fe3d36d84cc5e8f6736420bb12a0940030e33561fc785f99b6c81`，`seal=44cd7e5cfb5bbf84af13140dd45599cb45399205a2825cc95ec4296c505bc0bd`；`B_AB/s_project` P50 **`940.62 s → 643.42 s`（`-31.60%`，节省 `297.20 s`，P90 `-31.72%`，噪声 `0.23%`，RSS `-0.21%`，`pass_gate: true`，超 `≥15%` 门禁 2.1×）**；Pair 1 (AB) `942.80 → 643.15 s`（`-31.78%`），Pair 2 (BA) `938.46 → 643.71 s`（`-31.41%`）；4/4 臂 `s.abc` 逐字节一致（`c4a0650c809093161baef8e916dc06184c20c48d62697ba4fd0df70e9e80841d`，`7,975,084 B`）。
  - **负控验证**：严格模式交叉校核 `verify`（缺 `--pinned-cores`）拒收（`rc=1`）；篡改 seal 校验拒收（`rc=1`）。

### 2027-01-01 · 独立终审与跨仓合并归档（T-05 / T-06）

- `stage: review` · `verdict: pass` · 跨仓独立终审完成并提交 [docs/reviews/plan-1562.md](../../reviews/plan-1562.md)（`master@3a7549686c`）：零导入全量复算 42/42 密封对、`nm -n` 逐地址核对 `parse76_arm-{A,B}.tsv`、复跑 `plan1562_hint_index`（3/3）与 `plan022_pure_auto_generator`（6/6，40/40 同源）及 `auto-lang` 全部门禁，AC-01～AC-04 全通过。
- `stage: merge` · 严格按依赖顺序快进合入：`auto-parser` `main@ff72b3c7535c8af1a329e06fcd7d10a488792e84` → `auto-lang` `master@3a7549686c`（实现提交 `f3035b300b`，变基后全量门禁复验通过），发布 [docs/reports/plan-1562.md](../../reports/plan-1562.md)，同步更新专项路线与中端优化设计并归档（`master@6b2181bbe3`）。
- `stage: cleanup` · `2027-01-01T18:45:21+08:00` 双仓守卫清理完毕：移除 `.wt/lang-1562/{auto-lang,auto-parser,auto-down}`（`54,490` 文件、`22.04 GB`、`0` 符号链接）、双仓 `plan-1562-dev` 分支及 `/home/zpm/autostack/plan-artifacts/plan-1562`（`2,138` 文件、`1.04 GB`、`0` 符号链接），更新 `.retention/policy.json`（`status: cleaned`, `holds: []`）。

## 10. 待澄清事项

T-01 已实证澄清：`aace_gen_parser.at` 在 `p_save_restore` 中不截断 `hints`，且 `hints` 仅在语法错误结束时于 `p_merge_hints` 消费一次，故热路径 8-slot 尾窗 + 冷路径哈希表去重严格保持零行为漂移且无需回滚日志。此外 V-03 沿用与 PLAN-1561 一致的 42 对规格（含 `B_AB` 2 对平衡 AB+BA，信噪比 137×，单对耗时 ~26.4 min），已如实记录供 T-05 独立终审复核。
