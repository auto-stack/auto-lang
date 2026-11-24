---
plan_id: PLAN-1132
status: archived
feature_name: "AV Unicode 文本扫描性能"
author: [Codex]
created_at: 2026-11-24
updated_at: 2026-11-25
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-774, PLAN-1124]
supersedes_spec_components: [docs/specs/auto-av/project.md, docs/specs/ace-migration/m2-stdlib-data.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-av, stdlib]
---

# [PLAN-1132] AV Unicode 文本扫描性能

## 0. 变更摘要

2026-11-24 起草。承接 `D-1124-AV-TEXT-01`，优化 AV 按 Unicode 标量索引及标量范围投影的重复扫描。

## 1. 目标

从普通 AV 程序逐标量遍历长 UTF-8 文本，包括按索引读字符和在同一文本上反复读取短切片。目标是在 131,071 标量及相邻规模上观测到接近线性的总扫描成本，覆盖 ASCII、中文、emoji 与组合标记。保持现行 Unicode 标量索引、半开区间、越界错误、借用与释放合同。

## 2. 架构方案

顺着 `StrView`、存储所有者与 AV 执行路径，先量化 UTF-8 校验、UTF-8 边界定位、字节物化和分配。复用现有存储及视图身份。T-01 比较随文本存储复用的边界索引和可复用遍历状态，优先采用能同时改善 `char_at` 与范围投影真实入口、并符合资源规则的最小方案。若引入索引或缓存，其分配和生命周期归文本或既有执行实例，保留加载、失效、同会话复用和收尾的可观察证据。

## 3. 技术栈

`experimental/ace/crates/av-core/src/{owned_text,av,json_value}.rs`、`experimental/ace/crates/av/tests/cases/{owned_text_incremental,plan1124_json_csv}.rs`、普通 AV 字符串语料、固定组 `ace-av`、`case-av-language-parity`、`ace-stdlib`。

实施树为 `D:/autostack/.wt/lang-1132/auto-lang`，分支 `plan-1132-dev`。

## 4. 需求分析与背景调查

取材基线 `816585732`。现行背景见 [总览](../../specs/overview.md)、[AV 模块](../../specs/auto-av/project.md)、[标准库数据合同](../../specs/ace-migration/m2-stdlib-data.md) 和 [1124 归档](1124-av-stdlib-json-and-csv.md)。`owned_text.rs` 的 `char_at` 和 `scalar_range_to_bytes` 每次经 `scalars` 调用 `from_utf8` 并收集 `Vec<char>`。`av.rs` 的字符访问与范围投影、`json_value.rs` 的值读取均有实际调用。只把 `collect()` 改成每次从头迭代，连续按索引访问依然有平方级遍历，验收看真实读路径及规模曲线。

用户授权创建本计划草案，范围为 auto-lang 的 AV 文本运行时和对应验证。原字符串语言语义、JSON/CSV 公开限额及其他后端合同沿现行规定。

2026-11-24 用户以 `/goal 完成计划1132` 授权整链（work → review → 有界修复 → merge），授权范围不改变目标、验收、阈值与预算。

## 5. 详细设计

- T-01 对现行路径做有界测量，分开准备、首次访问和重复扫描。覆盖字面量或拥有字符串起点、其子视图及 JSON 入口实际调用。对选中方案记录存储身份、有效期、预算计费及借用解除时机，包含输入替换、失败和取消。
- T-02 按 §6 语义落地并验证实际 AV 执行入口。观察同内容不同所有者、输入改动和嵌套子视图；保留 UTF-8 标量边界和既有诊断。索引准备或缓存填充须受现有资源约束。把多余的全串复制与反复定位一并列入计量归因。
- T-03 以同构输入测 32,768、65,536、131,071 标量，分别记录字节数、输出校验、准备/首次/扫描墙钟，以及能可靠获取的扫描或分配计数。用确定性计数或同机多次规模比区分平方级与近线性，墙钟单列并保留前后对照。阈值和取样在 T-01 按测量方法冻结，保持现有运行时默认预算；长规模验收显式设置自身固定测试预算并记录。

### 规范增量

| delta_id | 方式 | 目标 | 规则变化与理由 | 验收 |
| --- | --- | --- | --- | --- |
| SD-01 | modify | `docs/specs/auto-av/project.md` | 登记 AV 标量读取与范围投影的实测复杂度、适用输入和资源归属 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 记录 JSON/CSV 对 AV 文本路径的实际复验与输入预算口径 | AC-02 |

## 6. 测试设计

| 用例 | 任务 | 实际入口与输入 | 独立预期 |
| --- | --- | --- | --- |
| V-01 | T-02 / AC-01 | AV 执行 ASCII 及 `A中😀e` 后接组合重音的文本，读首末标量、嵌套/空/末端切片、负索引、反向和越界区间 | `中`、`😀`、`e` 及组合标记分别按标量读取；`[1,3)` 投影为 `中😀` 的完整 UTF-8；空范围为空，非法索引保持既有 `StrIndex` 结果 |
| V-02 | T-02 / AC-01 | 父字符串和两个子视图同存、输入换代、最后所有者释放及已有故障通路 | 同源区间映射正确；新输入不会读取旧边界；释放与失败按现有账本对齐，重试可正常访问 |
| V-03 | T-03 / AC-02 | Windows AV 实际运行逐索引扫描和相邻短区间扫描，观察 §5 三档 ASCII 与等标量数多字节输入 | 标量和区间结果、字节数及校验和正确；规模翻倍时总工作量接近线性，观察点能区分每次重扫整串的旧实现 |
| V-04 | T-03 / AC-02 | 重放 `plan1124_json_csv` 受影响用例，覆盖 UTF-8、格式化、预算边界和失败后续用 | 原 JSON/CSV 结果和预算诊断保持，性能数据与普通语义测试分别记录 |

普通冻结并集 `cargo t ace-av ace-stdlib case-av-language-parity`；共享层改动按真实消费者追加受影响组。正式规模测量使用 `::performance::` 的定向用例及其串行配置独立执行，普通组按仓规排除，完整 `ace-perf` suite 仍按其显式入口安排。报告同一配置的预热、执行、资源峰值、原红与未跑项。拟验项目均未执行。

## 7. 验收标准

- [x] AC-01 · owner_stage=`work`。V-01/V-02 验证字节、标量及视图的行为，并核生命周期与预算。`plan1132_v01_*` 2 例、`plan1132_v02_*` 3 例全过；每次运行核对 arena 分配/释放逐一对齐、`live=0`；默认预算（1,000,000 步 / 2s / 8 MiB）未改。
- [x] AC-02 · owner_stage=`work`。V-03 到 131,071 标量，前后规模记录支持近线性结论，V-04 保留真实 JSON/CSV 行为。见 §9「work 证据」的前后对照与步进计数；V-04 重放 `plan1124_json_csv` 全过。
- [x] AC-03 · owner_stage=`review`。独立复查实际索引/扫描路径和资源持有，重放选中的正确性反例与关键规模对照，核定规范增量。见 §9 review 记录。
- [x] AC-04 · owner_stage=`merge`。冻结定向规模证据及审定普通组结果，按现行规范沉淀并归档。见 §9 merge 收据。

## 8. 执行步骤

当前 harness 有 TODO 工具时，实施前登记下列任务 ID。首个可执行任务为 T-01，依赖计划均已归档。

- [x] T-01 实测热点并选定优化路径
  - owner_stage=`work`。热点与选中方案见 §9「T-01 实测与选型」；对应 AC-01/02。
- [x] T-02 交付标量访问与范围定位优化
  - owner_stage=`work`。提交 `76bdc8ed1`；V-01/V-02 共 5 例通过，`owned_text::tests` 6 例通过（含游标对拍 `str` 边界表）；对应 AC-01、SD-01。
- [x] T-03 验证长文本与数据消费者
  - owner_stage=`work`。V-03 七个规模用例（`::performance::`）与 V-04 通过，前后对照和受控变异见 §9；对应 AC-02、SD-01/02。
- [x] T-04 独立复审
  - owner_stage=`review`。`76bdc8ed1` 终审通过；下游 15 个消费者包类型检查、对抗性游走探针、`owned_text_incremental` 与 `plan1124_json_csv` 重放见 §9；对应 AC-03。
- [x] T-05 冻结验证与归档
  - owner_stage=`merge`。交付提交 `cf6a84d70` 已快进合入 master，规范两处已沉淀，计划归档；冻结并集三组无新红，存量红原样列明；清理见 §9；对应 AC-04。

## 9. 复审记录

2026-11-24 · `stage: new` · `PLAN-1132 r1` · `outcome: pass` · `next: work / T-01`。当前为实施前草案，T-01～T-05、AC-01～AC-04 均未执行。

### 2026-11-24 · work（T-01～T-03）

实施树 `D:/autostack/.wt/lang-1132/auto-lang`，分支 `plan-1132-dev`，基面 `27a572afb`，代码提交 `76bdc8ed1`。原始日志在 `D:/autostack/plan-artifacts/plan-1132/`（merge 时删除，摘要如下）。测量配置一律为 debug/test 构建、Windows、nextest；规模用例用 `--profile ace-perf`（test-threads=1）。

**T-01 实测与选型**。热点在 `StrCharAt` / `StrLenBytes` / `StrSlice`：`resolve_view_bytes` 每条指令把整个缓冲 `to_vec()`，再由 `char_at` / `scalar_range_to_bytes` 经 `scalars()` 校验全串并收集 `Vec<char>`；这两笔分配都不经 arena 账本（基线全程 arena 分配恒为 18）。落地后又定位到第二处：`MirInstr::View` 等六处把拥有字符串转成视图时每次重新数标量（`scalars(..).len()`），每条指令 O(n)——ASCII 下被 SIMD `count()` 掩盖，多字节输入仍超线性（中文逐索引 1.96s → 6.25s → 22.6s）。

基线（`t01-baseline.log`，sha256 `04d02f7d87b9179c`；平方级在全尺寸下过慢，取有界规模）：

| 输入 | 模式 | 8192 | 16384 | 32768 |
| --- | --- | --- | --- | --- |
| ASCII | 逐索引 | 0.84s | 4.75s | 21.6s |
| ASCII | 相邻短切片 | 0.98s | 6.91s | 25.9s |
| 中文 | 逐索引 | 2.80s | 10.3s | — |

规模翻倍耗时涨 4.5–5.6 倍。**选中方案**：可复用遍历状态（随文本存储的游标），不引入边界索引——索引要多占 4 字节/标量并需计费，游标定长、不分配。每个存储（`StrBuf` 与常量 `StaticText`）各带一个 `TextScan`：`(标量位置, 字节偏移)` 游标、缓存的 UTF-8 有效性和 `(标量数, 字节数)`。读操作只走与上一次访问的距离；回退时取「从游标倒退」与「从头走」的较短者。

**预算与释放边界**。`TextScan` 定长约 24 字节，随存储的 `Rc` 载荷分配与释放，不是 arena 缓冲、不计入步数或槽位预算；运行时默认预算未改。视图共享同一 `StrBuf`，因此子视图延续同一游标；输入替换产生新缓冲，自带新游标，旧视图仍读旧缓冲。存储内容造出后不变（两处构造函数之外没有写入口），缓存不会失效。存储为非法 UTF-8 时游标返回 `None`，调用方回落到原 `char_at` / `scalar_range_to_bytes`，诊断与陷阱不变。取消/墙钟轮询点未改：单次读最坏仍是一次 O(n) 定位，与改前相同。JSON/CSV 入口（`json_value.rs`）每次调用只做一次投影加一次复制，未改动。

**T-02 结果**（`t03-final-plan-cases.log`，sha256 `7e283ac78f4a2fcf`）：

| 模块 / 范围 | 结果 | 耗时 |
| --- | --- | --- |
| `ace-av-core --lib` `owned_text::tests` | 6/6 过（新增 3 例：任意游标到任意边界的双向对拍、状态归属与步进计数、非法 UTF-8 拒绝） | 0.037s |
| `ace-av conformance` `plan1132_text_scan` 非性能 5 例（V-01 ×2、V-02 ×3） | 5/5 过 | 0.389s |

**T-03 结果**（`t02-run6.log` 同批数据，sha256 `8f7d563f74858cbb`；下表取最终树重跑）。每个用例测 32,768 / 65,536 / 131,071 标量三档；「步进」是游标实际走过的字节数，每档恰为「字节数 − 若干」的线性量：

| 用例 | 三档墙钟 | 三档步进（字节） | 131,071 档文本字节 | 用例耗时 |
| --- | --- | --- | --- | --- |
| `v03_ascii_index_scale` | 0.83 / 0.95 / 1.90s | 32767 / 65535 / 131070 | 131071 | 3.7s |
| `v03_cjk_index_scale` | 0.61 / 1.00 / 1.90s | 98301 / 196605 / 393210 | 393213 | 3.5s |
| `v03_mixed_index_scale` | 0.51 / 1.01 / 1.98s | 72087 / 144177 / 288354 | 288355 | 3.5s |
| `v03_mixed_index_view_scale` | 0.49 / 0.89 / 2.17s | 同上 | 288355 | 3.6s |
| `v03_ascii_window_scale` | 0.68 / 1.36 / 2.61s | 98300 / 196604 / 393209 | 131071 | 4.7s |
| `v03_cjk_window_scale` | 0.69 / 1.24 / 2.50s | 294900 / 589812 / 1179627 | 393213 | 4.5s |
| `v03_mixed_window_scale` | 0.72 / 1.36 / 2.92s | 216263 / 432530 / 865061 | 288355 | 5.0s |
| `v04_json_long_text_parse_encode_and_scan` | 4096/8192/16384：0.53 / 0.67 / 1.01s；encode@4096 0.99s | 54062 / 108130 / 216272 | — | 3.2s |

前后对照：ASCII 逐索引在 32,768 从 21.6s 降到 0.83s，131,071 为 1.90s；相邻窗口从 25.9s 降到 0.68s，131,071 为 2.61s。规模翻倍墙钟约 2 倍、步进恰约 2 倍。8 例合计 31.8s，单例最长 5.03s（≤10s）。步进上界判据：逐索引 ≤ 2×字节数，窗口 ≤ 4×字节数，且相邻两档步进比 ≤ 1.1×。

**受控变异**（`t02-mutation.log`，sha256 `444efb5dba89e560`）：把 `seek` 改成每次从头发走后，`v03_ascii_index_scale` 在 32,768 报 536,854,528 步进字节（上界 65536）、`v03_cjk_window_scale` 报 3,221,127,168（上界 393216），而 5 个正确性用例仍全过——规模判据能区分重扫实现，正确性用例不能。变异已还原。

**V-04 重放与范围回归**：`plan1124_json_csv` 全模块、`av_owned_*`、`bstr_1064`、`stdlib_core_945`、`av_wire`、`public*` 并集 193 例，186 过 / 7 红 / 0 跳过，64.5s；`ace-av-core --lib --tests` 147 过 / 1 红 / 1 排除，1.6s。9 个红逐一在基线 `27a572afb` 上重跑（`t03-baseline-reds.log`，sha256 `f3fa4bc41f969cb5`）同样失败、报错一致，属存量红，不是本计划引入：`layout_rejects_non_record_and_empty`、`av_owned_first_case_whole_path_and_live_zero`（分配 3≠2）、`av_owned_r1_worker_memory_hard_gate_parent_sampled`（`AC_AV_CASE_WORKER` 未准备）、`bstr_1064` ×5（`std::list` 的 `fn` 不在源 profile）、`av_owned_recipe_fixture_face_matches_hand_audit`。

**未跑项**：`owned_text_incremental` 未单独重放（它在 `ace-av` 组内，随冻结并集执行）；`cargo t ace-av ace-stdlib case-av-language-parity` 冻结并集尚未执行（当时机器上有 PLAN-1068 会话在编译），留给 merge 在冻结提交上运行。

**新增用例清单**（均在 debug/test 构建）：

| 用例 | 行为与判据 | 实测 |
| --- | --- | --- |
| `owned_text::tests::text_scan_seek_lands_on_str_boundaries_from_any_cursor` | 7 段文本、任意游标到任意边界双向 `seek` 等于 `str` 边界表；末端与越界 | 0.012s |
| `owned_text::tests::text_scan_state_belongs_to_one_storage_and_reports_its_steps` | 同内容两所有者各自游标；倒退取较短路径；步进计数 | 0.032s |
| `owned_text::tests::text_scan_refuses_invalid_utf8_storage` | 非法 UTF-8 拒绝且判定被缓存 | 0.019s |
| `plan1132_v01_scalar_rules_follow_on_owned_view_and_literal` | 拥有文本、嵌套视图、字面量的标量读与区间字节投影，正序与逆序全索引 | 0.063s |
| `plan1132_v01_out_of_domain_access_keeps_the_str_index_result` | 负索引、越界、反向区间保持 `StrIndex` | 0.075s |
| `plan1132_v02_shared_storage_views_survive_input_change_and_release` | 同源子视图交错读、同内容不同所有者、输入替换后重读 | 0.063s |
| `plan1132_v02_new_inputs_never_read_old_boundaries_and_scope_end_releases` | 同一函数轮流读 6 种输入，每次从自身存储读 | 0.064s |
| `plan1132_v02_trap_and_allocation_fault_release_and_leave_the_next_run_correct` | 陷阱与 6 档分配故障后释放对齐，下一次运行读数正确 | 0.110s |
| `performance::plan1132_v03_*_scale` ×7 | 见 T-03 表 | 3.5–5.0s |
| `performance::plan1132_v04_json_long_text_parse_encode_and_scan` | 长文本 JSON 解析后按索引扫描；encode 往返 | 3.2s |

`stage: work | plan_id: PLAN-1132 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1132/auto-lang | branch: plan-1132-dev | base_commit: 27a572afb | code_commit: 76bdc8ed1 | dependency_revisions: auto-down@456c86a（组内兄弟，未改动） | task_ids: T-01, T-02, T-03 | evidence: 见上 | blockers: 无 | next_responsible_role: review`

待复审知悉的事项（不阻塞移交）：

- 现行合同：视图上的 `char_at` 以**存储**为界而不是视图末端（`"A中😀e".slice(1,3).char_at(2)` 得到 `e`），本次原样保留并由 `v01_out_of_domain` 固定；是否应收紧为债务候选。
- `std.json` 自身对长字符串超线性：`encode` 约 1.1·n² 步（4096→1960 万步，8192→7550 万，16384→2.98 亿），`parse` 墙钟超线性而步数线性。不在标量扫描路径上，未改动；债务候选。
- 存量红 9 例见上，归各自所有者。

`stage: goal | plan_id: PLAN-1132 | plan_revision: r1 | round: 1 | from: drafting | to: execution_done | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1132/auto-lang | commit: 76bdc8ed1 | next: review`

### 2026-11-24 · review（T-04）

**局限声明**：本轮复审在实施会话内进行，没有另开独立上下文。结论全部从提交 `76bdc8ed12b40829097d7756a305ecdafcf3b3fb` 的差异与原始产物重建，反例由复审自行挑选；work 记录只当索引，不当证据。

**基线**：实施树 `D:/autostack/.wt/lang-1132/auto-lang`，分支 `plan-1132-dev`，HEAD 即被复审提交，差异基面 `27a572afb`，复审前后 `git status` 均为空；依赖 `auto-down@456c86a` 未改动。规范输入：`docs/specs/auto-av/project.md`、`docs/specs/ace-migration/m2-stdlib-data.md` 在主检出上无未提交改动。

**下游触面（work 未覆盖，本轮补做）**。`StrBuf` 布局与 `StrViewSrc::Static` 载荷类型有变，而 `av-core` 有多个消费者包。对 `ace-abi`、`ace-aac-bridge`、`ace-comptime`、`ace-lowering`、`ace-m2-build`、`ace-native`、`ace-source-cte`、`ace-av`、`ace-av-core` 及五个 `ace-aac-*-conformance`、`ace-stdlib-conformance` 共 15 包做 `cargo check --all-targets`：`Finished dev profile`，0 错误（`r01-consumers-check.log`，sha256 `f6b4c92fe7bbcaf2`）；`ase-m0` 单独检查与根工作区 `auto-lang-ace-host --all-targets` 同样通过。工作区级 `--workspace --all-targets` 被 `ace-text-runtime` 的 no_std panic 配置挡住，与本次改动无关，记为 D-1132-ACE-WORKSPACE-CHECK。

**行为证据**（被复审提交，debug 构建）：

| 检查 | 命令 / 方法 | 结果 |
| --- | --- | --- |
| 对抗性访问序列（复审自选，临时探针，未入库） | 1,792 标量混合文本上 20,000 步游走：步长取自另一段文本的码点（−4…+4，前后往返，越界拒步），每步读 `char_at(pos)` 并取 `slice(pos, pos+3)` 的字节数，程序内折叠值与 Rust 模型比对 | 通过，0.85s（`r01-adversarial-probe.log`，sha256 `bbc01263812d79de`） |
| `owned_text_incremental`（T-02 要求，work 未跑） | nextest 过滤 | 2/2 过 |
| `plan1124_json_csv`（V-04）单独计数 | nextest 过滤 | 37/37 过 |
| `plan1132_text_scan` 非性能 5 例 | nextest 过滤 | 5/5 过 |
| `plan1132_text_scan::performance` 8 例 | 与 work 末次运行同一棵树，复用证据 | 8/8 过，3.2–5.0s |

探针前三次失败均为探针自身问题（`let` 误当可变、静态展开超出 MIR 表项预算 65536、循环计数器未归零导致与模型错位 8 位），修正后通过；未据此改动产品，也未放宽任何断言。

**逐项核对**：

- AC-01 `pass`：V-01/V-02 断言逐条对读——首末标量、嵌套/空/末端切片、负索引与越界区间保持 `StrIndex`；每次运行比对分配与释放 id 集合且 `live=0`；默认预算未改。
- AC-02 `pass`：三档规模的值等于标量模型；游标步进每档为线性量且相邻两档比 ≤ 1.1；受控变异（`seek` 每次从头）使规模用例在 32,768 处报 5.4 亿 / 32 亿步进而正确性用例全过，判据有效。
- 契约保留：`StrCharAt` / `StrLenBytes` 在游标返回 `None`（非法 UTF-8、越界、反向存储区间）时回落到原 `char_at` / `scalar_range_to_bytes`，诊断相同；`StrSlice` 的界检查表达式未变。视图共享同一 `StrBuf` 故延续同一游标；存储造出后只有 `set_error_origin` 一处原地写且不动字节，缓存不会失效。
- 预算与资源：`TextScan` 定长、不分配、不计步；首次访问做一次 O(字节) 的 UTF-8 校验和一次 O(n) 的标量计数，量级与改前每次调用的成本相同；未新增分配或取消轮询点。
- 测试纪律：新增 16 例（单元 3、正确性 5、规模 8），另有 2 处既有用例的构造适配；新增用例最长 5.03s；测试内只走进程内前端（解析/降级/校验），不调用 cargo；构建为 dev profile，`--profile ace-perf` 只是 nextest 调度配置。
- 遗漏/延后扫描：work 记录如实披露 `owned_text_incremental` 与冻结并集未跑，前者本轮补跑，后者留给 merge。无未批准的范围缩减；两处测试文件的改动仅为适配 `Static` 的新构造。
- 规范增量：SD-01、SD-02 均为 `modify`，目标文件存在；`touched_goals` 的 `GOAL-002` 见 `docs/specs/goals.md`。待 merge 沉淀的正文要点——SD-01 写入每个文本存储的可复用扫描状态、线性读成本、适用输入（拥有文本、其视图、常量字面量）、资源归属与失效条件、回落规则；SD-02 写入 JSON/CSV 入口对文本路径的复验结果、入口预算口径（1,048,576 字节）与长字符串下 `std.json` 自身的超线性成本。

**发现**（均不在本计划验收范围内，已登记 `KNOWN-DEBT-AND-RISKS.md`）：D-1132-CHARAT-VIEW-BOUND、D-1132-JSON-LONG-TEXT-COST、D-1132-BASELINE-REDS、D-1132-ACE-WORKSPACE-CHECK。无 in-contract 缺陷。

**留给 merge 的门**：冻结并集 `cargo t ace-av ace-stdlib case-av-language-parity` 在 `76bdc8ed1` 上执行；存量红 9 例须原样列明，不计绿。

`stage: review | review_scope: final | reviewer_identity: 实施会话内复审（无独立上下文，见局限声明） | plan_id: PLAN-1132 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1132/auto-lang | branch: plan-1132-dev | reviewed_commit: 76bdc8ed12b40829097d7756a305ecdafcf3b3fb | base_commit: 27a572afb | dependency_revisions: auto-down@456c86a | spec_inputs: docs/specs/auto-av/project.md, docs/specs/ace-migration/m2-stdlib-data.md（无未提交改动） | acceptance_results: AC-01 pass, AC-02 pass, AC-03 pass | pending_closeout_gates: 冻结并集三组 | findings: 无 in-contract 缺陷；4 项范围外债务已登记 | evidence: 见上 | next: merge`

`stage: goal | plan_id: PLAN-1132 | plan_revision: r1 | round: 2 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1132/auto-lang | commit: 76bdc8ed1 | next: merge`

### 2026-11-24 · merge（T-05）

`PLAN-1132:r1` 合并收据，逐检查点记录。

**`prepared`**。复审基线 `76bdc8ed1`。规范沉淀写成纯文档后继提交 `8982c006b`（`docs/specs/auto-av/project.md` 新增「PLAN-1132」节；`docs/specs/ace-migration/m2-stdlib-data.md` M2-B 新增第 4 小节），随后分支变基到 master `e9951b370`：`git range-diff 27a572afb..8982c006b e9951b370..HEAD` 两项全等，映射 `76bdc8ed1 → 2b1b6e3e7`、`8982c006b → cf6a84d70`。master 自基面起新增的提交未触及 `experimental/ace/` 与本计划的任何文件，复审证据继续有效。交付提交 `cf6a84d70a012a1c32c02d5731dedea2f7ee6d0d`，其 `experimental/` 与被复审提交零差异。

**冻结并集**（在 `cf6a84d70` 上，debug 构建；工具按 `--prepare-only --debug-tools` 准备，清单 `target/test-groups/prepared/7bb5045e683d8c11-debug`，配置 sha256 `a560d219…8a5f`）。驱动不接受一份同时覆盖 nextest 组与 case 组的清单，因此按仓库批量回归的做法分两个 runner 分区执行；准备 23:35:28–23:37:39（nextest 124s、case 7s）。

| 组 / 分区 | 执行 | 结果 | 耗时 |
| --- | --- | --- | --- |
| `ace-av`（`av-core` + `av`，`--lib --tests`，排除 `::performance::` 与 T3 项） | 1757 | 1711 过，46 红，0 跳过 | 53.4s |
| `ace-stdlib` | 2 | 2 过 | 4.5s |
| `case-av-language-parity`（AV 腿；其余目标按设计未选） | 574 检查 | AV 570 过 / 2 FAIL / 2 ERROR | 68.0s（空闲机器重放） |

**基线对照**。在同一实施树检出 master `e9951b370`（不含本计划）跑同样的并集：`ace-av` 执行 1749、同样 46 红——按用例名比较，新增 0、消失 0（多出的 8 例是本计划的规模用例，全部通过）；`ace-stdlib` 同样通过；`case-av-language-parity` 同为 570 / 2 / 2 且用例相同。**本计划没有引入任何新红。**

`ace-av` 的 46 个存量红（按模块）：`stdlib_asm_972` 13、`stdlib_sys_973` 11、`bstr_1064` 5、`kv_zip_1064` 4、`resource_915` 3、`sys_d01_d06_1064` 3、`av_owned_recipe` / `av_owned_first_case` / `av_test_batch` / `component_event_sessions_1106` / `probe972` / `v10_layers_972` 各 1、`ace-av-core layout::tests` 1。`case` 组的 4 个：`av.parity.1082.empty-array-rejects`、`av.parity.1084.boxed-nil-arithmetic-script-catch`（FAIL），`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`（ERROR：`av.resource.execution-wall: foreign call exceeded wall budget`，torch 外部调用撞墙钟预算）。

**环境抖动记录**：本计划分支上该 `case` 组共跑三次。第一次（23:39，机器上有其他会话在编译）5 红 ERROR，重放（23:50，12 个外部编译进程）4 红 ERROR，空闲机器（23:59）2 红 ERROR 且与基线相同；多出的 `py.slicing.1127.torch-zero` / `torch-negative` / `av.parity.1094.py-dispatch-dual-len` 均为同一 `execution-wall` 报错，属负载所致，不计入红。

**门禁结论**：三组在交付提交上无回归；上述存量红原样列明，**不计绿**，归各所有者（见 D-1132-BASELINE-REDS）。一次误用记录：首次准备未带 `--debug-tools`，驱动开始以 `--release` 构建 `abi-worker`，发现后立即终止并改用 debug 工具重来，未采用任何 release 构建产物。

原始日志（`D:/autostack/plan-artifacts/plan-1132/`）：`m01-av.log` sha256 `d1ebb02560f9bb3b`、`m01-base-av.log` `7bae2862b52145b1`、`m01-case.log` `14cac41a811be0ad`、`m01-case3.log` `18ebe290a302021d`、`m01-base-case.log` `8b1bc149a10e68c1`。

**`landed`**。合入前 `wt-guard.ps1` 对 `D:/autostack/.wt/lang-1132/auto-lang` 与 `…/auto-down` 均报 clean，两树 `git status` 为空；主检出 `git merge --ff-only plan-1132-dev` 成功，无合并提交，master 尖端 = `cf6a84d70a012a1c32c02d5731dedea2f7ee6d0d`，线性历史 `e9951b370 → 2b1b6e3e7 → cf6a84d70`。主检出上未另跑冒烟：那里有其他会话未提交的 `experimental/ace/aac/mir/*.at` 与 `tests/aac-syntax/semantic_driver.at`，不宜在其上构建；交付树的验证在实施树内完成，落地后 `experimental/` 与 `docs/specs/` 同交付提交零差异。

**`canonical_verified`**。落地提交中的规范文件：`docs/specs/auto-av/project.md` sha256 `96c3b70d2002e4e1…`、`docs/specs/ace-migration/m2-stdlib-data.md` sha256 `19783b08536f1b36…`（master@`cf6a84d70`）。SD-01 与 SD-02 的正文要点与复审记录一致；`new_spec_components` 为空（两处都是对既有文档的 `modify`），`touched_goals` 为 `GOAL-002`。未写任何旧 ledger（`.autoos/specs.json`），未创建 `docs/plans/attachments/`。

**落地不是部署**：本计划改动的是 AV 运行时库与测试，没有面向产品的发布二进制或 web bundle 需要重建；准备阶段产出的 worker 与测试二进制都在实施树的 `target/` 内，随实施树删除。

**批量回归到期检查**：`docs/plans/.last-batch-regression.json` 的 `last_covered_plan_id` 为 1126（2026-11-23T00:03Z）；1132 不能被 5 整除，收据未满 48 小时——**未到期**，不触发 `cargo t all`。

**`archived`**。`completion_kind: delivered`。计划以 `git mv` 移到 `docs/plans/archive/1132-av-unicode-text-scan-performance.md`，`status: archived`，T-01～T-05 与 AC-01～AC-04 共 9 项全部勾选，`current_step: 5 / total_steps: 5`；文内指向规范的相对链接已改为从归档目录出发并逐个确认存在，`KNOWN-DEBT-AND-RISKS.md` 的四处指向改为归档路径，规范里指向本计划的链接指向归档路径。

`stage: merge | plan_id: PLAN-1132 | key: PLAN-1132:r1 | outcome: pass（待清理） | delivery_commit: cf6a84d70a012a1c32c02d5731dedea2f7ee6d0d | review_mapping: 76bdc8ed1 → 2b1b6e3e7 | canonical: docs/specs/auto-av/project.md@96c3b70d2002e4e1, docs/specs/ace-migration/m2-stdlib-data.md@19783b08536f1b36 | archive: docs/plans/archive/1132-av-unicode-text-scan-performance.md | gates: 冻结并集三组无新红，存量红 46 + 4 原样列明 | next: cleaned`

归档簿记（计划归档 + 债务台账 D-1132-* 四条）提交为 master `2c979dac6`。

**`cleaned`**（2026-11-25 00:05 +08:00）。移除前复核：`plan-1132-dev` 尖端 `cf6a84d70` 已是 master 祖先，实施树 `git status` 为空；`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1132/auto-lang` 与 `…/auto-down` 再次报 clean。随后 `git worktree remove` 两个树（均 exit 0，组内 26 GB 构建中间产物随之删除、不回收）、`git branch -d plan-1132-dev`（was `cf6a84d70`）、`rmdir` 组目录。复核：两仓 `git worktree list` 均无 `lang-1132`，`git branch --list 'plan-1132*'` 为空，组目录不存在。

**路径对账**。本计划的输出只落在三处：实施树内 `target/`（含 `test-groups/run-*`，随实施树删除）、材料目录 `D:/autostack/plan-artifacts/plan-1132/`、系统临时目录里的一个收尾脚本（已删）。没有其他盘符或散落的 `planNNN-*` 目录，未建 `D:/autostack-build`。证据已全部折叠进本文件 §9，材料目录整目录删除：36 个文件、74,897 字节，无具名持有。

**登记表**：`.retention/policy.json` 新增 `plan-1132` 的计划条目与 scope 条目（`status: deleted-at-merge`、`cleanup_status: cleaned`、`holds: []`）及一条 merge closeout，`last_merge_closeout` 更新；写入前留 `policy.json.bak-plan1132`。流程疏漏如实记录：该 scope 开工时没有登记为在途，于收尾直接登记为已删除。

主检出上与本计划相关的改动为零；仍留有其他会话未提交的 `experimental/ace/aac/mir/*.at` 与 `tests/aac-syntax/semantic_driver.at`，未触碰，归其所有者。

`stage: merge | plan_id: PLAN-1132 | plan_revision: r1 | outcome: pass | delivery_commit: cf6a84d70a012a1c32c02d5731dedea2f7ee6d0d | canonical: docs/specs/auto-av/project.md, docs/specs/ace-migration/m2-stdlib-data.md | archive: docs/plans/archive/1132-av-unicode-text-scan-performance.md（2c979dac6） | cleanup: worktree ×2、分支、组目录、plan-artifacts/plan-1132 均已移除，wt-guard clean | pending_merge_gates: 无 | holds: 无`

`stage: goal | plan_id: PLAN-1132 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | worktree: 已移除（原 D:/autostack/.wt/lang-1132/auto-lang） | commit: cf6a84d70 | next: done`

## 10. 待澄清事项

优化结构及量化口径由 T-01 根据实测选择。若可行方案需要新增公共操作、修改现有预算或改变共享类型布局，记录差异及下游影响供该项实施决策。
