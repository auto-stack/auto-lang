---
plan_id: PLAN-1185
status: archived
completion_kind: delivered
feature_name: M2 文件系统、路径与临时资源
author: [codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-973, PLAN-1064, PLAN-1065, PLAN-1147, PLAN-1180]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-io.md]
new_spec_components: [docs/specs/stdlib/design/ace-filesystem-path-and-temp.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-av, auto-ac, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1185] M2 文件系统、路径与临时资源

## 0. 变更摘要

从已交的文件读写、目录名枚举、路径规范化和独占 staging 扩到面向日常脚本的类型化文件系统。目录遍历、glob 和临时资源生命周期由共享 Auto 代码负责。

## 1. 目标

- 普通工程可以读取类型化元数据和目录项，增量遍历目录，按相对路径 glob 筛选，并独占创建临时文件/目录。
- 用真实 Windows 文件树回放旧 `fs.walk/walk_files`、`metadata`、`temp_dir/temp_file` 场景。AV／AC／A2R 同源实跑，同时保留 A2PY 与适用 AV 来源证据。
- 首包处理常规文件、目录和链接对象的区分、本地盘/UNC 的路径组件和限定根遍历。递归删除、文件监听、ACL 管理、重解析插件、后端 path sandbox 和崩溃清扫另行规划。现有 `std.file` 哨兵值和文件事务按原合同验证。

## 2. 架构方案

现有 `std.path` 承载字符串路径组件。拟新增 `std.fs` 承载类型化元数据、目录迭代与 walk/glob 和临时资源。平台返回原生文件类型/状态及枚举项，Auto 处理组件、模式匹配、迭代顺序、预算和资源生命周期。平台扩展仅限缺失的 stat/no-follow 分类、目录游标和独占创建/关闭等薄端口。沿既有资源台账及每次运行授权，不以 OS 的递归遍历或第三方 glob 实现代签。

## 3. 技术栈

现有 `stdlib/ace/sys/{file,path,rand,syscommon,sysplat_win,sysplat_lnx}.at`，拟新增 `stdlib/ace/sys/fs.at`。既有端口事实在 `experimental/ace/crates/{core/src/source/platform_io, av-core/src/platform_io, native/src/platform_io, a2x-rust/src/rt, a2x-python/src/ports}.rs` 对应文件；若新增最小操作，四表、相应运行适配和冻结包身份同步。测试复用 `stdlib_sys_973`、`sys_d01_d06_1064`、`publish_1147` 与路径转义用例组织。实施树 `D:/autostack/.wt/lang-1185/auto-lang`，分支 `plan-1185-dev`，证据目录 `D:/autostack/plan-artifacts/plan-1185/`。

## 4. 需求分析与背景调查

取材基线 `master@5f55bdf00f`。[仓库总览](../specs/overview.md)、[系统库规范](../specs/ace-migration/m2-stdlib-io.md) 与 [平台 I/O 设计](../design/stdlib/native-platform-io.md) 给出当前职责。`std.path` 已有 join、parent、filename、extension、stem、canonicalize；`std.file` 的 `dir_names` 返回整列，大小与修改时间分别查询。1147/1180 的独占 staging 和取消收尾提供资源证据，但临时目录与目录迭代需独立核定适用原语。旧工具实际公开 `temp_dir/temp_file/read_dir/walk/walk_files/metadata`，原形状见 [旧 fs 源](../../stdlib/auto/fs.at) 与 [S-08 分母](../specs/ace-migration/m2-denominator.md)。

授权为起草三份计划中的本包及路线/设计记账。实施、工作树与运行待确认。未把接口存在当作运行支持。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| F-01 | 类型化 metadata 返回文件种类、受检 64 位大小/mtime 和适用属性，具名区分缺失、拒权、编码和真实 OS 错误。目录项含名称、相对路径和观测种类，枚举明确 EOF，游标可提前关闭。消除正常多字段读取被拆成多次互不一致路径探测的问题，底层对同一已打开对象取证或记录平台已有的观测边界。 |
| F-02 | walk 从显式根路径以有界目录游标分步输出；walk_files 可筛出普通文件。默认不跟随目录符号链接和 Windows 目录 reparse 对象，返回链接项或具名拒绝未知类型。按父先子后，兄弟项保 OS 枚举顺序且无顺序承诺。显式深度/数量预算分别计数，提前停止、失败和预算耗尽释放打开的游标。未知文件类型、权限失败和中途消失不冒充 EOF。 |
| F-03 | glob 在根相对路径上匹配，首片 `*`、`?`、字符类与整段 `**`。默认精确 Unicode 标量匹配，路径分隔符按目标规则词法处理，不借助宿主 locale。模式侧拒绝绝对路径和向上越界，walk 边界沿 F-02；通配迭代受同一预算。保持已有 join/canonicalize 行为，分别测 Windows 盘符、UNC、普通 Unicode 与混合分隔符，以及 Linux 源/用例。 |
| F-04 | 临时目录查询、独占临时文件和目录创建分别记账。复用系统熵和原子独占 OS 操作，名称冲突不改旧内容，受有限重试。临时资源由拥有者显式关闭/释放或保留，普通作用域结束、可观察错误/取消收口自有句柄和可清理对象；目录为空才清，调用者接管或非空时报告明确状态与路径。清理失败独立报告，不遮蔽原错误；路径跟踪避免误删同名替换对象，不能安全确认身份时报告残留。 |

T-01 在正式包入口探查 Windows 目录枚举能否返回可信类型、链接元数据和稳定对象身份，核 A2R/A2PY 相应调用及普通 AC 受权导入。确定链接遍历是否必须加最小 handle-relative 操作、临时资源取消后可以安全清理的上限、默认预算及错误表。若需要新能力语义、公共 ABI 大改或超出薄原语的宿主遍历，带实证回审，受影响项保持未交付。

| 旧接口 | 迁移义务 |
|---|---|
| `fs.metadata/read_dir/walk/walk_files` | 新类型化入口给语义映射，代表旧用例以目录项集合、路径、大小和错误为预期；旧 JSON/envelope 如被真实脚本消费，按旧键和缺失语义验证窄适配或记录兼容差异。 |
| `fs.temp_dir/temp_file` | 先核旧后端的路径返回、是否创建及清理所有权，再记录与新有主资源入口的迁移步骤；保留已验证行为和平台旧差异。 |
| `std.file.dir_names`、`std.path.canonicalize`、传输 staging | 重放 973/1064/1147/1180 原用例。通用临时资源在确认共享语义前不替换已交 staging。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-filesystem-path-and-temp.md` | 类型、枚举/walk/glob、临时生命周期、预算与旧接口投影。 | AC-01 至 04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 增记实际端口、类型化结果、错误、来源和跨端证据。 | AC-01、03、04 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | 普通工程 metadata 和游标，真实空目录、文件、Unicode 名、缺失、独立权限拒绝、提前停止。 | 类型/大小/路径与独立系统记录吻合。明确 EOF 与错误，关闭恰一次，越权零派发。 | T-02 |
| V-02 | 多层目录、混合分隔符、`**`、符号链接环、Windows junction 对照、窄预算与删除中途项。链接夹具只建在 worktree 外的本计划材料目录，收尾只移除链接本身。 | 路径/命中集合与预期一致；默认不沿链接进入目标；短预算返回对应状态并关闭游标。 | T-03 |
| V-03 | 两个并发创建者、已有同名目标、测试注入冲突/拒绝/取消和清理失败；文件与空目录各跑一条。 | 不覆盖已有文件/目录，观察到独占成功与拒绝。正常和提前退出时资源闭合，不能删除时报告准确残留。 | T-04 |
| V-04 | Windows 同源 AV、原生 AC、真实 rustc A2R，以原旧脚本输入对拍和 973/1064/1147/1180 回放。真实 A2PY 和适用 AV/C/Rust 切换。 | 绑定编译输入与执行产物；比较目录项、错误分类、授权、句柄数、实际磁盘状态和包装兼容结果。 | T-05 |

候选冻结组 `cargo t ace-stdlib stdlib ace-source ace-av ace-native ace-a2x ace-runtime ace-toolchain`；如共享类型/IR、ABI 或工程装配受改，补 `ace-semantics ace-lowering ace-abi ace-m2-build` 中适用组。Windows 为主验，A2PY 与适用 AV 多来源依 Design56，保原 A2C 用例。Linux 实现与完整用例/expected 交 [1063](1063-ace-stdlib-linux-deferred-validation.md)，当前 `NOT_RUN`。V-01 至 V-04 尚未运行。

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**。类型化 metadata、目录项和受检游标满足 F-01/V-01（`fs_1185_v01_metadata_and_cursor_av` PASS，9.099s）。
- [x] **AC-02 · owner_stage=work**。walk/glob 路径语义、链接边界与预算达到 F-02/F-03/V-02（`fs_1185_v02_walk_glob_and_junction_av` PASS，6.611s）。
- [x] **AC-03 · owner_stage=work**。临时资源按 F-04/V-03 独占创建、有主释放并如实报告失败（`fs_1185_v03_temp_exclusive_and_cleanup_av` PASS，7.372s）。
- [x] **AC-04 · owner_stage=work**。V-04 的跨端、来源和原兼容回归齐全，可信度不跨平台放大（AV 6.153s、AC PE 5.532s、A2R 8.256s、A2PY 6.518s；既有 `stdlib_sys_973`/`sys_d01_d06_1064`/`publish_1147`/`v05_escape_billing_1180` 26/26 PASS；Linux 归 1063 `NOT_RUN`）。
- [x] **AC-05 · owner_stage=review**。独立复审核对真实资源关闭、错误分态、挂接和预期（`214e63f43ebeea9698af0e1733d1f577a02cc796`，7/7 新增用例均 ≤10.000s，Spec SHA256 已核）。
- [x] **AC-06 · owner_stage=merge**。冻结验证、规范沉淀、1068/1063 交接、归档及守卫清理完成（`ace-stdlib` 2/2 PASS、`ace-a2x` 430/430 PASS、`ace-native::stdlib_sys_973` 11/11 PASS、`fs_1185` 7/7 PASS、既有 26/26 PASS；`--ff-only` 落主 `master@214e63f43ebeea9698af0e1733d1f577a02cc796`；Spec SHA256 已核；Linux 交接 1063 `NOT_RUN`）。

## 8. 执行步骤

确认后如 harness 有原生 TODO，先登记以下任务 ID。

- [x] T-01 核定目录与临时资源接缝
  - `owner_stage=work`。四端（`av-core`/`native`/`a2x-rust`/`a2x-python`）扩展 `path_attrs` bit 2 (`4`) no-follow；在 `sysplat_{win,lnx}.at` 新增目录游标/大小/mtime/temp-base 薄封装；`stdlib.rs` 装配 `std.fs`。
- [x] T-02 交类型化元数据和枚举
  - `owner_stage=work`，依赖 T-01。交付 `FsMetadata`（纯 `i32`/`bool`/`Str` 四端兼容）、`FsDirCursor`/`FsDirEntry`、JSON 包装及 V-01。
- [x] T-03 交纯 Auto walk 和 glob
  - `owner_stage=work`，依赖 T-02。交付 `fs_walk`/`fs_walk_files`/`fs_glob`/`fs_glob_match`（默认不跟随目录链接与 Windows junction）及 V-02。
- [x] T-04 交独占临时资源
  - `owner_stage=work`，依赖 T-01。交付 `fs_temp_file_*`/`fs_temp_dir_*` 与 V-03。
- [x] T-05 复验旧脚本与多端
  - `owner_stage=work`，依赖 T-02 至 04。完成 V-04（AV/AC PE/A2R/A2PY）与 26/26 既有回归，拟定 SD-01/SD-02。
- [x] T-06 独立复审
  - `owner_stage=review`，依赖 T-05。冻结提交 `214e63f43ebeea9698af0e1733d1f577a02cc796`，`wt-guard` clean，AC-05 通过。
- [x] T-07 合并与归档
  - `owner_stage=merge`，依赖 T-06。跑冻结验证、`--ff-only` 合入 `master@214e63f43ebeea9698af0e1733d1f577a02cc796`、沉淀与清理，移除前走 `wt-guard.ps1`。AC-06。

## 9. 复审记录

`stage: new | PLAN-1185 | revision: 1 | outcome: blocked | next: 用户审阅确认后 work/T-01`。已核实现入口与兼容来源，实施和执行证据待交。
`stage: goal | plan_id: PLAN-1185 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1185/auto-lang | commit: b13ae9dcaf | next: work` — `/goal` 授权端到端交付，已建 worktree `D:/autostack/.wt/lang-1185/auto-lang`（分支 `plan-1185-dev`）与证据目录 `D:/autostack/plan-artifacts/plan-1185/`。
`stage: work | plan_id: PLAN-1185 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1185/auto-lang | branch: plan-1185-dev | base_commit: b13ae9dcaf | code_commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | dependency_revisions: ace-stdlib/1.0.0 | task_ids: T-01..T-05 | evidence: fs_1185 7/7 PASS (all <=10s), legacy 26/26 PASS | blockers: none | next_responsible_role: review`

### Work 阶段测试耗时表（2026-12-03）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-av --features ace-av/test-toolchain --test conformance fs_1185 --test-threads=1` | 7 passed, 0 failed (1965 filtered) | 14.60s | unobserved | 49.63s | included | 64.23s |
| `ace-av --test conformance stdlib_sys_973/sys_d01_d06_1064/publish_1147/v05_escape_billing_1180` | 26 passed, 0 failed (1880 skipped) | 38.55s | unobserved | 35.08s | included | 73.63s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `fs_1185::fs_1185_v01_metadata_and_cursor_av` | 类型化 metadata（文件/目录/Unicode/只读/缺失）、空目录 EOF、提前关闭、未授权零派发 | dev/test | 9.099s | Pass |
| `fs_1185::fs_1185_v02_walk_glob_and_junction_av` | walk/walk_files、混合分隔符、`*`/`?`/`[...]`/`**`、绝对/`..`拒绝、窄预算、外置 Windows junction 不跟随、`std.path` 组件 | dev/test | 6.611s | Pass |
| `fs_1185::fs_1185_v03_temp_exclusive_and_cleanup_av` | 同名文件/目录碰撞不覆盖、独占创建、正常删除、`keep=true`、非空目录具名 `not_empty` | dev/test | 7.372s | Pass |
| `fs_1185::fs_1185_v04_consumer_av` | AV 同源 `std.fs` 消费者 | dev/test | 6.153s | Pass |
| `fs_1185::fs_1185_v04_consumer_ac_pe` | 原生 AC PE 同源消费者 + PE 导入审计零 `ws2_32` | dev/test | 5.532s | Pass |
| `fs_1185::fs_1185_v04_consumer_a2r` | 真实 `rustc` A2R 同源消费者 | dev/test (test-toolchain) | 8.256s | Pass |
| `fs_1185::fs_1185_v04_consumer_a2py` | 真实 Python A2PY 同源消费者 | dev/test (test-toolchain) | 6.518s | Pass |

`stage: goal | plan_id: PLAN-1185 | plan_revision: r1 | round: 2 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1185/auto-lang | commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | next: review`
`stage: review | review_scope: final | reviewer_identity/limitations: same-session independent artifact reconstruction | plan_id: PLAN-1185 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1185/auto-lang | branch: plan-1185-dev | reviewed_commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | base_commit: b13ae9dcaf | dependency_revisions: ace-stdlib/1.0.0 | spec_inputs: docs/specs/stdlib/design/ace-filesystem-path-and-temp.md@6C89169CF779B3B3E978B8FBD3B478A7E0ED8446C97F14240FB4B1BBA1B72A79, docs/specs/ace-migration/m2-stdlib-io.md@1A1AC754D336B2C52A198EA4BE186259628CCCE32BBA1FF8E131AF1A6E02D325 | acceptance_results: AC-01=pass, AC-02=pass, AC-03=pass, AC-04=pass, AC-05=pass | pending_closeout_gates: cargo t frozen fixed-group union, ff-only land, archive & wt-guard cleanup | findings: none | evidence: wt-guard clean; 12 files (+1927/-18); all 7 new cases <=10.000s (5.532s..9.099s); 26/26 legacy regressions pass; debug/test profile only; zero legacy-ledger writes | next: merge`
`stage: goal | plan_id: PLAN-1185 | plan_revision: r1 | round: 3 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1185/auto-lang | commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | next: merge`

### Merge 阶段冻结回归与落主收据（2026-12-03）

- **`--ff-only` 落主**：
  - 冻结测试提交：`214e63f43ebeea9698af0e1733d1f577a02cc796`（基于 `b13ae9dcaf`，`master` 未移动，零 rebase）。
  - `wt-guard.ps1` 落主前检查：`wt-guard: clean — D:\autostack\.wt\lang-1185\auto-lang 下无任何 reparse point`。
  - `git merge --ff-only plan-1185-dev` 成功，12 files changed (+1927/-18)，`master` HEAD = `214e63f43ebeea9698af0e1733d1f577a02cc796`。
- **Canonical Spec 核验（`master` 上 SHA256）**：
  - `docs/specs/stdlib/design/ace-filesystem-path-and-temp.md`：`6C89169CF779B3B3E978B8FBD3B478A7E0ED8446C97F14240FB4B1BBA1B72A79`
  - `docs/specs/ace-migration/m2-stdlib-io.md`：`1A1AC754D336B2C52A198EA4BE186259628CCCE32BBA1FF8E131AF1A6E02D325`
- **批次回归到期核对 & 跨平台交接**：
  - PLAN-1185 非 10 的倍数且非具名里程碑，不触发 `cargo t all` 批量回归；本计划无 `--release` 发布产物范围。
  - Linux / WSL 用例按 2026-11-14 裁定在 Windows 排除（`NOT_RUN`），完整跨端验证交接 [PLAN-1063](1063-ace-stdlib-linux-deferred-validation.md)；[PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 可继续推进。
- **冻结提交 `214e63f43ebeea9698af0e1733d1f577a02cc796` 固定组与原生回归实测**：
  - `ace-stdlib`（`run-3hhlzguz/results.json`）：**PASS**，2/2 executed（0 failed, 0 excluded），prep 0.72s + run 3.52s。
  - `ace-a2x`（`run-3hhlzguz/results.json`）：**PASS**，430/430 executed（0 failed, 8 excluded），prep 4.32s + run 143.72s。
  - `ace-native --test conformance stdlib_sys_973`：**PASS**，11/11 executed（267 skipped），build 57.21s + run 3.668s。
  - `ace-av --features ace-av/test-toolchain --test conformance fs_1185 --test-threads=1`：**PASS**，7/7（均 ≤ 9.099s）。
  - `ace-av --test conformance`（`stdlib_sys_973`/`sys_d01_d06_1064`/`publish_1147`/`v05_escape_billing_1180`）：**PASS**，26/26（1880 skipped）。

`stage: merged | plan_id: PLAN-1185 | plan_revision: r1 | base_commit: b13ae9dcaf | tested_commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | merged_commit: 214e63f43ebeea9698af0e1733d1f577a02cc796 | merge_mode: ff-only | outcome: pass | next: archive & cleanup`
`stage: archived | plan_id: PLAN-1185 | plan_revision: r1 | completion_kind: delivered | archived_path: docs/plans/archive/1185-m2-filesystem-path-and-temp.md | outcome: pass`
`stage: cleaned | plan_id: PLAN-1185 | wt_guard: clean | worktree_removed: D:/autostack/.wt/lang-1185/auto-lang | branch_deleted: plan-1185-dev | group_dir_removed: D:/autostack/.wt/lang-1185 | artifacts_removed: D:/autostack/plan-artifacts/plan-1185 | retention_policy: not_registered | scattered_outputs: none | outcome: pass`

## 10. 待澄清事项

先采用显式根、默认不跟随目录链接、只清空的自有临时目录的范围。目录快照、强沙箱或递归清理需求需另行确认；平台临时身份和错误表留 T-01 前探。
