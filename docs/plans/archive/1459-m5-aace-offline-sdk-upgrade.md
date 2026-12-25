---
plan_id: PLAN-1459
status: archived
completion_kind: delivered
feature_name: "M5 · 离线 SDK 升级与缓存回退"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1442, PLAN-1444, PLAN-1451, PLAN-1453]
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1459] M5 · 离线 SDK 升级与缓存回退

## 0. 变更摘要

**P0 · executing 3/6 · 等待 1455 生效。** T-01～03 已完成，专树保留 `901855a5b6`。T-04 迁移复验、独立复审和主线合入待执行。在空白离线消费工程联测真实包的升级、跨进程缓存与可恢复安装。插件另交 1461。

## 1. 目标

A 可用时，验证合法的不同版本 B、拒绝无效 B，并用实际解析结果和缓存读取证明断电式中断、回退与重启后只使用完整且匹配的一代。

## 2. 架构方案

SDK 的受信交付清单决定可安装内容，解析缓存按 1444 的身份独立核验。每次先在隔离目录复建、预检与真实消费，再切换活动版本。保留上一个完整版本，恢复时重新验证。

## 3. 技术栈

Spark Linux ARM64，Rust SDK 交付工具、标准库消费模板、Auto 解析缓存和离线 shell 复建。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-source-frontend.md)

[1442](../../reports/plan-1442.md) 的 20 例已含候选预检和回退。[1444](../../reports/plan-1444.md) 已能跨进程重开。两者尚需用同一组有真实内容差异的包验证更新、恢复和缓存是否指向同一代。

以 [1451](../../reports/plan-1451.md) 同版锁和 [1453](../../reports/plan-1453.md) 恢复交件为输入。`auto-parser@c72274ca` 为当前来源，`8125b5c` 只作有记录的历史对照。区分 SDK 版本、生成器提交和配置身份。

## 5. 详细设计

1. 只改 `tests/aac-syntax/examples/m5-frontend-sdk.rs`、`tests/aac-syntax/fixtures/m5-sdk-consumer/` 的 `src/main.rs`、`verify.sh` 与使用说明。只读 `m5-frontend-cache.rs`、`aac/store/frontend_cache.at` 和装配模块，调用真实缓存入口。
2. 独立生成两份可验证的发布清单及对应包，分别固定外层可信摘要、配置、目标、来源和可观察差异。使用获准的测试配置构造 B，在专属目录对照直接解析。不改 1451 锁，禁止只改版本字符串。
3. 空工程仅可访问交付件与约定工具，禁止回读仓库或开发缓存。逐次记录活动指针、包与缓存身份、真实解析结果和命中来源。预检成功仍需跑有效和非法输入。
4. 模拟切换前中断、清单与内容失配、错误目标、残缺缓存及回退。重启可找到最后完整可信代。坏条目拒用或隔离重建，修复后另起进程观察真实命中，不能混读 A/B。

**并行与迁移。** 与 [1454](1454-m4-aace-joint-signoff.md)、[1455](1455-m4-aace-mainline-integration.md)、[1457])(../1457-m5-aace-module-extraction.md)、[1458])(../1458-m5-aace-project-session.md) 互不借用未合入成果。冻结前后均不得将本案并入 `aace-dev`、1454 签收组合或 1455 候选。T-03 后保持 `executing`，已完成部分仅作本树证据。1455 快进、落地复核和基面交接全部完成后才进入 T-04。若失败或回退则暂停迁移，保留专树，按[交接规程](../../design/strategy/v06-m5-delivery-roadmap.md#migrate)重核新基面。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` · PLAN-1442 离线 SDK | 独立安装与独立缓存 → 版本更新、恢复和跨进程缓存联合准入 | 消费者要知道实际使用的是哪一代 | AC-01、AC-02、AC-03 |

## 6. 测试设计

本树执行结果见 §9，T-04 迁移后重跑 V-01～04。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk` 后运行 `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`。从干净模板执行 `bash verify.sh --delivery <交付根> --work <独立目录> --case <名称> --forbid <仓根>`，按原顺序跑齐 20 例，再跑新增 A→B 正反样本。 | AC-01 |
| V-02 | 依次换宿主、目标、配置、内容和外层清单，含同路径错包。每次进新进程，拒绝候选后 A 的合法与非法结果及活动身份保持。 | AC-02 |
| V-03 | 在发布前中断并重启，注入错代与损坏缓存，恢复 B 后回退 A。检查旧代误命中为零、恢复后再开真命中，非法输入诊断与独立预期相符。 | AC-02 |
| V-04 | 清空开发环境的可见路径，从第二个空工程按说明离线完成 A→B→A，复核交付清单、可用缓存和独立结果。 | AC-03 |

冻结组 `cargo t ace-aac-frontend ace-aac-incremental`，另跑交付件自测与隔离消费脚本。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 原 20 例保持，A、B 均有可核准来源和实质差异，升级后真实消费 B。
- AC-02 · work · 拒用无效候选，中断不损害已验版本，无跨版本误命中，回退后独立进程可命中正确代。
- AC-03 · work · 从干净目录不借源码即可复建和恢复，交 1461 版本清单与重放入口。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放一次离线升级和一次切换前中断后缓存错代。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

已从 `80670887db` 建树。保留原专树与工作提交 W，等 1455 生效后执行 T-04。专树 `~/.codex/worktrees/lang-1459/auto-lang`，分支 `plan-1459-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1459`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，核两代清单与直接预期，在空工程复现原脚本。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，扩展交付与消费模板，记录实际解析和缓存来源，接拒绝路径。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，补中断、重启、损坏、回退与隔离重建，交复建说明。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03 和 1455 生效记录，在原树保留工作提交 W，合入含真实合流点 M 的最新 `master`，登记迁移前后提交及差额。对照最终锁、装配内容、SDK 和缓存实现。重新生成两代交付件及空工程。重新执行 V-01～04，提交复审。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1459.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1459.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1459 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。2026-12-25 · stage: merge · T-06 落地与归档。`reviewed` 后在专树沉淀 SD-01（`0ba6c28e42`，仅文档）并同步最新 `master`（`30c479fe90`），最终候选 `6dcd2ce92c` 的非文档树与受审并已过冻结组的 N 逐字节相同，N 上冻结组证据复用。`master` 干净（另有他人未提交的 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`，与本案无关、未触碰）且为候选祖先，`git merge --ff-only` 落地 **`master@6dcd2ce92c7095b743642d5392db01152bedbf48`**（`master..候选` 仅本案 10 文件 + 复审 + 规范两份文档）。SD-01 写入 `docs/specs/auto-ac/aac-source-frontend.md` 的 PLAN-1459 节；[报告](../../reports/plan-1459.md)、[独立复审](../../reviews/plan-1459.md)。清理：归档提交 `ec25db5e60` 后，专树 clean、全树 0 符号链接、树尖为 `master` 祖先，`git worktree remove`、删除分支 `plan-1459-dev` 与空组目录；材料目录 `~/autostack/plan-artifacts/plan-1459`（95,166 文件 / 5,341,148,254 B / 0 链接）已删除并登记保留表，无具名 hold。详见[报告 §6](../../reports/plan-1459.md)。

仅立案，未实施或运行 §6。

2026-12-25 · stage: work · PLAN-1459 r1 · outcome: partial（T-01～T-03 完成，T-04～T-06 待 1455 生效）· next: 等待 1455 落地复核并登记生效后 T-04。

- **专树与提交**：`~/.codex/worktrees/lang-1459/auto-lang`，分支 `plan-1459-dev`，起点 `80670887db`（1455 未生效，显式建树；含 1451～1453 代码），工作提交 W=`901855a5b6`。10 个文件 +2286/−30：`tests/aac-syntax/examples/m5-frontend-sdk.rs`、`tests/aac-syntax/fixtures/m5-sdk-consumer/{src/main.rs,verify.sh,README.md}`、新增 `expected/{scalar,auto,auto-plain}__{legal,script}.nodes` 6 个。`Cargo.lock`（`bf2ed355…`）、`aac/**`（含 `frontend_cache.at`）、`m5-frontend-cache.rs`、装配模块、1451 锁与生成包均未改；专树无符号链接、`git diff --check` 干净、所涉两个 Rust 文件 `rustfmt --check` 干净、工作树 clean。未合入 `aace-dev`、1454 签收组合或 1455 候选。材料目录 `~/autostack/plan-artifacts/plan-1459`（在途，T-06 清理）。
- **等价局部补充（§5.1 之外）**：6 个 `expected/*.nodes` 是缓存节点行（`parent|kind|start|end|flags|field`）的独立期望，由工具 `reference-nodes`（Rust 语法运行时）生成并经 `v05_reference_nodes_match_template_expected` 钉住，性质同既有 `expected/*.txt`；命中结果没有 CST/DIAGS/AST 文本，需要这一独立判据。缓存物理层用新命名空间 `ac1459-sdk-cst/v1`（记录格式、键域、准入仍是 1444 的），工具轴附交付工具摘要 `M5FC_TOOL=<generator>@<commit>#sdk-tool-sha256=…`。
- **两代来源（§4/§10 复核）**：A=scalar、B=auto 两份独立打包、各自受信的交付；生成闭包内容与解析结果均不同（`source_hash`/`modules_digest`/`profile`/`overlays` 不同，同一 `legal.at` 节点行 27 行同数但 kind/field 不同；工具测试断言五字段互异）。SDK 框架版本与工具版本未变。**同配置换生成器的升级缺第二个获准来源**（仅 `c72274ca` 获准，`8125b5c` 被 1451 锁拒收），未以手改清单或版本字符串冒充，登记交 1461。
- **T-01（V-01，AC-01）**：基线工具 `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk` PASS（冷建 29.78s；`--profile test` 37.59s）。`package --config scalar|auto|auto-plain` 三份交付（基线工具 `18,955,064 B`，SHA-256 `ba3ad5e7…`）。空白工程一（模板副本）`verify.sh` 原 20 例 **20/20**，单例 23–5754ms（`t01/logs/verify-original-20.log`）。
- **T-02（V-01、V-02，AC-01、02）**：工具 `parse --cache <绝对目录>` 复用只读嵌入的 1444 入口（`frontend_cache.at` + `store/query/digest` + 1444 驱动，与 1444 同一条编译管线，单元每进程每闭包编译一次、32 MiB 栈线程编译后回传纯数据再链接）。每个源输入一个槽位；真实准入只在 `admit_code=0` 时算命中（`producer_calls=0`）。消费模板加 `--cache`、`--interrupt after-record|after-root`，核对 `CACHE|status=ok`、`hit` 与 `producer_calls` 一致、节点行数等于 `node_count`。`verify.sh` 新增 22 个 `v05-*`，原 20 例未改。首败与修正：隔离新库误把旧代根当 `expected`（`store boundary violation`）→ 隔离代从空根起步；`--cache` 在空参检查之后才取出 → 调序；命中行不带键字段而断言比了命中行 → 改比冷建行；损坏用例末行 `cmp && fail` 在 `set -e` 下静默退出 → 改 `if`；错代注入用 `cp -R` 复制库（受管库绑定自身路径，打不开）→ 改为移动指针；断言消息里的反引号把 `$action` 当命令执行 → 去掉；测试线程 2 MB 栈溢出（整组首跑偶然通过）→ 编译移到 32 MiB 栈线程。
- **T-03（V-03、V-04，AC-02、03）**：见下方两个空白工程的全量结果与关键证据行。复建与恢复说明写入模板 README（缓存布局、采用/回退、恢复无需工具、两个中断重放点、1461 的版本清单字段与重放入口）；交付 README 加第 5 步。
- **关键证据（最终交付，工具 `19,676,016 B`，SHA-256 `60f51236…`）**，`CACHE` 行实测：A 首次 `hit=0 producer_calls=1 action=cold-isolated restore=no-store pointer=switched:gen0`；A 第二进程 `hit=1 admit_code=0 producer_calls=0 gen=gen0`，`record_sha` 同首次；换 B `restore=found admit_code=8 axis=2 hit=0 cold-isolated gen1`（拒绝 A 的记录，零误命中），下一进程命中 `gen1`；回退 A `admit_code=8 axis=2 gen2`，下一进程命中 `gen2`，且 `record_key/frontend_key/build_key/bound_key/fact_key` 与首次 A 相同、与 B 不同；指针指向 B 的 `gen1` 时 A 同样 `8/2` 拒绝并隔离；可见库翻 1 字节后 `restore=store-corrupt hit=0 producer_calls=1` 隔离重建，下一进程命中且节点行不变；`--interrupt after-record`/`after-root` 进程退出 70、`visible` 未切、A 直解仍等于固定期望，重启落在 `gen1`（残缺 `gen0` 不复用）；六种被改坏的 B 候选（宿主、目标、配置、闭包内容、重签外层清单、同路径错包）各自具名拒绝（`host-mismatch`×2、`tool-failed`+`generated module validation failed`×2、`closure-sha-mismatch`、`manifest-mismatch`），每次拒绝后 `active` 仍为 A，A 合法输入命中（`producer_calls=0`）且非法输入诊断与基线逐字节相同；坏输入 `action=direct`，不发布任何缓存条目。命中进程 `strace -e trace=%file,execve` 无仓库或交付原路径读取。

| 测试模块 / 实际范围 | 结果与执行/排除数 | 准备/构建 | 执行 | 结果 |
|---|---:|---:|---:|---|
| `verify.sh` 全 42 例（原 20 + 新 22），空白工程一，模板取自最终交付包内 `template/` | 42 / 0 | 空缓存构建 0.45s（含在首例） | 逐例 0.026–7.47s，合计 197.9s | PASS（`t05/logs/verify-all-42-project1.log`） |
| 同 42 例，空白工程二，`env -i`（无 `AUTO_*`、`CARGO_HOME`，HOME 为空目录）（V-04） | 42 / 0 | 同上 | 逐例 0.026–7.68s，合计 201.8s | PASS（`t05/logs/verify-all-42-project2-envcleared.log`） |
| `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`（W，整组并行） | 19 / 0 / 0 ignored | 已构建 | 9.99s（此前两次 10.55s；墙约 10.6s） | PASS（`logs/tool-test-timing-final.log` 及其后整组两次） |
| 冻结组 `cargo t ace-aac-frontend ace-aac-incremental`（默认 RACE，`AAC1053_GEN1_DIR=$P/gen1/gen1-dir`，W=`901855a5b6`，专树 clean） | frontend 148 执行 / 3 既有 `#[ignore]` / 0 未运行；incremental 41 / 0 / 0 | Gen1（按 `docs/guides/gen1-build-modes.md`）：runtime 2s、工具 16s、制备器 70s、bridge 4s、`prepare-gen1 --mode debug` 冷建 27s（key `f8934d9a…`）；回放包 `m4-generated-replay` 八配置 × {generated, native-generated, native-handwritten} 24 份；`--prepare-only` 3s | frontend 41.1s + incremental 9.7s（driver 50.8s，墙 51s） | PASS，`gate_passed=true`，`source_state == prepared_source_state == cca8004fbb42b19dc46a…`（`logs/group-frontend-incremental-3.log`，`run-xz7lxv0o`） |

| 新用例 ID（`tests::`，单例独立进程实测，均 ≤10s） | 行为与判据 | 实测秒 |
|---|---|---:|
| `v05_reference_nodes_match_template_expected` | 六个期望节点文件 = Rust 参考逐行 | 0.27 |
| `v05_cache_cold_then_hit_reads_rows_of_independent_reference` | 冷建→命中，`producer_calls` 1→0，行=Rust 参考，`record_sha` 相同 | 4.32 |
| `v05_other_generation_record_is_refused_never_used` | B 遇 A 记录 `admit_code=8`、隔离 `gen1`、行=auto 参考、键与 A 不同、随后命中 | 8.40 |
| `v05_rollback_refuses_newer_generation_and_keeps_own_identity` | 回 A 拒 B 记录、`gen2`、行与五个键=首次 A | 8.80 |
| `v05_diagnostic_input_is_never_cached` | 坏输入 `action=direct`，缓存目录零条目，直解 `STRICT|rc=-` | 4.24 |
| `v05_corrupt_visible_store_refused_then_isolated_repair` | 翻字节→`store-corrupt`→隔离 `gen1`，坏代保留未动，修复后命中且行不变 | 4.83 |
| `v05_interrupted_before_root_switch_restarts_in_a_new_generation` | 包内工具子进程 `after-record` 退出 70、指针未切；重启落 `gen1` 并命中 | 6.81 |
| `v05_interrupted_before_pointer_switch_restarts_in_a_new_generation` | `after-root` 退出 70；重启 `no-store`→`gen1`、指针 `switched:gen1` | 6.18 |
| `v05_cache_dir_must_be_an_absolute_real_directory` | 相对路径、普通文件、符号链接均拒绝 | 2.85 |

两例 8.4/8.8s 是单例独立进程内各编译两套前端（scalar 约 2.4s + auto 约 2.9s）的固有成本；整组并行时进程内单元复用，整组 10.6s。

- **冻结组首败（均为制备前置，非产品失败）**：第 1 次 `rc=2`，固定测试要求先 `python3 scripts/fixed-tests.py <组> --prepare-only`；第 2 次 frontend 142/148，6 例 `m4::consumer_replay` 报 `prepare replay bundle … No such file or directory`（1452 的回放包是另一项显式制备前置）；第 3 次同样 6 例报 `bundle identity mismatch`（我把 native 类目录错用 `prepare-generated` 制备，应为 `prepare-native-generated|handwritten`，且首次漏建 `--bin ace-aac-bridge`）。补齐后第 4 次全绿。`incremental` 组自第 2 次起一直 PASS。占用检查：前两次开跑前 `pgrep` 未见他人的 cargo/rustc/nextest；后两次紧接本会话自己的重跑，未再单独检查。
2026-12-25 · stage: work · PLAN-1459 r1 · outcome: T-04 完成（迁移到 1455 生效后的主线并重验）· next: review / T-05。

- **前置**：PLAN-1455 已落地生效（`master` 以 `--ff-only` 接收 `M2=67eb8bdc2d`，已归档，`aace-dev` 为 `master` 祖先）。
- **迁移**：H=`b10a78911f4b399f8165ebe0d8158750134485ad`（含 M2 的最新已验 `master`）。`B..W` 1 个提交、10 文件 +2286/−30；`B..H` 296 个提交、254 文件，其中触及本案相关路径的只有 `Cargo.lock` +2 行（SDK 工具、消费模板、`aac/store/frontend_cache.at`、1444 示例与驱动、`m4_profiles.rs`、`profiles.locked.json` 与生成包均无差额）。在原专树 `git merge --no-ff master` 无冲突，迁移提交 N=`9a7d3b4ef2af8ade262db46906d90e543e26f6ac`；`H..N` 只含 W 与合并提交，`git diff master N` 仍是同样 10 个文件 +2286/−30。1451 锁、装配内容、SDK 与缓存实现对照无变化；交付工具摘要因嵌入的 `Cargo.lock` 变化而为 `51133a3b…`（`19,676,016 B`，`tool_source_commit=N`）。
- **N 上重取的证据**（`t04m/logs/`）：

| 范围 | 结果 | 执行 |
|---|---|---|
| `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk` | PASS | 23s |
| `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk` | 19 / 0 | 17.3s（墙 46s 含构建） |
| `verify.sh` 全 42 例，空白工程一（模板取自 N 的交付包内） | 42 / 0 | 最长 7.47s，合计 197.4s |
| 同 42 例，空白工程二，`env -i`（V-04） | 42 / 0 | 最长 7.58s，合计 198.1s |
| 冻结组 `cargo t ace-aac-frontend ace-aac-incremental`（默认 RACE，N 上重制备 Gen1 与 24 份回放包） | frontend 149 执行 / 3 既有 ignored / 0 未运行；incremental 41 / 0 / 0 | 219.9s + 10.0s（driver 229.9s）；`gate_passed=true`，`source_state == prepared_source_state == 0612296cf4ee58d64241…`（`run-s7e4540u`） |

开跑前占用检查未见他人的构建/测试进程。

2026-12-25 · stage: review · PLAN-1459 r1 · `review_scope: final` · reviewed_commit `9a7d3b4ef2af8ade262db46906d90e543e26f6ac` · outcome: **pass** · next: merge / T-06。

- 独立上下文复审（未参与实现）自行重放有序用例（a-cold…rollback-hit、错代注入、after-record 中断与重启），新用例逐个单进程计时（最长 `v05_rollback_refuses…` 9.14s，均 ≤10s），全 42 例 42/42，并做了四项自选负控（未知中断阶段 `usage` 拒绝、改工具字节 `tool-sha-mismatch`、改可见库记录头 `store-corrupt` 隔离重建、`env -i` 第三空白工程）。无阻塞发现；六项非阻塞观察（回退用例耗时余量、`env -i` 需透传 `RUSTUP_HOME`、准入拒绝轴仅实证轴 2、§5.1 文件清单偏差判可接受、对抗性伪造边界、计划簿记滞后）与复审未亲验项见[独立复审](../../reviews/plan-1459.md)（`2cdeec8c38`，随专树合入）。

- **未验与边界（如实）**：同配置换生成器的升级（缺获准来源）；记录按真实时间 30 天有效，过期路径（码 10）未在真实时间下观测；并发写同一缓存目录；隔离重建只带走本次输入的记录，旧代其余条目按需冷建；命中仍需在进程内编译缓存前端（约 2.4s），省的是生产者调用；受管库不可搬动（路径绑定）；Windows/Aunix 归 M8.5。T-05 复审、T-06 合回与 SD-01 沉淀未做；本案规范 `aac-source-frontend.md` 未改。

## 10. 待澄清事项

本树已验同一生成器下 `scalar → auto → scalar` 的两份可信交付。固定配置更换生成器仍缺第二个获准来源，已交 [1461])(../1461-m5-aace-dialect-plugin-rebuild.md) 跟进。未改变 1451 的锁。
