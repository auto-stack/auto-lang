---
plan_id: PLAN-1374
status: archived
feature_name: M3 W4 A08e · 异步 FFI 完成、取消与迟到结果
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-ac, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1374] M3 W4 A08e · 异步 FFI 完成、取消与迟到结果

## 0. 变更摘要

把任务取消与外部完成通知放到同一条可观察路径。核提交拒绝、同步完成、异步返回、外部失败、超时、取消、迟到和新请求隔离。

## 1. 目标

每个已受理请求最多发布一个终态。等待方离开时，外部仍有权访问的缓冲与取消标记保持有效。最后一次外部访问结束才能回收相应资源。分端说明语言级与底层取消能力。

## 2. 架构方案

在受检调用、provider 受理、完成端口和等待者四处记录同一请求。使用受控屏障确定先后，不靠延长 sleep。原有 1310/1311 保护必须保持，扩大调度能力按 §10 处理。

## 3. 技术栈

Rust、C provider、Windows x64、AV、原生运行时、A2R、既有 A2C 控制。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08e 主排期](../../design/strategy/v06-m3-wave45.md#a08e)、[规范总览](../../specs/overview.md)及[FFI 能力 G-10、D-01 与 L-06](../../specs/auto-abi/ffi-capability-gap-audit.md)、[1311](1311-ffi-p0-async-safety-hardening.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`crates/abi/tests/cases/ffi_3b_slice_async_parity_1310.rs` 的 V03、V05、V06 分别覆盖真实异步、四端同源和 P0 安全。V03 既有事件断言检查存在性，组合复验还需按端口统计次数与顺序。`crates/native/src/lower.rs` 传 `inf_ms`。`crates/a2x-rust/src/foreign_bridge.rs` 在条件变量上等待。底层能够超时不能直接推出语言生成路径可取消。

**前置与分工**　允许先清点。组合测试接 1370 的挂起观察、1373 的租约与文件交接、1372 的非语言错误分类。主写外部完成路径，原生 lower.rs 接 1371/1372。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 画出真实所有权变化

- AV 读 `crates/av-core/src/foreign_exec.rs`。`register_async_wait` 同时分配登记 ID、port 和 waiter。提交返回非零时核 `cancel_async_wait` 与 retire。提交成功后，取消和墙钟路径设 flag、取消 port、结束等待。核登记表仍持有外部所需状态，直到 `async_done_trampoline` 取出该 ID。按 port 查 `Published`、`Cancelled`、`Released`、`LateDropped`。区分业务 Released 与等待登记项真正移除。
- 直接 AC 读 `crates/collections-runtime/src/lib.rs` 的 `ace_async_port_wait`、`ace_async_port_cancel`、`ace_async_port_complete` 和 `ace_async_port_abort_submit`。在独立 PE 中测 free0，记录被占用槽，不假定进程外全局初值。对比生成代码实际传的等待参数。
- A2R 读 `foreign_bridge.rs` 的 `done_cb`、提交失败分支、条件等待和输出提交。核异步回调持有的引用在约定路径消费一次。A2C 以原 V05 复验。不得给只允许一次的原始指针人为发送第二次完成。重复结果测试使用安全的令牌表或具备该语义的受控替身。

### 5.2 拟增确定次序的 A、B 交错测试

1. 用 1310 的 double(21) 得 42。再令受控 provider 记录已接受 A，暂不完成，等待方已进入 poll 后触发取消。分别记录等待方终态、输出缓冲哨兵、取消标记与仍存登记。测试超时兜底只负责停止夹具，不算业务超时成功。
2. 在 A 的外部操作仍存续时提交 B，取不同操作编号和输入 22。先放行 A 的迟到结果 999，再放行 B 的 44。A 不能有成功发布，B 只能收到 44。按各自 ID 清点，确认 A 迟到后原登记已释放，B 未被旧消息提前唤醒。加入 B 先完成、A 后返回的次序。验证失败也要放行并等待受控工作者退出。
3. 分别制造提交拒绝、已受理后失败和正常先完成。提交拒绝由调用方按原协议收回未移交资源。已受理后的错误不得提交未成功的输出或变成业务 catch。完成先取得发布权时后取消不得覆盖成功。
4. 复跑 1311 的占槽、迟到再用、15 ms 限时和拒绝提交。观察超时返回 `-2147483641`，补到达后可用数回 free0。登记表或槽的全局计数有并发干扰时用隔离进程和相对增量，不改容量。

### 5.3 能力表交付

每端列代码入口、权限、等待参数、实际触发点、结果/错误、支持级别和残留。对无限等待路径只用最终一定完成的合法 provider。若底层可取消但语言入口没有接线，给出生成代码和原入口的有限复现，保留 L-06 对应部分与接手人。

### 5.4 FFI 平台交接（r2）

按 [Design 83](../../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。保留 1310/1311 原 Windows 的实际证明。按请求身份记录提交拒绝、等待后取消和外部最后一次访问。交付可重建的对照，确认旧请求的迟到值 999 不会覆盖新请求的 44。逐端列使用的能力、provider 源、目标、调用约定、终态、实际回收和超时来源。把平台无关预期与 Win64 PE、特定返回码、槽数及 API 分开。Linux ABI、POSIX 等待与实际加载由 S4a～c 实施，L-06 的语言级扩大仍按 §10。

**合入交接**　将逐端组合表、未接能力和回收反例交 1375、1376 与 M6，给 1377 标明只能在 Windows 成立的证据。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../../design/strategy/v06-m3-wave45.md#a08e)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-abi/ffi-capability-gap-audit.md` | 分开语言入口和端口层的已验取消能力 | 防止扩大 L-06 结论 | AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-abi/resource-and-callback-bridge.md` | 注明等待结束与最后外部访问的所有权差异 | 防止提前回收 | AC-01、AC-02 |

## 6. 测试设计

**全部待执行。** V-01～06 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | V03 的 21×2 及受控提交拒绝 | 正常 42 只发布一次，拒绝无业务写回与遗留槽 | AC-01 |
| V-02 | A 已等待时取消，B 重入，A 迟到 999 | A 取消、释放、迟到丢弃，B 只见 44。对照 B 先完成 | AC-02 |
| V-03 | 完成先行、错误状态、重复安全令牌 | 终态不可覆盖，失败不提交输出，旧令牌不能改变 B | AC-01 |
| V-04 | V06 与 AV waiter 单测 | 超时不冒充成功，槽耗尽有界拒绝，最后完成后计数复原 | AC-02 |
| V-05 | V05 及 AC、A2R 的实际调用位置 | 四端原承诺均核。超时参数、检查标志和语言可达性独立记录 | AC-03 |
| V-06 | 在副本将 Windows 回执标成 Linux AArch64，再反向恢复 | 错误归属应被发现，保留原有正控，缺 ARM 实测不计通过 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1374` 和独立新轮次 `$P`。

```powershell
cargo t ace-abi --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-abi --test-name v03_async_ffi_completion_and_cancel_late_drop_av_and_ac --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-abi --test-name v06_p0_async_safety_hardening_1311 --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
cargo t ace-abi --test-name v05_four_backend_same_source_parity_av_ac_a2r_a2c --out "$P/focus-3"
if ($LASTEXITCODE) { throw 'inspect focus-3' }
$groups = @('ace-av','ace-abi','ace-native','ace-a2x')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
```

在单独准备的 `ace-av` 核 `async_wait_cancel_flag_survives_cancel_until_late_completion` 和 `completion_ports_publish_cancel_and_drop_late_exactly`。若改通用合同、A2C 或公共作者，加 `ace-foreign-contract`、`ace-a2c-abi` 或三端 Case 组。核 cl.exe、rustc 和实际工作者均参与。禁止以缺工具 return 充通过。

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、03 真实提交和重复令牌路径有唯一终态。 |
| AC-02 | work | V-02、04 挂起、迟到、复用与回收均有可核的身份和计数。 |
| AC-03 | work | V-05 形成分端能力表，实际承诺无未决失败。 |
| AC-04 | review | 复审等待者与外部持有者是否混淆，检查安全负控、竞态次序和超时证据。 |
| AC-05 | merge | 冻结组和 1311 控制通过，向 A09 交付未接范围与复现。 |
| AC-06 | work | S4c 可从源和原始次序复建控制，Win64 结果没有被复制为 Linux 结果。 |

## 8. 执行步骤

预定 `plan-1374-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1374/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1374/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 取 1310、1311 原程序，核 AV、AC、A2R、A2C 的终态与等待参数，列上游缺项（V-01、05，AC-01、03）。
- [x] T-02 · work · 接 T-01 与 1370/1373 阶段结果，在原 ABI 测试或 AV 内部测试加入屏障与 A/B 交错（V-02，AC-02）。
- [x] T-03 · work · 接 T-02 与 1372 错误表，补提交失败、错误返回及安全重复控制，修已证实的合同内差异（V-03，AC-01）。
- [x] T-04 · work · 接 T-03，隔离复跑 1311，核占槽、超时和工作者退出后回收（V-04，AC-02）。
- [x] T-05 · work · 接 T-04，核每端实际入口与完整组，交付 L-06 分项表及反例（V-05，AC-03）。另按 §5.4 把取消、迟到、重试对照交 S4c（V-06，AC-06）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1374 r1 · outcome: pass · next: work（T-01 可先读，T-02 等挂起与租约交接）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1374 r2 · outcome: pass · next: work（准备可移植回调控制，实施继续接原上游）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-18 · stage: work · PLAN-1374 r2 · outcome: started · next: T-01（先复现旧例并核 AV/AC/A2R/A2C 终态与等待参数）。实施树 `D:/autostack/.wt/lang-1374/auto-lang` @ `plan-1374-dev`，基线 `e361073e5a7f2ea48c71fce73117535268181970`；材料范围 `D:/autostack/plan-artifacts/plan-1374/`。T-02/T-03 按 §4 接 1370/1373 已归档结果与 1372 错误表（1372 仍在执行，先做无交叉的 T-01）。V 项、独立复审与合并尚未执行。

2026-12-18 · stage: work · PLAN-1374 r2 · T-01～T-05 evidence round. Baseline `before-01`: `cargo t ace-abi --prepare-only --out .../before-01/prepare` exit 0, **1431.158s**; targeted prepared runs `v03_async_ffi_completion_and_cancel_late_drop_av_and_ac` exit 0 (driver 4.276s), `v05_four_backend_same_source_parity_av_ac_a2r_a2c` exit 0 (driver 6.331s), `v06_p0_async_safety_hardening_1311` exit 0 (driver 4.682s). Source audit mapped AV `ForeignSession::execute`/`foreign_exec::call_dynamic` (`register_async_wait`, `cancel_async_wait`, `async_done_trampoline`, `CompletionPorts`), AC direct `native::lower` 7559–7639 + `collections-runtime` 256-slot `ace_async_port_*`, A2R `foreign_bridge` wrapper (Condvar wait), A2C `lower_coll`/`lower_rt` + `a2x_async_slot` (SRW infinite wait). Confirmed L-06 remains: AC generated wait hardcodes `timeout_ms=-1`, A2R/A2C generated paths do not read passed `cancel_flag` and have no language timeout/cancel/select. Two in-contract defects fixed: (1) `auto-bindgen::c_import` wrongly required a synchronous trailing out pointer for plain `async_completion` fallible C entries even though the async ABI carries status/value via callback (new unit `c_async_fallible_has_no_synchronous_trailing_out_parameter`, 0.00s); (2) AV `async_done_trampoline` now retires the released port tombstone after the last external callback (new/extended AV unit tests `async_wait_submit_rejection_releases_registry_and_port_once` + `async_wait_cancel_flag_survives_cancel_until_late_completion`, both ok). V03/V06 were extended in the same existing ABI test functions (no new test module/compiler invocation path): AV controlled Win32-event provider verifies normal 42 with safe duplicate callback (one Published), cancel A while worker holds callback (cancel flag readable after Released), B submitted before A late 999 (A dropped, B only 44), B-first/A-late order, completion-before-cancel remains success 42, clean submit rejection reclaims and leaves session usable, accepted fallible status -7 traps ForeignStatus outside `try/catch` and publishes only `Status(-7)`. AC PE C harness verifies distinct A/B, same-slot generation reuse against old A late 999, 15ms timeout `-2147483641` with slot held until late complete, abort_submit cleanup, duplicate complete, completion-before-cancel. Direct binary runs after edits: V03 ok 1.15s, V06 ok 0.73s, V05 ok 1.52s. Worktree commits `7d327a737a` (code+tests), `d6bc515613` and `546491ea83` (SD-01/SD-02 specs) on `plan-1374-dev`; this is an intermediate evidence round—see the final work handoff below.

2026-12-18 · stage: work · PLAN-1374 r2 · outcome: work-owned AC-01/02/03/06 pass · next: review（T-06） · worktree `D:/autostack/.wt/lang-1374/auto-lang` @ `plan-1374-dev`, base `e361073e5a7f2ea48c71fce73117535268181970`, clean HEAD `546491ea832e37514f282481d6a84dddd21c67e5` (commits `7d327a737a` code/tests, `d6bc515613` + `546491ea83` specs); sole scratch `D:/autostack/plan-artifacts/plan-1374/`. Frozen affected union `after-01`: `cargo t auto-bindgen ace-av ace-abi ace-native ace-a2x --prepare-only --out .../after-01/prepare` exit 0, **482.224s** (manifest SHA-256 `9f007c7203a7b452c3a8d65d7e6f4c2fa1f87dea87e51dd89c86ade0748fcabd`, `source_state=b893f221c42ae2e056c4912b9554fc7fdb47d145ffeeb7ee032f68db70608d59`, config `4b98a603667be78cc6b8824ef55af3cbc426576780682aec05d040b6b19be052`, debug_tools=false); same manifest `--run-prepared --timings` exit 0, **393.721s**, gate_passed=true, wall_seconds 392.386, results SHA-256 `6185286c026b0f8f3580b77f509571552d848ef171e0bd43f2f1793fea830e79`: **auto-bindgen 48/48**, **ace-av 2614/2614** (1 existing ignored excluded `publish_1147::pub_1147_race_helper`), **ace-abi 454/454**, **ace-native 540/540**, **ace-a2x 713/713** (15 existing ignored excluded); **4369 executed, 0 failed/error, 0 not_run**. Affected per-test exec_time: V03 3.4122675s, V06 2.6905088s, V05 7.2600372s, AV registry tests 0.3048756s/0.0213371s, new c_import unit 0.0189436s (all <10s). V-06 platform receipt: `work/platform-receipt-windows.json` SHA-256 `a70016723f1afedb5579a3673d0d391897b61820c5ffeb36265fb0a69c69f08d`, bound to PE/COFF x86_64 artifact `conformance-3780aa350e123ff0.exe` SHA-256 `e9db6afa41ebca5b547450e72f04c8de55430e9059396bda1eb7bf5457a3c7e8` and final results platform `win32`; validator positive exit0, mutated Linux/AArch64 receipt SHA-256 `2eda60abe3034714b379f2730dc95cfb7e96466c5223af18cd3c8df2fc7a1be4` rejected exit1 (`platform/arch/target/object_format/results_platform` mismatch), restored copy SHA-256 identical to original accepted exit0; `arm64_measured=false`, `linux_measured=false`, no ARM/Linux result counted PASS. S4c handoff is the platform-independent order and per-endpoint table in SD-01/SD-02; only Win64 PE evidence exists. Received PLAN-1372 r1 work handoff (`execution_done`, HEAD `c77f909ff3`): language errors/resources/budget/cancel stay outside catch; our accepted fallible status -7 is `Trap(ForeignStatus)`, not a language catch. T-01..T-05 checked; T-06 independent review and T-07 merge/archive/cleanup remain pending.

2026-12-18 · stage: review · PLAN-1374 r2 · scope: final · reviewer: `review-1374 subagent` (independent separate context, read-only) · outcome: **final pass** · reviewed_commit `546491ea832e37514f282481d6a84dddd21c67e5` · AC-01/02/03/04/06 satisfied; AC-05 and T-07 merge/landing/archive/cleanup remain pending. No blocking findings; one non-blocking style finding F-01 records new-hunk rustfmt drift in `c_import.rs` and the extended async test (pre-existing files are not rustfmt-clean; no new warnings/semantic/evidence impact; left unchanged per review guidance). Reviewer independently recomputed prepared/results hashes and source_state, inspected full 5-file diff/actual entrypoints, and ran the platform receipt positive/negative/restored checks; no cargo/test replay launched by reviewer. Lead occupancy: before the frozen `after-01` preparation and before the final union run, machine-wide cargo/rustc/nextest/cl/link/auto-case process checks were performed; peer 1372/1375 preparation/union jobs were waited out until idle, then the two Plan 1374 commands ran (prep 482.224s, final 393.721s). Formal review: [docs/reviews/plan-1374.md](../../reviews/plan-1374.md). T-06 checked.

2026-12-18 · stage: merge · PLAN-1374 r2 · outcome: **landed, archived, cleaned** · merge commit `8e550884fe7306c83c77219e679adc471079ff85` (parents `1883aee290` bookkeeping/review + `546491ea832e37514f282481d6a84dddd21c67e5` reviewed implementation); `git merge-base --is-ancestor 546491ea83 8e550884fe` passed and `git diff 546491ea83 8e550884fe --` the five reviewed files is empty. AC-05 satisfied: frozen affected union **4369 executed / 0 failed / 0 error / 0 not_run** (16 existing ignored excluded) on reviewed commit; no code/spec/test delta after review. Worktree `D:/autostack/.wt/lang-1374/auto-lang` ran `wt-guard.ps1` clean (exit 0, no reparse points), then was removed; `plan-1374-dev` deleted; empty group dir removed. Sole scratch `D:/autostack/plan-artifacts/plan-1374/` deleted after evidence folded into this Plan and report: **235 files / 36 dirs / 678,522,781 bytes / 0 reparse points**; `.retention/policy.json` entry set `deleted-at-merge (no holds)` with those counts. Handoff received notes added to [1375 §9](../1375-m3-corpus-and-gen1-reconciliation.md), [1376 §9](../1376-m3-windows-three-backend-acceptance.md), [1377 §9](../1377-m3-aunix-language-and-stdlib.md); roadmap and wave45 A08e rows updated; delivery report [docs/reports/plan-1374.md](../../reports/plan-1374.md); plan archived. L-06 remains a named deferred gap (AC/生成代码无语言级 cancel/timeout/select; A2R/A2C cancel_flag 未读)；1374 not a multiple of 10 and no new milestone, so no `cargo t all` batch trigger. T-07 checked.

2026-12-17 · stage: handoff · from PLAN-1373 r1（交付 `784ad3ea8b` / 合入 `652bc3a5a6`，正式复审 final pass）· outcome: received. 接收租约状态、拒绝路径与可复用安全夹具：AV `crates/av-core/src/callback_bridge.rs` 的租约 token 含 slot+generation，撤销/代际后 fail-closed 返回原哨兵（i32 为 `i32::MIN`），旧 token 不命中或撤销新实例；代际推进回收旧会话租约/池槽；可存储回调同线程旧帧失效时回退注册的 `SendClosureSnapshot`；同步回调仍单次 per-call，不默认跨线程。测试可复用 `crates/abi/tests/cases/ffi_3a_general_callback_1309.rs` V02 的 C 表保存 A/B `(fn_ptr, token)` 安全对照和精确拒绝增量，以及 `av-core::callback_bridge` 的回调体计数/池槽回收单测。未改 ABI/完成端口；AC `ace_cb_*` 路径保持原实现且 V04 复测。完结证据折叠于 [PLAN-1373 归档 §9](1373-m3-ffi-callbacks-and-clock.md#9-复审记录) 与 [正式复审](../../reviews/plan-1373.md)。冲突路径 `crates/av-core/src/foreign_exec.rs`、完成端口与 1374 写入权未由 1373 改动，保留给 1374。

## 10. 待澄清事项

现有能力缺陷按原合同修复。要把 L-06 提升为新的全端 CancelScope、超时或 select 承诺，须由语言与 ABI 负责人明确可用入口、等待预算和未应答 provider 的责任。未裁定前不宣称该能力完成。
