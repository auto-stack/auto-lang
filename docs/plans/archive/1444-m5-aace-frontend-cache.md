---
plan_id: PLAN-1444
status: archived
feature_name: "M5 · 生成前端六轴身份与持久解析缓存"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 5
total_steps: 5
---

# [PLAN-1444] M5 · 生成前端六轴身份与持久解析缓存

## 0. 变更摘要

用两套真实生成包把已有的前端身份判断接到持久缓存读写处。首批只缓存一个真实解析结果，证明错版拒用、失败保旧、冷建修复和下一进程命中。

## 1. 目标

同源同版可以跨进程读取并消费真实结果，命中时不再调用解析生产者。换包、换目标、改源码或缺少前端证据时绝不热用错版。记录实际拒因及结果字节，供 M5 SDK 后续接入。

## 2. 架构方案

沿用 `aac/store/store.at` 的 `frontend_identity_key`、`bound_build_identity`、`restore_bound_admit` 和 `publish_guarded_code`，结合 `aac/driver/query.at` 的 `frontend_fact_key` 与 `frontend_reuse_bound`。新建独立缓存命名空间，不迁移旧 AV 存储。Auto 判断准入，宿主只负责物理读写和调用生成版。

## 3. 技术栈

Auto 身份及查询模块、AV、受管存储、1438 真实装配和 Rust 跨进程测试。只缓存规范化 CST，实际解码后由消费者读取节点及其区间。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-incremental-driver.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../../design/strategy/v06-m5-delivery-roadmap.md#spark)

[1437](../../reports/plan-1437.md) 的 `crates/av/src/session.rs` 解决原持久会话缺前端记录时的严格恢复。[1438](../../reports/plan-1438.md) 可从外部生成模块重开装配。`tests/incremental/tests/store.rs` 已核身份和准入码，三者尚不能单独证明某个生成版解析结果真的从持久库恢复。`crates/av/src/cache.rs` 提供存储开关和封装读写的实现参照。

**并行边界。** 独占新 Auto 模块、增量 store 测试增量和专用示例。使用已交的装配产物及现有存储，不等 1442，不改 1437 的兼容策略或 1430、1432 的入口。排除通用二进制缓存、SDK 安装和 IDE 会话。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。可与其余三案并行。键中区分编译器实现与生成前端六轴。只验本机真实命中和错误身份拒用，目标机装载另验。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 在新增 `aac/store/frontend_cache.at` 定义每条记录所需的来源。由已核装配取得 schema、profile、Overlay 顺序、方言映射、生成器及产物摘要，分开记录含实现身份的构建键、工具与目标、输入字节、查询种类及适用依赖。缺少必需身份时拒绝复用，避免拼接歧义。拒绝将标签或包内自报字段当作唯一预期。
2. 新增 `tests/aac-syntax/examples/m5-frontend-cache.rs` 用 `reopen_assembled_profile` 和真实执行结果驱动冷建。选择一份规范化 CST，固定解码规则和下游节点、区间读取。另起进程从受管存储恢复，先走 Auto 的键、依赖与内容校验，再解码使用。对照强制冷建和独立节点预期。命中验证禁用解析生产者，解码失败须转为明确拒绝。
3. 写回先准备再提交，失败、取消、过期和数据损坏分开记录。读到坏件后用实际原文重建，成功才发布新记录。用独立进程核失败前后的可见集、修复后真实热用及返回旧配置时的隔离。记录如何接入正式 SDK，不修改产品默认缓存。

交付时在上述路线回填提交、已验证的调用者、剩余接入和 M8.5 适用项，单独标明研发线与产品线的适用范围。

### 交付回填（2026-12-24，merge/archive）

- **研发线提交**：`auto-lang/aace-dev@3833e43316087d47a66e3cf0f09409026c03abe2`（四提交链：实现 `9fc65f917750cbc58b4753ba85716989af5594e4`、复审修复 `54c1df3b129fac50c43533d38e67b898e50da528` 与 `5b7522f7e0d68763ae2197e26853bf99ed3f02df`、文档/复审 `3833e43316…`；变基自 `aace-dev@59530ad224`，`git range-diff` 对原 `68a8f25d8` 链四提交逐项等价 `=`）。`master` 仅留计划/报告/复审/路线簿记；本计划不改产品线默认缓存、旧 AV 存储或 SDK。
- **已验证调用者**：`tests/aac-syntax/examples/m5-frontend-cache.rs`（15 用例，含两套真实锁闭包、独立 worker 进程、模板有效代与损坏可见代→新代修复链路）、`tests/incremental/tests/store.rs`（8 新用例 + 支持模块 `frontend_cache_cases.at`）、冻结并集 `ace-aac ace-aac-incremental ace-aac-frontend` 全部通过；SD-01 已落在 `docs/specs/auto-ac/aac-incremental-driver.md` 的 PLAN-1444 节。
- **剩余接入**：SDK/查询主路径/目标切换接入与真实产品默认缓存采用留给 M5 后续/M8.5；`crates/av` 与旧持久会话兼容策略未改，旧 `session_restore` 用例在并集中实跑通过。
- **M8.5 适用项**：Windows、Aunix、独立目标机装载、交叉制备、其他 ACE 实现组合与独立 SDK 更新/错目标拒绝/离线回退实机验证交 M8.5；原键原地修复损坏受管块未验证，已交隔离新代 + 可见指针切换（§10）。源码绑定基线保持 `profiles.locked.json` 与 `auto-parser@8125b5c`。
- **适用范围单列**：研发线 `aace-dev` 交付生成前端解析缓存的 Auto 身份/准入/写回策略与验证身体；产品线默认缓存未切换、未迁移。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 身份与准入函数 → 生成版解析事实在实际写入和恢复处的约束 | 同源异配置不能跨包误复用 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo test --offline -p ace-aac-incremental-conformance --test store`，`cargo build --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`，`cargo test --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`，`cargo t ace-aac ace-aac-incremental ace-aac-frontend`。示例验证从 `$P` 启动独立冷建和恢复进程，使用实际生产的包、同一受管库和隔离副本。按实际存储依赖补受影响组。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 同一适用样本，用 auto 和 auto-plain 执行 A 冷建、A 重开、B 冷建、B 重开、回 A。另取以 `#[script]` 起始、main 返回 42 的样本，分别核 `file-mode-item` 有无 | 同版命中时生产者调用为零且树可解码、切片正确。首次 B 不能复用 A。回 A 与强制冷建一致。只比较键或计数不通过 |
| V-02 | 对合法记录独立改六个身份轴，每次只改一个并更新外层完整性。另测仅换实现身份及改输入、依赖、工具、目标、缺身份和无效装配 | 六次错配均拒热并能定位对应差异。无效包在装配处拒绝，不能算作缓存拒绝。保留构建键不变并去掉前端比较时反例必须变红 |
| V-03 | 截断有效载荷，改引用，注入取消、过期和提交失败，再正常冷建修复并新启进程 | 坏件不进消费者。失败不发布半件，不破坏其他有效版本。修复后下一次命中并读回实际节点与源码区间，旧 AV 兼容用例保持 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明真实冷热读、六轴失效和构建身份隔离，保留单轴反控与真实换包两类证据。
- AC-02 · work · V-03 证明损坏、失败、取消和修复在下一进程可辨，旧库语义不变。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · Spark 冻结复验通过，回填研发提交、规范和 M8.5 适用项，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1444-dev` 专树 `~/.codex/worktrees/lang-1444/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1444`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [x] T-01 · work · 在新增 `tests/aac-syntax/examples/m5-frontend-cache.rs` 建两套实际解析、独立消费和强制冷建预期。V-01，AC-01。
- [x] T-02 · work · 接 T-01，新增 `aac/store/frontend_cache.at`，接实际读写，在 `tests/incremental/tests/store.rs` 通过 `run_files_str` 增加单轴反例。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，在示例补故障注入与独立进程恢复，核解析调用次数、节点、区间及旧格式回归。V-01～V-03、§6 固定组，AC-01、AC-02。
- [x] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [x] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1444 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1444 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

2026-12-24 · stage: work · PLAN-1444 r2 · outcome: execution_done · next: review（AC-03）。专树 `~/.codex/worktrees/lang-1444/auto-lang`（`plan-1444-dev`），基线 `aace-dev@68a8f25d8`，实现提交 `fd99c24be3`（8 文件，+3537/-0；`Cargo.lock` 仅加 `ace-artifacts` 一行；`tests/aac-syntax/Cargo.toml` 加同依赖）。新增 `aac/store/frontend_cache.at`（固定顺序 26 字段记录、规范化 CST `parent kind start end flags field` 解码与覆盖校验、0..11 准入码与 1..18 单轴定位、prepare/guarded 发布）、`tests/incremental/support/frontend_cache_cases.at`、`tests/incremental/tests/store.rs` 新增 8 测试与 `tests/aac-syntax/examples/m5-frontend-cache.rs` + `m5-frontend-cache-driver.at`；SD-01 已写入研发线 `docs/specs/auto-ac/aac-incremental-driver.md`（PLAN-1444 节）。真实包为锁定 `fixtures/aace-frontend/{auto,auto-plain}` 经 `publish_assembled_profile` 原子装配、`reopen_assembled_profile` 纯磁盘重开；显式预准备命令（构建阶段，不在用例内编译）`cargo build --offline -p ace-aac-syntax-conformance --example m5-frontend-cache` 后 `target/debug/examples/m5-frontend-cache prepare --config auto`（10.1s）与 `--config auto-plain`（10.0s），准备产物在 `~/autostack/plan-artifacts/plan-1444/prepared/<config>/<sources-id>/`；缺失/过期时用例具名 `PREPARATION MISSING`。示例 15 新用例全部 PASS（≥`cargo test --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`，套件并行总墙 8.94s；单用例实测：v01_auto_cold_reopen_and_forced_cold_parity 7.61s、v01_auto_plain_cold_reopen_parity 8.78s、v01_cross_package_b_miss_and_cold_isolation 6.32s、v01_return_to_a_after_b_matches_forced_cold 7.81s、v01_script_sample_file_mode_presence_auto_vs_plain 5.83s、v02_frontend_six_axes_refuse_and_locate 3.58s、v02_build_impl_tool_target_and_input_deps_refuse 3.28s、v02_missing_identity_and_invalid_assembled_bundle 2.31s、v03_corrupt_truncated_and_changed_reference_refused 3.69s、v03_cancelled_restore_refused_without_consumption 1.68s、v03_expired_record_refused_without_consumption 2.64s、v03_cancel_and_commit_failure_publish_keep_visible_set 8.18s、v03_corrupt_store_copy_refused_and_original_intact 7.11s、v03_corrupt_read_repairs_new_generation_and_switches_visible 8.93s、v03_repaired_generation_next_process_hits_and_reads_nodes 8.58s；均 ≤10s）。增量 store 命令 `cargo test --offline -p ace-aac-incremental-conformance --test store` 11/11 PASS（3.46s；新 8 用例单独实测：5.14、2.77、2.02、1.97、1.84、1.80、1.61、1.23s，均 ≤10s）。固定并集 `python3 scripts/fixed-tests.py ace-aac ace-aac-incremental ace-aac-frontend --prepare-only`（13.57s）后 `cargo t ace-aac ace-aac-incremental ace-aac-frontend`：三组均 PASS（ace-aac 28/28 6.18s；ace-aac-incremental 37/37 9.54s，含旧 AV/session_restore 兼容用例全部执行；ace-aac-frontend 98/98 + 3 个既有 ignored 排除 93.78s）；driver 109.54s，gate_passed=true，source_state=ee454ff0…。缺口/边界：宿主的损坏库修复走隔离新代 `gen1` + 成功提交后原子可见指针切换（未验证原键原地修复），损坏副本读取记 `2`、原库仍可热读；不改产品默认缓存/SDK/旧 AV 存储；Windows/Aunix/目标机装载交 M8.5。待复核/收尾：AC-03 独立复审（SD-01 与 V-01..V-03 证据/反控），AC-04 冻结并集合入 `aace-dev`、回填提交/路线/档案、批量回归到期核查与守卫清理。
2026-12-24 · stage: work · PLAN-1444 r2 · outcome: execution_done（复审有界修复后）· next: review 复看（AC-03）。`plan-1444-dev@fa756dae92` + `@921deb54f7`（相对基线 `aace-dev@68a8f25d8` 三提交：实现 `fd99c24be3` + 修复 `fa756dae92`、`921deb54f7`）。关闭复审发现：F-01 准备阶段模板有效代 + V-03 同一链路篡改可见 `gen0`→独立进程读坏件拒用（`store_corrupt`/2、零节点、指针仍 `gen0`）→按实际原文隔离新代 `gen1` 冷建→提交成功后才原子切换可见指针；F-02 宿主真实 `ManagedStore::put_artifact` 同键异载荷 `Conflict` 提交失败（改 `valid_until`）映射 `commit-failed=2`、`worker_status=host_commit_failed`，可见集/指针与既有有效版本不变，取消仍 `4`；F-03 移除重复 `status`/`producer_calls`、`TIMING` 仅 `M5FC_TIMINGS` 开启、`git diff --check` 干净；F-04/F-05 SD-01 精确表述进程隔离范围（V-01/V-03 宿主流程 worker 进程；V-02 及部分 V-03 记录级检查进程内 Auto 驱动仍零生产者）与 `PREPARATION MISSING`/`PREPARATION STALE` 区别；F-08 删除同义切片断言保留独立参考行等价与 `fn/main/42/return` 切片检查。准备阶段 `cargo build --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`（2.79s）+ `prepare --config auto|auto-plain`（模板检查缓存命中；源变更时编译+模板冷建 13.8s/配置量级）；测试不编译。冻结提交 `921deb54f7` 实测：`cargo test --offline -p ace-aac-incremental-conformance --test store` 11/11 PASS 3.47s；`cargo test --offline -p ace-aac-syntax-conformance --example m5-frontend-cache` 15/15 PASS 套件墙 5.95s，单用例：v01_cross_package_b_miss_and_key_isolation 0.045s、v01_cold_builds_match_prepared_forced_build 4.35s、v01_reopen_hits_match_forced_build_and_reference 3.86s、v01_return_to_a_after_b_matches_forced_cold 3.26s、v01_script_sample_file_mode_presence_auto_vs_plain 5.95s、v02_frontend_six_axes_refuse_and_locate 3.43s、v02_build_impl_tool_target_and_input_deps_refuse 3.62s、v02_missing_identity_and_invalid_assembled_bundle 1.17s、v03_corrupt_truncated_and_changed_reference_refused 1.89s、v03_cancelled_restore_refused_without_consumption 1.15s、v03_expired_record_refused_without_consumption 1.21s、v03_cancel_and_commit_failure_publish_keep_visible_set 4.97s、v03_corrupt_store_copy_refused_and_original_intact 4.84s、v03_corrupt_visible_store_read_refused_then_repair_switches_visible 3.77s、v03_published_generation_next_process_hits_and_reads_nodes 3.25s。冻结并集（机器空闲）：`python3 scripts/fixed-tests.py ace-aac ace-aac-incremental ace-aac-frontend --prepare-only` 2.43s → prepared/33b47b5f…；`cargo t ace-aac ace-aac-incremental ace-aac-frontend` → `run-zmv3lhc1/results.json`：gate_passed=true，source_state==prepared_source_state==33b47b5fcce0d4abae9304d6e0d835c1274b585d717deb338016d57874ff8343；ace-aac 28/28 5.968s、ace-aac-incremental 37/37 9.455s（含旧 session_restore 兼容用例）、ace-aac-frontend 98/98 + 3 既有 ignored 排除 95.834s；driver 111.30s。
2026-12-24 · stage: review · PLAN-1444 r2 · outcome: pass（final）· reviewed_commit `5b7522f7e0d68763ae2197e26853bf99ed3f02df`（变基后三提交链 `9fc65f9177`/`54c1df3b12`/`5b7522f7e0`；文档后继 `3833e43316` 仅 SD-01 叙述收紧与复审记录）。独立只读复审：`docs/reviews/plan-1444.md`。初审 `fd99c24be3` 判 `needs_fix`（F-01 V-03 损坏→修复链路缺口、F-02 真实宿主提交失败未测、F-03 重复字段/时序噪声、F-04 SD-01 准备文案），有界修复 `54c1df3b12`+`5b7522f7e0` 后定点复看判 `pass`：F-01 模板有效代卷入同一链路（篡改可见 gen0→独立进程读坏件拒用且指针仍 gen0→隔离 gen1 冷建提交后才切指针）、F-02 真实 ManagedStore 同键异载荷 Conflict 映射 commit-failed=2 且保可见集/旧有效版本、F-03/04/05/06/07 已闭；F-08 空转切片断言已删、保留行等价与具体切片；残余 `sum(s.len())==sum(s.len())` 无信息断言为报告备注非阻塞。SD-01 叙述与实现一致。变基到 `aace-dev@59530ad224` 经 `git range-diff` 四提交逐项等价；变基后 HEAD `3833e43316` 重新准备/复跑：build 5.19s、prepare auto/auto-plain 各 ~0.5s（源绑定快照/模板命中）、store 11/11 PASS 3.45s、example 15/15 PASS 6.09s 墙（单用例 0.04–5.47s 均 ≤10s）。固定并集首次在变基后运行因基线新并入的 `m4::checked_events::*` 需要 `AAC1053_GEN1_DIR`（PLAN-1406/1430 预制入口）未设而红 12 项（与本案改动无关）；已在 `$P/gen1-final` 显式预制 Gen1 compile entry 后重跑三组并集（结果见 merge 收尾记录）。批量回归到期核查：1444 非 10 倍数且 M5 未签收，不触发。

2026-12-24 · stage: merge · PLAN-1444 r2 · outcome: pass（交付、归档与清理完成）· landing `aace-dev@59530ad224..3833e43316087d47a66e3cf0f09409026c03abe2`（fast-forward；`git range-diff` 四提交逐项等价）；最终 HEAD 干净。基线新增的 `m4::checked_events::*` 需要 `AAC1053_GEN1_DIR`：首次并集在未设该基线前置时红 12 项（与本案改动无关，`run-_yfolkmq` 记录），在 `$P/gen1-final` 显式制备 Gen1 compile entry（runtime build 1.32s + tools build 15.30s + prepare-gen1 84.38s，含 bridge/worker 工具）后复跑：`python3 scripts/fixed-tests.py ace-aac ace-aac-incremental ace-aac-frontend --prepare-only` 3.00s → `prepared/70feb6581b69a9d0/prepared.json`；`cargo t ...` → `target/test-groups/run-imoa6eld/results.json`：gate_passed=true，source_state == prepared_source_state == `70feb6581b69a9d0e3c0caae888e6e46c9643675b681596a2073c305242c1665`；ace-aac 28/28 6.301s、ace-aac-incremental 37/37 9.616s（旧 session_restore 兼容全部执行）、ace-aac-frontend 118/118 + 3 既有 ignored 排除 19.090s，driver 35.042s。最终提交上构建 5.19s、prepare 缓存命中 0.52/0.50s、store 11/11 PASS 3.45s（墙 6.14s）、example 15/15 PASS 5.47s（墙 9.66s，单用例 0.04–5.47s）。批量回归到期核查：1444 非 10 倍数且 M5 未签收（1441 等未齐），不触发 `cargo t all`。清理：工作树 `~/.codex/worktrees/lang-1444/auto-lang`（9.3G，零符号链接、干净且已合入）与分支 `plan-1444-dev` 移除；计划暂存 `~/autostack/plan-artifacts/plan-1444`（41,720 项 / 427,045,188 B / 0 链接，含准备快照/模板/Gen1 前置与探针证据）已删除并折叠摘要，更新 `.retention/policy.json`；无具名未闭 hold。
## 10. 待澄清事项

若现有受管库无法在原键修复损坏，存储负责人须先验证隔离新代及可见性切换。涉及旧格式迁移、降低校验或更改全局淘汰策略时保留阻断另议。
