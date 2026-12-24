---
plan_id: PLAN-1452
status: archived
completion_kind: delivered
feature_name: "M4 · 生成前端七类同源回放与语义对齐"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 1
priority: P1
depends_on: [PLAN-1432, PLAN-1451]
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-test-case]
current_step: 6
total_steps: 6
---

# [PLAN-1452] M4 · 生成前端七类同源回放与语义对齐

## 0. 变更摘要

**P1 · 1451 已归档，可与 1453 并行。** 用真实生成前端补齐七类消费观测，逐阶段判定对等，列明适用范围。与 [1453](1453-m4-aace-generated-incremental.md) 并行。

## 1. 目标

从同一份作者输入查到实际前端、文法与配置、诊断、绑定和适用的执行结果。让错误来源、错误阶段和未执行的样本无法晋级通过。

## 2. 架构方案

沿用 1432 的七类清单和独立预期。把 Rust 参考、手写 Auto、生成 Auto 分列，在能力相交的同配置逐项比较。保留原 scalar 失败基线，各领域另在适用配置验证。

## 3. 技术栈

`tests/aac-syntax` 的 Rust 测试、Auto 五模块装配、前端诊断、受检 HIR、ABC、AV 与真实原生驱动。记录执行者，避免按历史函数名推断后端。

## 4. 需求分析与背景调查

[Design 78 §2.3](../../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../../specs/overview.md) · [aac-language-parity](../../specs/auto-test-case/aac-language-parity.md)

[1432 §3](../../reports/plan-1432.md) 在 `aace-dev@8472c2b47a` 的 `tests/aac-syntax/tests/m4/consumer_replay.rs::observe_pair` 仅对照 Rust 和手写路径，`corpus.rs::generated_auto_av_status` 恒为未验。[1428](../../reports/plan-1428.md) 有真实生成版工程，`frontend.rs` 已有执行 14 的正反例，但未构成七类同源证明。

[1451](1451-m4-aace-generator-relock.md) 已复审合入。先在本树复建同版包和独立 Config，核对通过后执行 T-01。独占 `corpus.rs`、`consumer_replay.rs`、本案新增回放子模块与七类表。1453 独占 `incremental.rs` 和恢复路径，彼此不改对方文件。优先在原文件内引入私有子模块；确需 `tests/m4/mod.rs` 注册时由本案统一写入。1450 的受检事件只读，先用 1430 已交入口，UI 正式采用归 1454。

## 5. 详细设计

1. 扩展 `FROZEN_REPLAY`，固定样本、负例、配置、最深阶段、版本和实际运行者。由真实输入驱动 `tests/aac-syntax/aace_generated_frontend.at::frontend_observe_semantic_source` 及已有编译入口，核调用身份。移除生成版恒未验对适用行的占位；不适用或未运行须具名保留。
2. 检查 CST、十列 AST、诊断顺序、字节跨度、绑定和受检结果。逐个核无符号哨兵及边界，保留原始输出与词法差异。只有表示等价的哨兵可归一，不改语法树内容。`compare_frontends_with_expected` 先核身份，`promote_verified_rows` 只接完整匹配。独立 Config 不加入公共分母。
3. 在本案独立完成七类的同源单次回放，包括错误编辑与修复两步。1453 的连续复用和重开另验，1454 核两份结果。记录并修正本案比较器与接线问题；确认的共享语义、语法或生成器缺陷交实际所有者，未复验前保留失败。交报告与 M4 路线实测矩阵。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/aac-language-parity.md` §5.1 | 从两端基线与生成占位到按实际配置、真实执行身份和阶段晋级 | 防止错源或仅有清单就判通过 | AC-01、AC-02 |

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。按本树已交的 1406 或 1449 准备 `AAC1053_GEN1_DIR`，用 1451 交件独立制备生成包。

| 用例 | 样本与可区分结果 | 验收 |
|---|---|---|
| V-01 | `1078` 普通函数与缺右括号负例，生成版追到真实 ABC、AV 得 14，改常量使值变化；错误路径核阶段、原位置与无新 ABC。`1088` 别名、`1086` 借用在适用档核解析、名称、类型和受检产物，错误样本核拒绝点 | AC-01 |
| V-02 | `1079` 真实插值核原文、捕获、十列 AST 与分隔符报错；`1095` AGE 另接 1430 Counter，核作用域、事件来源与 (7,7) → (12,5)，独立记 1095 本身和补充样本。既有 scalar 树差异与适用配置分别复算 | AC-01 |
| V-03 | 同版 `conf-a/conf-b` 经 `domain_rows.rs::config_readback` 验两份原始角色预期。`1096` 错误步和恢复步逐项对照冷解析。零复用独列，不许借用 1453 的未合入样本 | AC-01 |
| V-04 | 逐项注入删行、替换样本、交换执行者、旧包、错阶段、错误值、偏移一字节、未知哨兵与假成功。含 `none:` 与篡改 `replayed` 的变体。反例必须击中对应判断，未执行无晋级；对照良品仍通过 | AC-02 |

work、review 用 `cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::consumer_replay`，以 `AUTO_PLAN_ARTIFACTS="$P" M4_CORPUS_DUMP_MANIFEST=1 cargo t ace-aac-frontend` 重建清单，对照 47 文件、821 Case、3104 检查、69 未配对及独立差额。补 `cargo t ace-aac ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`。merge 在冻结版重核受影响并集。

## 7. 验收标准

- AC-01 · work · V-01～03 七类均有真实生成版调用证据和独立预期，必验阶段及错误恢复通过。单独补充样本不能代替原样本。
- AC-02 · work · V-04 的内容和身份负控均有效，未执行、阶段短缺、原始差异与适用范围可追溯。
- AC-03 · review · 逐行抽查生产路径并独立复算七类表，重放一处身份和一处内容变异，核 SD-01、告警和遗漏。
- AC-04 · merge · 冻结记录含实际采用的包与工具、差异和晋级统计，交 1454 可重放矩阵。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。使用已从 `aace-dev@3282820921` 建立的 `plan-1452-dev` 专树 `~/.codex/worktrees/lang-1452/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1452`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [x] T-01 · work · 接 1451，核 `FROZEN_REPLAY` 与清单基数，固定配置、最深阶段和 1436 参考差额。V-01～03，AC-01。
- [x] T-02 · work · 接 T-01，接 `corpus.rs` 生成执行者与真实模块，验证普通函数、别名、借用。V-01，AC-01。
- [x] T-03 · work · 接 T-02，在 `consumer_replay.rs` 补其余四类回放和拒绝，分离参考与补充样本。V-02、03，AC-01。
- [x] T-04 · work · 接 T-03，核比较器、哨兵、清单晋级与全部负控，执行 §6 并集。V-04，AC-02。
- [x] T-05 · review · 接 T-04，独立核七类路径、矩阵和变异结果。AC-03。
- [x] T-06 · merge · 接 T-05 通过，核冻结并集和批次，合回 `aace-dev`，沉淀 SD-01、报告及路线，归档并守卫清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1452 r1 · outcome: pass · next: 1451 交付且在新树可复建后 work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

2026-12-24 · 排期更新。`plan-1452-dev` 已从 `aace-dev@3282820921` 建树，含 1451 的 `9ed84a22fc` 和 1450 的事件入口。按 [1451 交接](../../reports/plan-1451.md) 以 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b` 在本树复建。1449 未合入时沿用 1406，独立准备 Gen1，不等 1449、1453 或 UI。当前 `drafting` 0/6，未计入实施或复建结果。

2026-12-24 · stage: work · PLAN-1452 r1 · outcome: execution_done · next: review / T-05（AC-03）。

- **树与基线**：`~/.codex/worktrees/lang-1452/auto-lang`，`plan-1452-dev`，基线 `aace-dev@3282820921`，因 1449/1453 同期合入已变基到 `aace-dev@d81cdb1f8d4f70853cc8c8d5553ac8a8b8359316`。实现提交 `adeed71e10`（7 文件，+2592/−95）：`tests/aac-syntax/tests/m4/corpus.rs`、`consumer_replay.rs`、新增回放子模块 `consumer_replay_generated.rs`、共享准备模块 `src/m4_generated_replay.rs`、准备工具 `examples/m4-generated-replay.rs`、`src/lib.rs` 模块注册与 `docs/specs/auto-test-case/aac-language-parity.md` §5.1.1（SD-01）。1453 的 `incremental.rs` 与恢复路径未改。
- **T-01（配置/清单/参考差额）**：生成包按 1451 重锁的 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`，八配置与六角色样本只读；适用配置固定为普通函数 `scalar`、别名/借用/插值 `auto`、`1095` `age-h0`（Counter 补充 `age-component`）、配置 `config-document`（独立 `conf-a/conf-b`）、增量 `scalar`；原 `scalar` 差异先按 1432 旧归一记录 35/19/241/14 行保留为基线列，后经独立复审 F-01 更正为正确哨兵归一的 0 行并重测（见复审）。清单 dump（`M4_CORPUS_DUMP_MANIFEST=1`）重建为 47 文件、821 Case、3104 检查、69 未配对，四项 Δ 均为 0，公共分母未变。
- **T-02/T-03（七类真实调用）**：`FROZEN_REPLAY` 增补 `config`/`baseline_config`/`generator`/`actual_runner`/`generated_executor`/`applicable` 列。真实生成前端经 `aace_generated_frontend.at::frontend_observe_semantic_source` 预制备原生驱动取身份、严格/容错结果、捕获、CST、原始诊断和十列 AST；普通函数另经生成前端闭合驱动（38 模块，预制备 ABC units）追到共享 binding/typecheck/core HIR/base MIR/ABC，`14` 与改常量后的 `17` 由 ABC 真实执行得到，缺右括号负例 `strict=-7`、诊断 `0..24`、无 ABC。别名/借用 `auto` 档生成版与 Rust/手写 CST 零差，名称/类型/受检 MIR/ABC 经 `AAC1053_GEN1_DIR`（1449 模式清单 release，实际注册手写 `aac` semantic_frontend，测试核源码身份）执行得 42，负例 `source.operator-ambiguous 0 110..113` / `verify.mut-conflict 0 121..126` 无 ABC。插值 `auto` 捕获 `(5056, 363..365)="v="`、AST 标志 8/16、分隔符错例 `source.fstr-syntax 37..38` 无捕获/无 ABC，保留 Rust 原始树 903 行差与手写单行虚拟跨度差异。AGE `1095` `age-h0` Rust/生成零差，Counter `age-component` Rust/生成零差且 `counter_dispatch_trace` 得 `(7,7)→(12,5)`、reset `(0,0)`。Config 经 `domain_rows::config_readback` 核 conf-a `cfg-entry/cfg-pair`、conf-b `cfg-setting/cfg-pair` 与 `name: "fixture-deps"`。增量原样/错误/修复三态生成版冷观测与 Rust/手写零差，错误步诊断 `36..69`，Rust 增量仍与干净解析一致、复用 `0/0`（连续复用/重开归 1453）。
- **T-04（V-04/晋级/并集）**：比较器区分已知哨兵与未知 10 位 `n4...`（未知保留为内容差异并具名）；`CompareReport::verified_keys` 与 `promote_verified_rows` 只接受 `is_full_m4_pass()` 且键在完整干净匹配集合内，未验/假成功/未执行均拒绝晋级。V-04 覆盖删行、替换样本、交换执行者、旧包、错阶段、错误值（常量变更 ABC 17≠14）、偏移一字节、未知哨兵、假成功、`none:` 精准理由与篡改 `replayed`。材料 `~/autostack/plan-artifacts/plan-1452` 独立制备：`AAC1053_GEN1_DIR=$P/gen1-release`（`prepare-gen1 --mode release --cache-dir $P/cache`，mode-bearing v3 清单），生成观察原生包 `native-generated-*`/`native-handwritten-*`，生成管线 units `generated-*`（闭合源码摘要绑定；缺失/陈旧具名拒绝，测试内不编译）。
- **验证（提交 `adeed71e10`，环境 `AAC1053_GEN1_DIR=$P/gen1-release AUTO_PLAN_ARTIFACTS=$P M4_GENERATED_REPLAY_ROOT=$P/generated-replay`）**：
  - `cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::consumer_replay`：16/16 通过，整组 6.50 s；`m4::corpus` 4/4 通过，7.84 s。
  - `cargo t ace-aac-frontend ace-aac ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`（`--prepare-only` 后）：全 PASS，`gate_passed=true`，`source_state == prepared_source_state == 12adf147d3238592…`，driver 147.109 s；组计数 `ace-aac-frontend 148/3 既有 ignore/0 未运行`、`ace-aac 28/0`、`ace-aac-incremental 41/0`、`ace-semantics 307/0`、`ace-lowering 12/0`、`ace-spark-av 4/0`、`ace-spark-a2r 19/0`、`auto-ace-config 1/0`；清单 47/821/3104/69 Δ0。新用例单例：别名/借用 3.95 s、普通生成管线 5.19 s、AGE 3.92 s、插值 4.91 s、V-04 负控 4.25 s、增量 3.86 s，均 ≤10 s；单线程另测 3.8–5.8 s。
- **已具名未验/差异**：手写 Auto 无 `age-h0` 表（其 `aac` 表为 `aac+auto-file-mode`）；别名/借用/插值生成版完整语义管线未在本树验证，Gen1 编译入口当前仍用手写 `aac` semantic_frontend，交 PLAN-1454；连续增量复用/重开归 PLAN-1453；Windows/Aunix 归 M8.5。首次 `cargo t` 在变基前基面发现问题中的旧 1406 Gen1 清单已由 1449 v3 release 制备替换；首次变基后生成管线包因共享模块更新陈旧，已按新树重制备，未将旧证据计入最终结果。

2026-12-24 · stage: review · PLAN-1452 r1 · outcome: needs_fix → 有界修复 1 · [独立复审](../../reviews/plan-1452.md) 首轮（`reviewed_commit adeed71e10`，复审提交 `50c814676b`）。F-01：`normalize_replay_sentinels` 以双补码把 `n4294967294` 映射为 `n-2`，与仓内 `u32::MAX-k -> -k`（`n-1`）及 Auto `n-1^`/`n-3` 输出冲突，污染四类 scalar 基线行差 35/19/241/14 与 V-04 边界断言；其余 AC-01/02 证据、准备产物身份绑定、Gen1 手写前端如实记录、Config/增量/插值/AGE 与逐例耗时 ≤10s 经复核成立。修复 `8b68acb0e6`（3 文件 +65/−23）：按 `u32::MAX-k→-k`、独立 `4294967295→-1`、未知 `n4...` 原样报出；V-04 增加真实 raw Rust `n4294967294^`/`n4294967292` 与准备手写/生成 `n-1`/`n-3` 归一后零差断言；`FROZEN_REPLAY.observed.remaining` 四类改为 0 并保留原 1432 伪差异说明；SD-01 §5.1/§5.1.1 更正。未改其他实现、1453 文件或 1451 锁。next: 聚焦复审 → reviewed。

2026-12-24 · stage: review · PLAN-1452 r1 · outcome: pass（聚焦）· 独立复审确认 F-01 关闭，无新发现（复审提交 `80670887db`，`reviewed_commit 8b68acb0e6`；首轮 `50c814676b` 保留）。复验自跑 `m4::consumer_replay` 16/16（6.51s），四类 `M4_1432_NORMALIZED ... lines_still_differing=0`，V-04 单例 4.28s，sheet 七行均 0；实现树 clean。

2026-12-24 · stage: merge · PLAN-1452 r1 · outcome: delivered · 复审前已因子案同期合入变基到 `aace-dev@d81cdb1f8d`（1449/1453 已并入）；最终交付提交 `adeed71e10`、`50c814676b`、`8b68acb0e6`、`80670887db`，严格 fast-forward `d81cdb1f8d4f70853cc8c8d5553ac8a8b8359316` → `80670887dbdceb1153009157be748d6c71b0999b`。冻结版并集复跑（`AAC1053_GEN1_DIR=$P/gen1-release` 1449 release v3 清单，生成观察/管线预制备包按新树闭合摘要重制备）：`--prepare-only` 7.617 s；`cargo t ace-aac-frontend ace-aac ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config` 全 PASS，`gate_passed=true`，`source_state == prepared_source_state == 55115e0874bf75b5…`，driver 131.990 s，组计数 148/3 既有 ignore/0、28/0、41/0、307/0、12/0、4/0、19/0、1/0；清单 47 文件/821 Case/3104 检查/69 未配对，四项 Δ0。新/改例单例 3.82–5.18 s 均 ≤10 s。AC-04：SD-01 已沉淀含 F-01 更正；1454 可重放矩阵由七类 `FROZEN_REPLAY` 与报告 §3 交付；Config 独立样本、增量单次错误/修复与复用 `0/0`、Windows/Aunix/宿主未验范围具名保留。 [报告](../../reports/plan-1452.md) · [复审](../../reviews/plan-1452.md)。

2026-12-24 · stage: cleaned · 归档/发布提交 `f864831f50`；专树 `~/.codex/worktrees/lang-1452/auto-lang`（56,003 文件 / 25,455,395,302 B / 0 符号链接，clean，HEAD `80670887db` 含于 `aace-dev`）已移除（5.12 s）；分支 `plan-1452-dev` 经祖先核验后删除（曾为 `80670887db`），空组目录已移除。材料 `~/autostack/plan-artifacts/plan-1452`（144,755 文件 / 911,201,463 B / 0 符号链接）已删除（1.27 s）；命令、准备身份、冻结表与耗时已折叠于 §9、[报告](../../reports/plan-1452.md) 与[复审](../../reviews/plan-1452.md)；`.retention/policy.json` 登记删除与落地/归档提交，无具名 hold。

## 10. 待澄清事项

由本案负责人在 T-01 核各样本应使用的配置及受检阶段。参考实现本身失败时，保留原输入、独立预期与差异，查明适用边界前不得把双方均失败算作通过。
