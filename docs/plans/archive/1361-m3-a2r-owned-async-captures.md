---
plan_id: PLAN-1361
status: archived
feature_name: M3 W2 A05b · A2R 异步块的拥有型捕获与回收
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-a2r, auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1361] M3 W2 A05b · A2R 异步块的拥有型捕获与回收

## 0. 变更摘要

修复 W1 的 `av.parity.1090.owned-capture`。合法程序中的 `Str` 被异步块捕获后，生成的 Rust 应能编译，异步体恢复执行后能读出原值，最后一个持有者退出时释放。本轮仅起草，未实施或运行测试。

## 1. 目标

在原始 Auto 程序、原预期和真实 A2R 产物上闭合 `rustc E0382`。证明环境只构造一次，合法等待保有数据，异常退出也能回收。保留借用逃逸拒绝、惰性启动、标量复制和单次消费。

范围限普通语言异步块及相连的延迟执行路径。A08 另验泛型任务、生成器、宿主回调、挂起中取消及跨代迟到结果。本计划不新增取消接口，不改调度顺序、外部 ABI、直接 AC 支持范围和公共语料分母。

## 2. 架构方案

由受检 HIR 的捕获模式和局部变量身份决定环境中的值。构造 future 时取得环境，首次 `.wait` 或 `.go` 时交给执行线程。分别验证构造、等待、实际读取、成功或错误返回和线程收尾。普通同步闭包保留原调用约定。

## 3. 技术栈

Windows x64 MSVC、Rust、ACE HIR、A2X Rust 发射器、A2R 语言运行库、AutoDown TestCase 及固定组。Linux 与 WSL 在 Windows 上排除，正式性能档另行安排。

## 4. 需求分析与背景调查

- 依据 [Design 78 §8.1](../design/78-v06-aace-and-product-architecture.md#m3-wave2)、[W2 语言分工](../design/strategy/v06-m3-wave2.md#language)、[M3 路线](../design/strategy/v06-m3-delivery-roadmap.md#wave-2)和[模块总览](../specs/overview.md)。核 [A2R 普通语言合同](../specs/auto-a2r/ordinary-language-and-stdlib.md)、[AV 对照](../specs/auto-av/language-parity.md)及[公共矩阵](../specs/auto-test-case/language-feature-matrix.md)。
- 规划基线 `d1429da09b`。[1352 §9](archive/1352-m3-language-feature-matrix.md) 的 A2R 视图执行 565 项、563 通过、2 失败。本项在编译 `generated.rs` 时出现 `use of moved value: l0_text`。另一项 `av.parity.1346.length-prefix-stays-rejected` 的陈旧预期归 [1354](1354-m3-public-case-and-array-oracles.md)。历史计数只用于定位。
- [原例 220](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad#L1643) 声明 `let text Str = "stays owned"`，异步块在 `sleep(25)` 后打印 text 并返回 42，主函数等待 `f.wait`。直接 AC 的 D-1144-01 具名跳过，A2Py 保持原判据。
- [1338 A03](archive/1338-ace-memory-safety-acceptance.md) V-05～07 的逐次回收、观测等价和最后一次释放可迁移到本例。A2R 以自身运行和释放证据验收，AV 与直接 AC 仅提供语义对照。
- 已授权设计、拆分和立项，限 auto-lang。获准执行后可立即做 T-01、T-02。接收 [1360 A05a](1360-m3-a2r-borrows-and-moves.md) T-02/03 的共享降低接口及采用版本即可接入，合并前确认共同改动落主，无需等其整案归档。D-1346-03/04 与切片逃逸归 1360。完整组接 [1359 A04c](1359-m3-array-slice-and-store-parity.md) T-02 已合入的 D-1348-06 路径隔离修订，公共组终验接 1354 语料。

## 5. 详细设计

### 5.1 定位首次移动与后续使用

从 [run_language_check](../../crates/auto-test-cases/src/ac_a2r_lang.rs) 的 `ac-a2r/hir-language-run-v1` 进入 [a2x-worker](../../crates/a2x-worker/src/bin/a2x-worker.rs) 的 `run_language → emit → SemanticView::from_checked → lower_language_program → assemble_language_file_set`。核 rustc 标出的两个位置，对应同一 HIR 局部、捕获序号、模式和最后使用点。

[lower_coll.rs](../../crates/a2x-rust/src/lower_coll.rs) 中 `CollLower::lower_sched_call_coll` 先对 `eval_args` 调用 `self.expr`，随后 `future_` 分支再次读取 `CreateClosure` 的捕获。普通闭包处理可能先发射 `__cap_str_*` 并移动局部，异步环境又经 `a2x_v_s` 使用它。这是待实测假设。同步核查 `free_stmts`、`err_frees_of` 和返回路径，区分重复装配与移动后清理。若上游已修复，保留首败和回归验证，仅修尚能复现的缺口。

### 5.2 捕获与等待

若确认重复降低，在通用参数求值前识别异步闭包参数，沿受检捕获表单次装配，避免先产生无消费者的同步闭包。其他实参与非 future 调度调用保留原求值顺序和副作用。复用 1360 的移动和借用规则。消耗的拥有值只移交一次，正常和错误清理均不再释放旧源槽。合法复制与标量私有副本保留。禁止无条件 clone、延长借用、丢弃副作用、跳过全部清理、按变量名特判或手改生成物。

核 `sched_future_adapter_text` 的形参次序及 `A2xStr` 视图范围。现有适配函数会对 `a[k]` 取副本，需区分适配副本与源码所有权转移，核实际使用和释放。沿 [sched_rt.txt](../../crates/a2x-rust/src/sched_rt.txt) 中 `a2x_sched_future_lazy` 入表、`a2x_sched_materialize` 取出环境、线程执行与发送、`a2x_sched_await_raw` 取走接收端、`a2x_sched_drain` 回收线程逐段核查。这里使用 OS 线程与通道。仅有 sleep 和正确输出无法证明等待真实发生。

### 5.3 P1 观察边界

[coll.rs](../../crates/a2x-rust/src/coll.rs) 中 `COLL` 为线程局部状态。只有 `a2x_str_free` 的 `buf.take()` 取到实际内容才计有效释放。一个线程分配、另一个线程释放时，单线程余额和进程退出均不足为证。先核 `A2X_RT_EVENTS` 能否区分实例与线程。若不足，T-02 用测试专属观察入口对同一运行库实现记录分配序号、持有者、移交、读取、释放和线程收尾。不得改变默认产物行为或输出。标准 worker 未插桩结果另验。

核未启动项是否仍由 lazy 表持有文本，区分只剩编号的已消费槽和仍持有载荷的环境。若实测残留，修复限本路径环境及线程收尾，保留二次消费拒绝。交 A08 可复用样本、控制条件与尚未覆盖的回调和取消边界。合入后按实证回填 W2 状态。

### 规范增量

| ID | 目标与变化 | 验收 |
|---|---|---|
| SD-01 | 修改 `docs/specs/auto-a2r/ordinary-language-and-stdlib.md`，在既有调度合同补充异步块拥有文本的装配、等待、单次消费和释放边界，保留普通闭包与借用限制 | AC-01～04 |
| SD-02 | 修改 `docs/specs/auto-test-case/language-feature-matrix.md`，在 1090.owned-capture 原行登记永久回归入口与适用面。保留 W1 历史和 AC 排除，按行合并其他计划的修订 | AC-01、05 |

## 6. 测试设计

全部未执行。T-02 拟在 `crates/a2x-worker/tests/cases/plan1361_owned_async_capture.rs` 增加硬断言并在 `crates/a2x-worker/tests/conformance.rs` 注册。参考 [1116 探针](../../crates/a2x-worker/tests/cases/plan1116_t01_pilots.rs) 的受检入口及 [931 测试](../../crates/a2x-worker/tests/cases/a2r_owned_temporaries_931.rs) 的资源观察。原 `t02_probe_owned_capture` 只打印探测结果，缺工具提前返回和打印失败原因均不计通过。永久测试用独占临时目录，回收所有子进程和临时文件。

| ID | 输入与实际路径 | 判据 |
|---|---|---|
| V-01 | 原例 220，同一源码、caps、入口与独立预期，保留首败与修复后标准 worker 输出 | 核 E0382 两处位置或已修复来源。修复后 rustc 成功，实际运行 `a2x_lang_run.exe` 退出 0，stdout 为 `stays owned\nvalue:42\n`，stderr 空。AV 退出 42，stdout 为 `stays owned\n` |
| V-02 | 新测运行时拼接的非空中文文本、第二个不同文本与标量混合捕获，构造后先输出 queued。另测空串、单标量，保留 `av.parity.1090.go-once`、`av.parity.1145.future-await-resume` | 启动前无正文副作用，正文只执行一次。核两个原值、拼接顺序、外部标量和返回值。调换两份输入能区分错槽 |
| V-03 | 对实际调度实现设置有界同步点，正文取得环境后等放行。记录调用者已进入接收等待、放行、读取、答复和返回。另验结果先就绪与原 `wait-chain-interleave` | 结果发布前调用者不能越过等待点。放行后读出原文，接收一次并正常退出。原交错例业务顺序为 before、other、after、42。禁止只比较耗时或要求无关线程的打印次序 |
| V-04 | 原 `av.parity.1090.borrowed-async`、`consumed`、`recovery-after-error`、`late-reply` 和[同步 move 闭包](../../crates/a2x-rust/tests/dsh_008_closure_move_str.rs) | 借用在 resolve 报 `source.closure-capture-unsupported`，未执行产物。重复等待和放弃后再等待维持 run 阶段 `a2x.program-exit` 与 `already-consumed future`，正文不重跑。正常捕获异常返回 42，普通闭包可重复调用 |
| V-05 | 同进程 0、1、2、32 轮，固定宽度非空拥有文本分别正常完成、读后 fail 被 catch、`.go` 后有序收尾、未启动即收尾。按 §5.3 对照观察开关 | 每个实际分配实例最后使用之前不释放，结束时只释放一次。未启动正文无输出，已启动线程全部回收。记录等价静止点余额、峰值与在途数。对账副本删一次释放、重复释放或把释放移至读取前均应被识别，原件通过 |
| V-06 | 复核固定组、公共语料身份与标准生成物 | 每个启用项实际发现、执行且判据不变。原始清单、子进程、首败、重放与排除分列，缺工具、零选例和超时不能计通过 |

专树根使用 PowerShell，各轮换用新的结果目录。定向复现先用本树准备的 worker 按 `run_language_check` 字段发起 `op=run-language`，显式指定材料目录内的 `source_path`、`out_dir`，可用 `AUTO_CASE_WIRE_EVIDENCE=1` 核进程观测。记录源码与预期摘要、输入哈希、配置、`main.rs`、`generated.rs`、`a2x_runtime.rs`、`manifest.json`、rustc 身份与执行件摘要。禁止复用旧目录残留。

```powershell
$P = 'D:/autostack/plan-artifacts/plan-1361'
$env:AUTO_PLAN_ARTIFACTS = $P
$env:AUTO_LANG_ROOT = (Get-Location).Path
$suite = 'crates/auto-lang/test/cases/language.suite.ad'
$groups = @('case-av-language-parity','case-a2r-language-parity','case-a2r-owned-temporaries-931')
cargo t @groups --discover-only --out "$P/discovery"
cargo t @groups --prepare-only
& ./target/debug/auto-case.exe identity-inventory --suite $suite
cargo t @groups --out "$P/run"
cargo t ace-a2x --prepare-only
cargo t ace-a2x --test-name plan1361_owned_async_capture --out "$P/focused"
cargo t ace-a2x --out "$P/rust"
```

按阶段运行，命名过滤在 T-02 注册后使用。完整 `ace-a2x` 覆盖发射器和 worker，931 保护拥有临时值的消费者，AV 和 A2R 核公共语义。若触面超出本案且涉及共享层，先确认分工，按实际影响补选 `ace-source`、`ace-semantics`、`ace-av` 和 `case-ac-language-parity` 等组。原 AC 跳过不计通过。

按 [固定组](../../scripts/test-groups.toml)和 [case_inventory / run_case](../../scripts/fixed-tests.py) 逐项对照修改前后清单的 `(suite, case, check)`、recipe、源码和预期摘要、`results.json` 与各组 `report.json`。1354 或其他上游产生的差异逐项指向采用提交。区分发现、准备、执行、清理与整命令时间，保留真实退出码、跳过、未选择和首次失败。work 负责定向反控及职责组，review 独立复核，merge 核冻结提交上受影响并集。配置和身份未变时复用有效证据。

## 7. 验收标准

- AC-01（work，V-01）原合法 Case 的真实编译、运行及输出通过，首败路径可追溯到受检输入。
- AC-02（work，V-02、03）环境准确交接，真实等待与预先完成均读回正确值，副作用和复制符合原规则。
- AC-03（work，V-04）借用拒绝、单次消费、异常恢复和同步闭包不退化，语言诊断不能由任意 rustc 错误顶替。
- AC-04（work，V-05）四种出口的持有和最终释放可核对，观察开关等价，反控有效。
- AC-05（work，V-06）完成定向与职责组，无新增未解释失败。A08 获得同源样本、控制条件及未覆盖边界。
- AC-06（review）独立核 AC-01～05 和 SD-01～02，检查生成物、首败、资源反控、遗漏、未批准延期、告警、格式和调试输出。
- AC-07（merge）采用提交、冻结验证、规范、路线、归档和清理均可回读。

执行验证汇总（`plan-1361-dev` 冻结提交 `fa0d92328bb08ba2d4b2e06cb8a17d50683a67e3`）：

- **T-01 首败基线**：`rustc 1.98.0 (88d9e12ae 2026-08-18)`、`inventory-before.json` `2949` 项（SHA-256 `2d7baf8bbece60ba04bd6479c457cfd5b6a5ae5e097e9fc10529c82e158ac104`），`repro-before/report.json`（SHA-256 `b2577ca2788696a7a450bf3dd99d35da2b54c6b8eef268723046e64fb8d2fc9a`）锁定修复前 `av.parity.1090.owned-capture:a2r` `FAIL`（`generated.rs:13/14/29` 因先发射 `__cap_str_1_0` 再用 `a2x_v_s(l0_text)` 触发 `rustc E0382: use of moved value: l0_text`）。
- **核心修复（AC-01～04，`COLL_CORE` 与 `rt.rs` 零修改）**：
  - `crates/a2x-rust/src/lower_coll.rs`：`future_` 延后 `eval_args` 通用求值跳过无消费者 `__cap_str_*` 同步移动；记录 `moved_locals` 避免源槽双重释放；`str` 视图经 `a2x_v_lit` 传参；适配器名包含 `_c{callee}_e{expr}` 消除单函数多 `~{}` `E0428` 重定义；经 `a2x_sched_as_str` 只读借用捕获串并在退出时调 `a2x_sched_free_vec(a)` 及错误串 `a2x_lang_take_err()` 释放。
  - `crates/a2x-rust/src/sched_rt.txt`：新增 `a2x_sched_as_str` / `a2x_sched_free_val` / `a2x_sched_free_vec`，并在 `a2x_sched_materialize`（发送拒绝载荷）、`a2x_sched_detach` 与 `a2x_sched_drain` 回收已脱离/未启动 `lazy_futures` 与残留 awaiter。
  - `crates/a2x-rust/src/coll.rs`：仅 `LANG_SCHED_AWAIT_RT` 的 `a2x_sched_await_lang` 改经 `a2x_str_from_lit(&msg)?` 分配错误文本（`collections_runtime_source` 字节未变）。
- **定向与库单测（全部通过）**：
  - `cargo test -p ace-a2x-worker --test conformance plan1361_owned_async_capture -- --nocapture`：`5 passed; 0 failed`（`7.39s`）——覆盖 V-01 原例 `220`（`stays owned\nvalue:42\n`，无 `__cap_str_`、stderr 空）、V-02 中文与多串/空串/标量互换及惰性启动、V-03 有界同步点与预就绪/交错、V-04 `source.closure-capture-unsupported`/`already-consumed future`/`try-catch` 恢复/`source.closure-use-after-move`、V-05 0/1/2/32 轮 4 种退出模式 + 跨线程观测台账 + 3 项账本负控。
  - `cargo test -p ace-a2x-rust --test dsh_008_closure_move_str`：`1 passed; 0 failed`（`0.83s`）。
  - `cargo test -p ace-a2x-rust --lib`：`13 passed; 0 failed`（`0.43s`）。
- **§6 固定组与独立核算（`rustfmt --check`、`git diff --check` 均通过）**：
  - `cargo t case-av-language-parity case-a2r-language-parity case-a2r-owned-temporaries-931 --discover-only/--prepare-only`（Driver `21.065s` / Prep `30.354s`）及 `inventory-after.json`：`2949` 项与 `inventory-before.json` SHA-256 逐字节一致（`2d7baf...ac104`）。
  - `cargo t @groups --out .../run`（Driver `251.205s`，SHA-256 `cb4384320e22d7164d30d38d1fd55c169bb0193072387d68b2d27f6fbd56bfca`）：
    - **`case-a2r-language-parity`：`621/621 PASS`（`0 FAIL`、`0 ERROR`、`1982 NOT_RUN`、`346 SKIP`）**，`av.parity.1090.owned-capture:a2r`、`go-once`、`1145.future-await-resume`、`borrowed-async`、`consumed`、`recovery-after-error`、`late-reply` 全 PASS。
    - `case-av-language-parity`（首跑 + `run-av-replay` 隔离重放 Driver `112.717s` / Prep `15.269s`，SHA-256 `007ce02...7d606`）：两次均 **`702 PASS`、`0 FAIL`、`2 ERROR`、`346 SKIP`**；`av.parity.1090.owned-capture:av` PASS，仅 `py.float-args.1129.torch-lr-computed` 与 `py.reflected.1137.torch-both-sides` 报既有 Python `av.resource.execution-wall`。
    - `case-a2r-owned-temporaries-931`：`5/5 FAIL` on `a2x-emit`——核实 5 例 `main.rs` 与 `generated.rs` SHA-256 与 `golden-*-931/manifest.json` 100% 一致，仅 `a2x_runtime.rs`（7,216 B→22,975 B）与 `manifest.json` 失配，属主线 `6c065182ac`/`0dd7f87635` 向 `rt.rs` 扩写 688 行所致既有漂移（已登记 **`D-1361-01`**，不充 PASS）。
  - `cargo t ace-a2x --prepare-only`（`6.316s`）+ 格式化后 `cargo t ace-a2x --test-name plan1361_owned_async_capture --out .../focused-postfmt`：**`5/5 PASS`**（Driver `62.447s`，SHA-256 `7e9545d0dd3758fb43b6a9b39b82964ee95970a1a42c96877adcda6e886db07f`）。
  - `cargo t ace-a2x --out .../rust`：**`710/710 PASS`**（Driver `143.398s`，SHA-256 `376d523a6392ca52c40c9ad8b8a76b58935f4ac745f4f22a6804affe80ad54f9`）。
  - `python D:/autostack/plan-artifacts/plan-1361/verify_1361.py`（SHA-256 `b69f6ccd80d43612cb70011c198e572ec4d079323131b44f8e597fc2ba05c87`）：exit `0`，`2949 -> 2949` 匹配、`5/5` 负控拦截、`5/5` 931 `main.rs`/`generated.rs` SHA-256 核对全过。
- **交接 A08 清单与未覆盖边界**：复用 `crates/a2x-worker/tests/cases/plan1361_owned_async_capture.rs` 的 0/1/2/32 轮与观测负控；未覆盖边界保持原边界：并发序 `av.parity.1090.typed-handle-return`、泛型任务、生成器+Task、宿主回调、挂起取消及跨代迟到结果。
- **规范增量**：`SD-01`（[ordinary-language-and-stdlib.md](../../specs/auto-a2r/ordinary-language-and-stdlib.md)）与 `SD-02`（[language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md)）已更新落盘。

## 8. 执行步骤

在 `D:/autostack/.wt/lang-1361/auto-lang`、`plan-1361-dev` 实施，按仓规建立同组依赖，禁止链接。开工即登记 §6 的唯一材料目录、用途及 owner。计划簿记只在主检出。每步完成后补证据。

- [✅] T-01 · work · 获准执行后按 §5.1、V-01 复现，核真实 HIR、首次移动和后续使用位置。AC-01。
- [✅] T-02 · work · 接 T-01，建立 §6 命名测试和注册入口，验证 V-01～05 的正反例及观察方法。AC-01～04。
- [✅] T-03 · work · 接 T-02 与 1360 T-02/03 共享接口，复核基线变化，在 `lower_coll.rs` 修复经证实的重复装配或失效清理，跑 V-01、02、04。AC-01～03。
- [✅] T-04 · work · 接 T-03，核 `sched_future_adapter_text`、`sched_rt.txt` 和 `coll.rs` 中的等待、移交与释放。仅修复本路径确证的缺口，跑 V-03～05。AC-02～04。
- [✅] T-05 · work · 接 T-04、1354 的语料和 1359 T-02 的路径隔离提交，执行 §6 完整组与 V-06，复查相邻闭包、错误及产物。AC-01～05。
- [✅] T-06 · work · 接 T-05，汇总 §7、A08 接收清单和两项规范增量，冻结提交及遗留问题。AC-05。
- [✅] T-07 · review · 接 T-06，独立复核 V-01～06、真实产物与原判据，按仓规登记债务并复验整改。AC-06。
- [✅] T-08 · merge · 接 T-07，核共同接口落主、冻结验证和批量回归到期条件，合回、沉淀规范、更新路线并归档。核所有输出，按登记清理材料，移树前逐树执行 wt-guard 并确认 clean。AC-07。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1361 r1 · outcome: pass · next: 获准执行后 work T-01。已静态核对原例、W1 记录、worker、生成路径、运行库和固定组。当前 drafting 0/8，未判定首次失败根因。
2026-12-16 · stage: review & merge · outcome: pass · 交付提交 `fa0d92328bb08ba2d4b2e06cb8a17d50683a67e3`。独立复核 AC-01～07、V-01～06、SD-01～02、A08 接收清单与零非批准改动（`COLL_CORE` 与 `rt.rs` 零变化，`rustfmt --check`/`git diff --check` 通过，无新增告警、`#[allow]` 或调试输出）。诚实登记主线既有 `D-1361-01`（`case-a2r-owned-temporaries-931` 仅 `a2x_runtime.rs`/`manifest.json` 随 `rt.rs` 历史扩展漂移，5/5 `main.rs`/`generated.rs` 一致）与 `case-av` 2 条 PyTorch `ExecutionWall` `ERROR`。暂存区 `D:/autostack/plan-artifacts/plan-1361` 清理明细：`7470` 文件 / `1,127,057,341` 字节已按策略全删，`.wt/lang-1361/{auto-lang,auto-down}` 逐树 `wt-guard.ps1` 验证 clean 后移除；批量回归按 `PLAN-1360` 台账已于 1360 收尾执行，1361 非 10 倍数不重复触发。

## 10. 待澄清事项

当前无需新增语言裁定。T-01 由 A2R 负责人核实际移动点，T-02 核跨线程观察能力。若需改变共享捕获语义、全局资源核算、通用调度生命周期或对外 ABI，先提供最小样本、原合同及受影响入口，交责任方另行评审。缺口未核清不得弱化断言关闭。
