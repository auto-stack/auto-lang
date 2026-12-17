---
plan_id: PLAN-1373
status: archived
feature_name: M3 W4 A08d · FFI 回调租约与时钟边界
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1373] M3 W4 A08d · FFI 回调租约与时钟边界

## 0. 变更摘要

首步清理 D-1368-01 的两个时钟判断，随后验证同步、跨线程和可存储回调的授权、撤销、重新注册及资源持有。

## 1. 目标

时间戳低字最高位变化不能令合法调用失败。回调仅在正确权限和生命周期内执行。撤销、代际切换或失败不丢失资源，也不能误投新实例。

## 2. 架构方案

沿 Auto 调用、provider 声明、受检桥、资源表和实际 C/Rust 回调核对。时钟部分同时查原 AutoDown 程序与内嵌 Auto，保持 ABI 不变。回调部分比较同步调用和持有租约两条实际路径，完成端口交 1374。

## 3. 技术栈

Windows x64、Rust、C/MSVC、AV、直接 AC PE、AutoDown 标准库。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08d 主排期](../../design/strategy/v06-m3-wave45.md#a08d)、[规范总览](../../specs/overview.md)及[回调桥](../../specs/auto-abi/resource-and-callback-bridge.md)、[能力表 G-08](../../specs/auto-abi/ffi-capability-gap-audit.md)、[1368](1368-m3-stdlib-surface-and-json-csv.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`stdlib/ace/avrs/time.rs.at` 在 `clock_open` 保存 born。`clock_ms_lo` 返回纪元毫秒的低 32 位转 i32，`clock_ms_hi` 读取同一时刻的高字。1368 记录 `ace-stdlib-full` 为 22/23。低字为负时真实用例报 -8，另一份内嵌程序的 acc 也会少加 10。

**前置与分工**　首批优先。主写下列两个时钟用例、1309 测试和回调租约。尽早将时钟修复单独提交。`crates/av-core/src/foreign_exec.rs` 的回调修改交接后由 1374 接手。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先修两个能复现的误判

1. 搜 `crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad` 的 `lo <= 0`，以及 `crates/abi/tests/cases/avrs_stdlib_1114.rs` 的 `if lo > 0`。检查同文件其他 handle 测试。记录当前实钟分支，正半周期恰好通过时仍做下列确定性对照。
2. 对高字 1 分别给低字 0、1、2147483647、-2147483648、-1。独立用 Rust 按 `((hi as u32 as u64) << 32) | (lo as u32 as u64)` 复原，对照 4294967296、4294967297、6442450943、6442450944、8589934591。高低皆零和不符合当前真实时钟范围的高字仍拒绝。原实钟保持 `hi > 0` 与关闭成功的要求，低字允许所有位型。
3. 在测试侧拟增固定输入验证，走与两个被测判断相同的实际 Auto 表达式。可在内存中从原源派生只替换读数的测试副本，要求每一处精确命中一次，保留原 provider、close 和后续逻辑。证明旧判断遇负值和零会失败。不得修改系统时间、provider 位宽或给负值取绝对值。
4. 保留真实读取与真实 close。1293 综合程序原返回 1293，内嵌环境、时间与回环程序返回 9140。检查关闭失败与读取已关句柄仍受控拒绝，旧代持有者在自身仍有效时可继续使用。不得删掉真实调用或回环字节断言。

### 5.2 同步和租约分开核

源测试 `crates/abi/tests/cases/ffi_3a_general_callback_1309.rs`。跟到 `foreign_exec.rs` 的 `dispatch_callback`、`last_callback_lease`、`revoke_callback_lease`、`callback_rejected_calls`。核实捕获了哪份值、实际调用线程及撤销后的原函数执行次数。

- 原 V02 先缺 `foreign.storable-callback`，应在调用前拒绝。授权后原 C 跨线程样本返回 63，表中存在活动回调。记录 token A 并撤销，存储旧回调再调返回原哨兵 `i32::MIN`，拒绝计数增加，业务计数不增。
- 再注册 B，核新身份与原有 `advance_generation` 失效路径。拟增 A 已撤销、B 仍有效时的旧 token 对照。使用稳定编号和存活的测试表，禁止解引用已经释放的上下文。缺少可复用的安全入口时从登记表断言失配，另验 B 正常。
- V01、03、04、05 保留同步限制、Rust 回调、原生 PE 返回 42 和旧式回调。不要将同步回调默认升级为可跨线程持有。

**合入交接**　向 1374 交租约状态、拒绝路径、可复用夹具和写入权，向 1375 交 D-1368-01 双半周期证据及完整组结果。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../../design/strategy/v06-m3-wave45.md#a08d)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-abi/resource-and-callback-bridge.md` | 补撤销、重注册、旧代与回收的实测边界 | 区分同步和可存储能力 | AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 更新 LFM-16 的真实时钟验证与 FFI 适用面 | 保留原 ABI 和误判来源 | AC-01 |

## 6. 测试设计

**全部待执行。** V-01～05 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 两个原始消费者与 §5.1 固定位型 | 原判断可被零与负值击中。修后所有有效值通过，无效高字与双零仍拒绝 | AC-01 |
| V-02 | 真实 1293、1114 以及已关和陈旧句柄 | 1293、9140，已关不可读，合法旧代不误伤，核资源释放 | AC-01 |
| V-03 | 1309 V01、V02 缺权限和正常授权 | 缺授权无 provider 业务副作用，授权后跨线程 63，保留同步拒绝 | AC-02 |
| V-04 | 撤销 A、注册 B、代际变化和重试 | 失效返回原拒绝哨兵，计数符合原路径，不能调用 B 的闭包体 | AC-02 |
| V-05 | 1309 V03～05、AV 与原生 PE、完整标准库 | 核真实线程、PE 42 与旧式回归，无缺工具假绿，原 23 项逐一对账 | AC-03 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1373` 和独立新轮次 `$P`。首轮时钟可能红，逐条执行。遇红先记录原输出，用新目录继续独立用例。修后重跑两处。

```powershell
cargo t ace-abi --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-abi --test-name stdlib_autodown_ffi_1293_exec --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-abi --test-name v02_avrs_env_time_and_loopback --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
cargo t ace-abi --test-name v02_av_c_storable_cap_cross_thread_and_revoke --out "$P/focus-3"
if ($LASTEXITCODE) { throw 'inspect focus-3' }
$groups = @('ace-abi','ace-stdlib-full')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
```

再跑 `v02_avrs_owned_handle_generation_and_close_safety` 和 `v02_avrs_closed_handle_rejected`。核 `ace-stdlib-full` 实际发现分母，沿 1368 的 23 项逐一确认。改租约实现时加 `ace-av`、`ace-foreign-contract`，改原生桥时加 `ace-native`。若触及通用生成逻辑，再补既有 A2X 与 A2C 消费者。

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 两处均有失败敏感性、双半周期和真实回读，D-1368-01 可复验。 |
| AC-02 | work | V-03、04 对授权、撤销、旧代、重装有独立业务断言。 |
| AC-03 | work | V-05 实编原 provider 与原生 PE，完整标准库通过，保留原样本和范围。 |
| AC-04 | review | 查有无删除读取、放宽高字、用常量充返回、只查布尔标记、提前释放。 |
| AC-05 | merge | 冻结组通过后按事实更新时钟债务与租约交接，核 1374 接收版本。 |

## 8. 执行步骤

预定 `plan-1373-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1373/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1373/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 按两处精确位置取源，记录实钟与固定位型在原判断下的结果（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，修正两处判断并补可重复测试，复跑实际 1293、9140 和句柄负控，单独提交（V-01、02，AC-01）。
- [x] T-03 · work · 用 1309 V01、02 跑授权与撤销，增加安全 A/B 对照，核业务计数（V-03、04，AC-02）。
- [x] T-04 · work · 接 T-03，按首个偏离层修复并复测 Rust、C、AC、旧回调，交 1374（V-05，AC-03）。
- [x] T-05 · work · 接 T-02、04，重验完整标准库和受影响职责组，逐项更新债务建议（V-01～05，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1373 r1 · outcome: pass · next: work（T-01 优先取得时钟反例）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: work · PLAN-1373 r1 · outcome: in_progress · worktree: D:/autostack/.wt/lang-1373/auto-lang · branch: plan-1373-dev · baseline: f47feff8718568c2017b9e822bc19929ec8b2689 · auto-down: 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。已建专树与登记材料目录，按 T-01 → T-02 先复现时钟误判并独立提交修复；V 项和后续门禁尚未执行。

2026-12-17 22:17–22:36 · stage: work · PLAN-1373 r1 · T-01 first-failure baseline. `cargo t ace-abi --prepare-only --timings` exit 0 (1119.620s; archive+17 tools) on an idle machine. Real clock at baseline: epoch_ms 1797515906398, hi=418, lo=-2075390626 (0x844c0d5e, sign bit set). Actual focus results on unchanged f47feff871: `v02_avrs_env_time_and_loopback` exit 1, exec 0.572s, got **9040** vs expected **9140** (missing verified-clock +10); `v02_av_c_storable_cap_cross_thread_and_revoke` exit 0 exec 0.442s; `v02_avrs_owned_handle_generation_and_close_safety` exit 0 exec 0.550s; `v02_avrs_closed_handle_rejected` exit 0 exec 0.518s. `stdlib_autodown_ffi_1293_exec` exit 1 in 0.011s due to missing prepared provider DLL `ace_std_sqlite.dll` at `stdlib_autodown_ffi_1293.rs:59` — retained as a prerequisite gap, not a semantic pass/fail; `cargo build -p ace-sqlite-provider -p ace-tls-stream-provider` exit 0 (5.034s) followed, so the original 1293 semantic failure must use a fresh output dir. Raw details: `D:/autostack/plan-artifacts/plan-1373/auto-lang/round-01/observations.md`. Next: run fixed-bit red controls and A/B lease tests, then apply fixes.

2026-12-17 23:00–23:05 · stage: work · PLAN-1373 r1 · T-01/T-03 red controls. Built the missing SQLite/TLS provider DLLs (5.034s exit 0), then prepared the enlarged tests from original-source derivations (`prepare-red`, exit 0, 206.765s) and ran them on the RED archive: `v02_avrs_env_time_and_loopback` exit 1, exec 0.759s — real clock 9040, valid `hi=1` lows 0→9040, -2147483648→9040, -1→9040; lows 1/2147483647 and invalid-high cases 9040 passed. `stdlib_autodown_ffi_1293_exec` exit 1, exec 3.440s — real avrs clock -8; valid `hi=1` lows 0/-2147483648/-1→-8, lows 1/2147483647→1293, invalid-high `(0,0),(1,0),(-1,0),(0,-1),(MIN,-1)` all -8. This proves both old predicates reject zero and negative low halves. `v02_av_c_storable_cap_cross_thread_and_revoke` exit 1, exec 0.799s — after re-installing B, new-VM execution returned `i32::MIN` instead of 106: dispatch chose a stale live closure environment instead of the registered snapshot. Proof raw files: `round-01/red-*.{log,exit}` and result JSON. Direct unit controls (`ace-av-core --lib callback_bridge::tests::`, 5 passed in 55.38s including 4 pre-existing unrelated lib warnings) verify revoked A token hits neither A nor B closure bodies (thread-local counters), cannot revoke B, generation retirement invalidates B and releases 64 userdata-less pool slots, and invalid signature registration publishes nothing.

2026-12-17 23:05 · stage: work · PLAN-1373 r1 · fixes committed. `ff30b1d181` clock predicates only (`hi > 0` plus close success; low all bit patterns) plus original-source fixed-bit harness in both consumers; `15950c4129` AV callback bridge: generation change retires session leases and pool tokens, invalid signature rejected before registry mutation, trampoline resolved before publish, and same-thread storable call whose old live closure env is invalid falls back to the registered `SendClosureSnapshot` only after the pre-execution expired diagnostic. Direct post-fix focused runs: clock `v02` exit 0 incl. 5 valid + 5 invalid cases (0.0098s max per derived case, whole test 0.87s); 1293 exit 0 incl. AVC full + AVRS 23 zero-dep executed/tls and fixed matrix (5.21s); callback V02 exit 0 (7.19s under concurrent load; exact case JSON to be refreshed from frozen prepared run). `784ad3ea8b` records SD-01 resource/callback boundary, SD-02 LFM-16 clock resolution and closes D-1368-01. Next: final frozen union prepare/run.

2026-12-17 23:10–23:12 · stage: work · PLAN-1373 r1 · preparation environment gate. First combined `--prepare-only` for `ace-abi ace-stdlib-full ace-av ace-foreign-contract` exited 2 before any test: `less than 2 GiB free before Cargo workload; reclaim owned idle caches first` (D: had 1.43 GiB free; our worktree target was 27.49 GiB, debug incremental 14.71 GiB). Preserved that attempt as `round-01/prepare-final-disk-full.*`; verified no active process in our worktree, deleted only our target debug/release incremental directories and failed partial archive output (13.72 GiB reclaimed; D: 27.49 GiB free), then retried the same union into a fresh `prepare-final`.

2026-12-17 23:21–23:28 · stage: work · PLAN-1373 r1 · outcome: pass · next: review. Frozen code HEAD `784ad3ea8bda7b0e91a8fed6aa260f57c461c948` (worktree clean; commits `ff30b1d181`, `15950c4129`, `784ad3ea8b`; base `f47feff871`; auto-down `48cd962fbd`). Fresh `cargo t ace-abi ace-stdlib-full ace-av ace-foreign-contract --prepare-only --timings --out round-01/prepare-final` exit 0, 615.783s, 4 invocations, source_state `d9171bebd0497ce5d19819bebe3dc48e352cc264b69fd2b8c3447bae2f67aa60`; manifest SHA-256 `8a9d1014abc77e8e83a2e7dfdaaf6a3707fb7aab41863222a552496784f7a7e5`. `cargo t @groups --run-prepared .../prepared.json --timings --out round-01/final-union` exit 0, wall 397.843s, gate_passed true, source_state unchanged. Results (all actual executed): **ace-abi 454/454 PASS** (invocation 82.861s, execution 79.246s, discovery 3.596s); **ace-stdlib-full 23/23 PASS** (62.587s, execution 59.340s, discovery 3.228s); **ace-av 2606/2606 PASS**, 1 original-condition ignored excluded (`publish_1147::pub_1147_race_helper`), invocation 250.616s, execution 242.391s, discovery 6.782s; **ace-foreign-contract 70/70 PASS** (1.696s). Total 3153 executed, 0 failed, 1 pre-existing ignored exclusion, no Linux/WSL legs run on Windows. New/affected test timings from the frozen run: `avrs_stdlib_1114::v02_avrs_env_time_and_loopback` 1.031s; `ffi_3a_general_callback_1309::v02_av_c_storable_cap_cross_thread_and_revoke` 1.666s; `v01` 2.304s; `v03` 0.581s; `v04` 2.876s; `v05` 0.888s; `stdlib_autodown_ffi_1293_exec` 4.309s in ace-abi and 6.246s in ace-stdlib-full; `v02_avrs_owned_handle_generation_and_close_safety` 1.038s and `v02_avrs_closed_handle_rejected` 0.939s; AV callback_bridge new controls 0.040s, 0.035s, 0.061s (each <=10s). The 2606/2606 is the full affected group; previous plan/docs counts drift is up-only discovered new tests, no SKIP/NOT_RUN masquerades. Raw evidence remains under `D:/autostack/plan-artifacts/plan-1373/auto-lang/round-01/final-union/` (`results.json` SHA-256 `52c4b547ee7ecf2b84851adceaf0cfd60ed88f2aa32620720701ba69d39ddbe6`) pending review/merge folding. Work-owned AC-01..AC-03 satisfied; AC-04 awaits independent review; AC-05 pending merge; T-06 review not yet performed.

2026-12-17 · stage: review · PLAN-1373 r1 · outcome: final pass · reviewer: `review-1373 subagent` (independent separate context/read-only) · reviewed_commit: `784ad3ea8bda7b0e91a8fed6aa260f57c461c948` · scope: final · next: merge. Independent review verified AC-01..AC-04 on the frozen commit, rechecked manifest/result SHA-256 and raw counts (3153/3153 executed PASS, 1 original ignored exclusion, 0 failed/NOT_RUN), clock red/green evidence, callback body counters and rejection deltas, stale-token/generation/pool-slot controls, snapshot fallback, SD-01/SD-02 and D-1368-01 closure. No blocking finding. Non-blocking F-01: first union launch overlapped a peer worktree's targeted build/test (all raw PASS, no flakes; lead launched `final-union-idle` from the same frozen manifest after machine-wide occupancy check returned idle). Non-blocking F-02: CRLF/whitespace-only drift in the CRLF KNOWN-DEBT file; no semantic effect. Formal review: [plan-1373.md](../../reviews/plan-1373.md). AC-05 and T-07 remain merge-owned.

2026-12-17 · stage: merge · PLAN-1373 r1 · outcome: pass · reviewed_commit: `784ad3ea8bda7b0e91a8fed6aa260f57c461c948` · landed_merge: `652bc3a5a6` on master. Reviewer addendum confirmed F-01 closed using the same manifest/commit in an idle-start window (`final-union-idle`: exit 0, gate_passed=true, wall 363.575s; ace-abi 454/454, ace-stdlib-full 23/23, ace-av 2606/2606 + 1 original ignored excluded, ace-foreign-contract 70/70; `results.json` SHA-256 `85a283839932024b404d8a90a5a75290381e1e2e4ce6ce4d0a0df60718c52a02`); idle-start run max affected test 4.318s, all <10s. Pure-doc commit `7b5bac3eb1` carries `docs/reviews/plan-1373.md` (+F-01 addendum) and removes F-02 EOL noise; reviewed implementation/spec paths remain unchanged. `git merge --no-ff plan-1373-dev` into master succeeded with unrelated main-checkout changes preserved; merge commit's parent chain includes reviewed_commit; `git diff 784ad3ea8b..652bc3a5a6 -- crates stdlib docs/specs/auto-abi/resource-and-callback-bridge.md docs/specs/auto-test-case/language-feature-matrix.md` is empty. Roadmap/strategy rows now point to this archive, D-1368-01 is CLOSED in debt/strategy, and 1374/1375 carry received handoffs. Batch ledger last covered 1360; 1373 is not a multiple of ten and 1370 is only execution_done, so no `cargo t all` due. Cleanup results are recorded in the final delivery commit below.

2026-12-17/18 · stage: archived · PLAN-1373 r1 · outcome: pass · cleanup verified. Re-ran `wt-guard.ps1` on both `D:/autostack/.wt/lang-1373/auto-lang` and `.../auto-down`: both printed clean (no reparse points, exit 0); worktree status clean and `plan-1373-dev` confirmed merged into master. Removed both worktrees, deleted branch `plan-1373-dev` (tip `7b5bac3eb1`), removed empty group `D:/autostack/.wt/lang-1373`, then deleted the only external scratch scope `D:/autostack/plan-artifacts/plan-1373` (303 files, 55 dirs, 354,560,111 bytes; 0 reparse points). All command outputs were under that scope; build targets died with their worktrees; no other scattered output path remains. `D:/autostack/plan-artifacts/.retention/policy.json` records scope `plan-1373` as `deleted-at-merge` / `cleaned` with `holds: []` and remaining 0 bytes. Final report: [docs/reports/plan-1373.md](../../reports/plan-1373.md); formal review: [docs/reviews/plan-1373.md](../../reviews/plan-1373.md).

## 10. 待澄清事项

修正错误测试前提不改变 ABI。若需改变回调线程模型、重入策略或外部供应方承诺，提交最小对照给 ABI 负责人确认，先完成独立的时钟修复。
