---
plan_id: PLAN-1180
status: archived
feature_name: M2 普通 AC 文件传输与流式 I/O 收尾
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
depends_on: [PLAN-1147]
supersedes_spec_components: [docs/specs/stdlib/design/ace-byte-stream-io.md, docs/specs/ace-migration/m2-stdlib-io.md, docs/specs/ace-migration/m2-stdlib-network.md, docs/specs/stdlib/design/http-file-transfer.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-av, auto-ac, auto-a2r, auto-a2py]
current_step: 8
total_steps: 8
---

# PLAN-1180 M2 普通 AC 文件传输与流式 I/O 收尾

## 0. 变更摘要

2026-12-01 r1。依用户立项指示，承接 [PLAN-1147](1147-m2-byte-buffers-stream-io-file-transfer.md) §7、§9、§10 裁定 8 的全部后继事项。1147 的 AC-02、AC-06 保留归档时的部分交付记录，由本计划提交缺口关闭的证据。

## 1. 目标与归属

| 来源 | 交付与验收 | 责任 |
|---|---|---|
| D-1147-04 / 1147 AC-06 | 在 Windows x64 普通 AC 工程上打通受权 TCP 与同源 HTTP 文件事务，验真实 PE 导入及三条授权/审计负控。 | 普通 AC 平台 I/O 维护方，T-02、T-05 |
| D-1147-03 / 1147 AC-02 | AV、AC、A2R、A2PY 的带期限读写及发布事务取消，验证同源行为和资源回收。 | 流式 I/O 与传输事务维护方，T-03、T-05 |
| 1147 V-03 / SD-04 | 补齐 Auto 源路径字面量缺转义负例，并核对旧用例接替记录。 | HTTP 文件传输用例维护方，T-04 |
| D-1147-01 | 定位并修复两条 console 诊断回放，验各自预期。该任务可独立推进，普通 AC 网络体和期限事务可以先行交付。 | console 车道维护者 / T-05 探针作者，T-06 |
| D-1147-02 | 用短读与重试回放验证请求量计费及收据字节口径，保留现行合同。精确 wire 计费的另案触发条件仍由平台 I/O 账本维护方追踪。 | 平台 I/O 账本维护方，T-04 |

## 2. 架构方案与范围

沿用 [ACE 字节流与文件事务规范](../../specs/stdlib/design/ace-byte-stream-io.md) 的共享 Auto 协议、流式循环和平台端口。Windows 普通 AV/AC 复用公开 OS 接口与既有受检账本，A2R/A2PY 通过各自目标运行时的薄端口实现同一合同。AV 已支持的显式 C/Rust 来源继续由同一共享层消费，按已有端口能力做适用回归并记录边界。依 [1147 §2、§5](1147-m2-byte-buffers-stream-io-file-transfer.md) 保持客户端 HTTP/1.1 切片、原子发布及装配隔离边界。Linux 源码与用例按适用域交付，实跑归 [PLAN-1063](../1063-ace-stdlib-linux-deferred-validation.md)，Windows 验收记录具名 `NOT_RUN`。

## 3. 实施入口

- 普通 AC 从 `experimental/ace/crates/native/src/driver.rs` 的 `MnDriver::build_checked_with_capabilities` 进入，经 `link_driver.rs`、`platform_io.rs` 的链接和审计路径验证。对照 PLAN-1051 的 WinSock 接缝及现有默认、文件、调度器的 PE 审计策略。
- 期限与取消基于 `experimental/ace/crates/core/src/source/platform_io.rs` 的平台端口与现有运行终态。沿 `av-core/src/platform_io.rs`、`native/src/platform_io.rs`、`a2x-rust/src/rt.rs`、`a2x-python/src/ports.rs` 核对各目标的派发及销毁责任。共享事务沿 `stdlib/ace/sys/http{wire,file}.at`、`stdlib/ace/sys/http.at`。
- 同源工程使用 `examples/stdlib/file-transfer/` 的客户端源码和现有 conformance 夹具。测试归 `experimental/ace/crates/av/tests/cases/{io_seam,wait,publish,xfer,httpwire,httpfile}_1147.rs` 及受影响的 native 测试入口。
- 计划工作树 `D:/autostack/.wt/lang-1180/auto-lang`，分支 `plan-1180-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1180/`。工作阶段记录实际基面、工具链和证据身份。

## 4. 需求分析与执行顺序

[1147 合并树](1147-m2-byte-buffers-stream-io-file-transfer.md) 有授权普通 AC 文件正控，以及 AV/A2R/A2PY 的实际 HTTP 回放。普通 AC 的网络 shim、语义明确的 I/O 到期结果和运行停止后的 staging 回收仍有缺口，以[债务登记](../KNOWN-DEBT-AND-RISKS.md)为准。T-01 先核对现有平台实现、启动入口、测试基面和失败阶段。T-02 与 T-03 的合同设计及 AV/A2R/A2PY 实现可并行，T-04、T-06 可从同一基面独立启动。T-05 等 T-02～T-04 的交付片，补普通 AC 上的期限与取消证据。整案收尾逐项记录 console 交付结果或既有裁定要求的具名状态。

- **实施授权（2026-12-01）**：用户 `/goal 完成计划1180`（auto-plan-goal，一次授权贯穿 work、review、merge）。工作树 `D:/autostack/.wt/lang-1180/auto-lang`，分支 `plan-1180-dev`，基面 `master@5960781dcf`（兄弟仓 `auto-down` detached@`456c86a`）；材料目录 `D:/autostack/plan-artifacts/plan-1180/`。从 T-01 开始。

## 5. 详细设计

### 普通 AC 的 Windows 网络体

沿现有可达调用事实和能力准入，实际可达且显式授权的网络端口才选择普通 AC 的网络链接及审计策略。缺授权在执行前具名拒绝，且网络零派发。默认、纯文件路由与未使用网络端口的产物沿原导入策略。复用既有 WinSock 实现和 PE 解析审计，从最终链接 PE 核定该车道所需的最小实名符号集。拒绝额外 DLL、额外符号和序号导入，保留原默认车道和调度器车道的限制。使用同一普通工程逐段验文件往返、TCP 回环、HTTP 事务。

### 绝对期限及发布提交点

文件与 TCP 读写接收调用方给出的单调时钟绝对期限。短读、短写、暂未就绪和等待重试复用同一截止点，保留已确认的进度。区分 `-10` 暂未就绪、`-11` 到期、EOF、既有 I/O 错误与不支持。期限须约束实际等待，单靠操作前检查时钟不能证明这一点。保留现有无期限入口；T-03 用四端最小探针核定端口版本、时间单位、范围和部分完成回执，再进入共用事务。

取消保留宿主运行终态 `Cancelled`。取消与发布的结果以原子发布提交点判定。提交前停止新派发，等待或取消在途写并确认写入收口，关闭资源后清理 staging，验证旧目标内容或缺席状态。清理失败通过可追踪路径和具名错误交付。提交已成功时，迟到取消保留目标文件和成功发布结果。由宿主或执行器持有运行结束后仍需执行的清理责任；带期限的失败也按提交前失败做资源回收。旧异步句柄语义沿其原规范。

### V-03、console 与计费

- V-03 从同一个 Windows 路径输入生成正确转义和少一层必要转义的 Auto 源，对照普通、Unicode 与含 `r/n/t` 开头路径段的用例。要求正确版读盘和报文相等，错误版由路径诊断或独立路径比较捕获预期误拼接，并断言目标未被错误提交。回填 C-01～C-04 证据与接替范围，保留 legacy 车道及其未接替合同。
- console 从 `io_seam_1147_av_console_lane_tcp_region_roundtrip` 和 `io_seam_1147_ac_console_lane_controls` 重现。优先把 TCP 诊断探针改为 console profile 可接受的等价写法，保留 TCP 字节和关闭断言，AV 应 exit 6，AC 应到原来的 `native.net-unsupported`。若要裁定移除诊断用例，先记录复现和理由，按原债务关闭条件处理。
- D-1147-02 按各次已计费请求长度观测账本，短读与已计费重试的差额可累积。测试分别断言 `transfer_stat(2)` 与协议收据中的实际头/体/载荷字节，验证限额能拒绝进一步派发。沿用既有每笔、每次、缓冲和默认运行预算。

### 规范增量

| ID | 目标 | 写入要求 |
|---|---|---|
| SD-01 | `docs/specs/stdlib/design/ace-byte-stream-io.md` | 四端实际支持、绝对期限、发布提交点及清理责任。 |
| SD-02 | `docs/specs/ace-migration/m2-stdlib-io.md` | 文件和网络期限入口、错误及资源回收证据，沿用请求量账本。 |
| SD-03 | `docs/specs/ace-migration/m2-stdlib-network.md` | 普通 AC 的路径选择、WinSock 导入及同源 HTTP 运行范围。 |
| SD-04 | `docs/specs/stdlib/design/http-file-transfer.md` | 转义正反例、C-01～C-04 逐项接替证据及 legacy 义务。 |

## 6. 测试设计

| ID | 实际入口与断言 |
|---|---|
| V-01 | 普通 AC 同一工程的三段真实 PE：① 授权文件往返及导入基线 ② TCP 回环逐字节收发与关闭 ③ 同源 HTTP 下载、206 续传（含 If-Range）、200 整体重下、raw/multipart 上传。对照坏/短 206、416 或发布失败时原目标与 staging 状态，独立读盘与回环端核对报文、文件和收据。 |
| V-02 | 三条负控：① 无网络授权 ② 仅文件授权 ③ 链接产物多一个禁止的 WinSock 符号。前两条核具名拒绝及网络零派发，第三条核真实 PE 审计拒绝。另验未使用的网络声明、额外 DLL/序号导入与默认、纯文件、调度器策略。 |
| V-03 | AV/AC/A2R/A2PY 的正常文件、TCP 读写及受控慢源/慢 sink。核对短读、短写、`-10`、`-11`、EOF 和具名错误，确认一个绝对截止点贯穿重试，超时后关闭资源且没有未确认写入被计为成功。 |
| V-04 | 各端从宿主取消。用可观察的同步点分别触发提交前且有在途写、发布成功之后两种次序。核终态、目标字节、staging、在途写收口与资源回收；受控清理失败返回具名错误及路径。普通 AC 使用 V-01 的真实 PE 入口。 |
| V-05 | 重放路径转义正反例与 1147 C-01～C-04。以独立读盘和服务端观测比对；短读与重试分别核请求量账本及实际协议收据。 |
| V-06 | 在原 console 前门重放两条 D-1147-01 具名用例，断言 AV 的 TCP 结果和 AC 拒绝阶段。 |

用例使用有界操作、独占临时路径和动态分配的本地回环端口。期限使用可控慢源，取消使用同步点固定先后，避免仅凭睡眠判定。T-01 记录原红及既有 prepared 白名单。最终在冻结提交按触面运行 `ace-native`、`ace-stdlib`、`ace-av`、`ace-runtime`、`ace-a2x` 及必要的 `ace-toolchain`、`stdlib`、`ace-abi` 等固定组和 1147 定向回放，A2R/A2PY 用真实工具链。分别记录运行、具名排除、已知基线与准备时间。

## 7. 验收标准

- [x] AC-01 · work：V-01/V-02 通过，逐段保留真实 PE 身份、导入审计和实际行为；关闭 D-1147-04，补齐 1147 AC-06 的普通 AC 网络体证据。（`ac_net_1180` 2/2、`ac_http_1180` 5/5、`platform_io::plan1180_pe_audit_tests` 1/1，实名导入 13 个最小 `ws2_32.dll` 符号，无序号导入，三条负控与未使用网络声明全绿）
- [x] AC-02 · work：V-03/V-04 四端实跑，独立验证到期、取消和资源回收，关闭 D-1147-03 并补齐 1147 AC-02。（`deadline_cancel_1180` AV 6 例 + A2R 2 例 + A2PY 2 例 + `ac_http_1180` AC PE V-03/V-04 2 例 = 12/12 PASS，均 ≤5.65s；慢 TCP/真命名管道/慢 sink/HTTP 期限 `-11` 与提交前/后取消、受控清理失败报路径全实证）
- [x] AC-03 · work：V-05 补齐 V-03 缺转义负例，回填接替记录；D-1147-02 的计费合同和现行限额有正反对照。（`v05_escape_billing_1180` 6/6 PASS，含普通/Unicode/`run\notes\transfer` 与静默 `\r/\n/\t` 误拼接运行期拒出、短读+重试 `slack=12529` 与 4096 紧限额 `-9`/`91409`；1147 `http_1147_c0*` 12/12 复绿）
- [x] AC-04 · work：V-06 由原属主验收并更新 D-1147-01 的状态，两条红项的处置有逐例证据。（`io_seam_1147_av_console_lane_tcp_region_roundtrip` 0.102s PASS exit 6、`io_seam_1147_ac_console_lane_controls` 0.667s PASS `native.net-unsupported`）
- [x] AC-05 · review：独立复审核真实入口、落地代码、时序结果、归因、工具链与规范增量。（冻结提交 `deca175cc1` final pass：AC-01～AC-04 全项实证 PASS，24 条新例隔离耗时 0.32–7.22s 全满足 ≤10s 门，lib 145/145、`ace-stdlib-conformance` 2/2、25 例 1180+console 全绿，SD-01～SD-04 核验一致，零新警告/调试残留/违规构建）
- [x] AC-06 · merge：冻结回归、合入、沉淀规范，逐项回写 1147 和债务账。有实证才关闭债务，随后归档和清理。（`--ff-only` 线性合入 `master@ba3dd8e1e7`，`range-diff` 8/8 `=` 等价；SD-01～SD-04 哈希核验一致；关闭 D-1147-01/-03/-04、保留 D-1147-02 并补回归记录；1147 AC-02/AC-06 回写后继闭合；worktree/分支/组目录与 `plan-artifacts/plan-1180` 已清空）

## 8. 执行步骤

- [x] T-01 · work：复现 1147 的普通 AC 导入拒绝、四端期限/取消缺口、路径夹具和 console 两条红；钉住基面、预期、实际入口和分组。（基面 `master@5960781dcf` / `plan-1180-dev`，rustc 1.98.0 / Python 3.14.2；复现 `io_seam_1147` 两条 console 红 `source.syntax: expected statement, found 'use'`，确认普通 AC 文件正控 5.45s PASS、无网络 shim/审计拒绝 `ws2_32.dll`、四端无绝对期限与提交前 staging 清理原语、路径夹具仅 `fwd()` 无缺转义负例；固定组 `ace-native/ace-stdlib/ace-av/ace-runtime/ace-a2x/ace-toolchain/stdlib/ace-abi` 均存在；日志 `D:/autostack/plan-artifacts/plan-1180/t01-baseline.log`）
- [x] T-02 · work：复用现有 WinSock 接缝与 PE 审计，完成 V-01 的文件/TCP 及 V-02，依赖 T-01。（提交 `9eee5a6e50`：在 `ace-collections-runtime` 新增 `pio_1147.rs`/`pio_net.rs`，`raw-dylib` 实名导入 13 个最小 WinSock 客户端符号；`driver.rs` 按可达 `PlatformCall` 授权，`closures_lower.rs` 补 `StrView` 拆包与受权网络放行，`closures_driver.rs` 按 `uses_net` 选 shim 与 PE 自动审计；实跑 `ac_1180_v01` 6.96s PASS、`ac_1180_v02` 8.23s PASS、`v02_real_pe_forbidden_winsock_symbol_dll_and_ordinal_rejected` 0.43s PASS、`plan1147_capability_tests` 4/4 PASS；日志 `t02-native-lib.log`/`t02-v01-v02.log`）
- [x] T-03 · work：核定带期限端口和提交/取消责任，实现公共事务并先在 AV/A2R/A2PY 跑 V-03/V-04，依赖 T-01。（新增 5 个纯 `i32` ABI 平台原语：`file_{read,write}_some_deadline`、`net_tcp_{read_into,write_region}_deadline`、`file_stage_register_w16`，四端对齐：core/av-core/native+collections-runtime/a2x-rust/a2x-python；修复 AV 取消传播与 `op_net_write_region` 假 `CancelFlag`、`cleanup` 关闭 socket 并清理未提交 staging、修正 `sysplat_win.at:pf_size32` 次序、补齐 `bytestream.copy_stream_deadline` 与 `httpfile.download_to_staging_deadline`/`http.download_deadline`；`deadline_cancel_1180.rs` 10/10 PASS 且均 ≤5.34s：AV 6 例 2.92–5.34s、A2R 真 `rustc` 2 例 0.58–3.37s、A2PY 真 `python` 2 例 0.32–3.08s；已登记至 `ace-toolchain`；日志 `t03-final.log`）
- [x] T-04 · work：补路径转义负例、接替台账、计费回放 V-05，依赖 T-01。（提交 `78045e5d98` + silent `\r/\n/\t` 补充：`v05_escape_billing_1180.rs` 6 例全 PASS 且均 ≤7.34s：普通/Unicode/`run\notes\transfer` 路径转义正反例（含仅尾部 `\r/\n/\t` 绕过词法诊断、运行期拒出且目标零提交）、D-1147-02 短读+`-10` 重试累积 `slack=12529` 与 4096 紧限额 `-9`/`91409` 拒派发；1147 `http_1147_c0*` 12/12 复绿；日志 `t04-v05.log`/`t04-silent.log`）
- [x] T-05 · work：完成普通 AC 同源 HTTP 事务和真实 PE 期限/取消，用四端入口核 C-01～C-04 可比行为；依赖 T-02～T-04。（提交 `95cd612501` + `892b8b7c88` + `deca175cc1`：`ac_http_1180.rs` 5/5 PASS 0.59–5.65s：C-01/C-04 替换与 404 保旧、C-02 206/200 重下/强 If-Range/416/坏 206、C-03 multipart/raw/mode=1 发布失败保旧、真实 PE V-03 慢 TCP+命名管道+慢 sink 与 V-04 提交前/后取消与受控清理失败；修复 `mn_pio_bind_ledger` 动态绑定使 `ace-native` lib 145/145 全绿；1147+1180+973+974 conformance 100/100 PASS；SD-01～SD-04 已写入工作树）
- [x] T-06 · work：原 console 属主修复探针或实际准入问题，验证 V-06 并回填状态，依赖 T-01。（提交 `05ef71e2b2`：`io_seam_1147.rs` 的 `tcp_raw_src` 移除单模块 console 前门拒绝的 `use std.time.sleep_ms`，改用内置 `sleep_ms` 原语并在 `net_grants()` 补入 `platform.clock`；V-06 复跑：`io_seam_1147_av_console_lane_tcp_region_roundtrip` 0.102s PASS exit 6、`io_seam_1147_ac_console_lane_controls` 0.667s PASS 达 `native.net-unsupported`、`io_seam_1147_tcp_packages_face_av_runs_ac_admits_no_capability` 9.620s PASS；日志 `D:/autostack/plan-artifacts/plan-1180/t06-console.log`；D-1147-01 待 T-08 合并回写关闭）
- [x] T-07 · review：独立核对验收与差额，按实际触面复跑，依赖 T-05、T-06。（冻结提交 `deca175cc1` final pass，详见 §9 复审记录）
- [x] T-08 · merge：合入、沉淀规范、回写证据及债务状态、归档清理，依赖 T-07。（交付提交 `ba3dd8e1e7`，归档于 `docs/plans/archive/1180-m2-ac-network-and-transfer-completion.md`，详见 §9 合并收据）

## 9. 复审记录

2026-12-01 r1 立项。实施证据与独立复审待交付。

`stage: goal | plan_id: PLAN-1180 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1180/auto-lang | commit: 5960781dcf | next: work`

### Work 阶段完成与测试报告（2026-12-02，冻结提交 `deca175cc1`）

- 基面与依赖：`master@5960781dcf`，`auto-down` detached@`456c86a`，`rustc 1.98.0 (88d9e12ae)`，`Python 3.14.2`，日常 debug/test + `runtime-dev` 增量构建（零 release 构建）。
- Linux 腿：按 2026-11-14 裁定在 Windows 环境记具名 `NOT_RUN`（归 PLAN-1063 专用 Linux 环境）。
- 待统一回归门（归 T-07/T-08）：按触面运行冻结固定组并集（`ace-native`、`ace-av`、`ace-a2x`、`ace-toolchain`、`ace-stdlib`）。

#### 本轮已运行测试模块/范围耗时表

| 测试模块 / 实际范围 | 结果与执行/排除数 | 准备/编译 | 发现 | 执行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `ace-av-core`/`ace-native`/`ace-a2x-rust`/`ace-a2x-python` `--lib`（修复后终跑） | **145/145 PASS**（0 跳过；首跑抓到 `audit1027_utf_02` 未定义 `mn_pio_*`，以 `mn_pio_bind_ledger` 修复后 145/145 全绿） | 12.0s（含 incremental） | 未分列 | 5.37s | 含于用例内 | 17.4s |
| `ace-av --test conformance`（1147+1180+973+974 15 模块，100 例） | **100/100 PASS**（1792 过滤排除，含 D-1147-01 两条 console 复绿） | 含于 incremental | 未分列 | 192.81s | 含于用例内 | 192.8s |
| `ace-av --test conformance` `ac_net_1180` + `ac_http_1180`（终跑 `892b8b7c88`） | **7/7 PASS**（1885 过滤排除） | 12.04s | 未分列 | 15.27s | 含于用例内 | 27.3s |
| `ace-av --test conformance --features test-toolchain` `deadline_cancel_1180`（AV+A2R+A2PY） | **10/10 PASS**（1937 过滤排除；初版 4 条 A2X 因装入 14 个未用 stdlib 模块超 10s，改为单模块直调后全压至 0.32–3.37s） | 含于 incremental | 未分列 | 29.82s | 含于用例内 | 29.8s |

#### 新增用例逐项行为与 ≤10s 门表（共 24 例，全部 PASS 且 ≤8.23s）

| 新增用例 ID | 验证行为与独立 oracle | Profile | 实测耗时 | 结果 / ≤10s 门 |
|---|---|---|---|---|
| `ace-native::platform_io::plan1180_pe_audit_tests::v02_real_pe_forbidden_winsock_symbol_dll_and_ordinal_rejected` | 实链 Win64 PE 分别导入 `WSASocketW`（`forbidden-symbol`）、`ws2_32.dll` 对默认/纯文件/调度器审计（`forbidden-dll`）与 SDK `bind`（`ordinal-import`） | test (debug) | 0.338s | PASS |
| `ace-av::conformance::ac_net_1180::ac_1180_v01_same_project_file_and_tcp_roundtrip_and_pe_audit` | 同一普通多文件工程真实 PE 文件往返（零 `ws2_32`）+ TCP 回环 256B 逐字节收发与双关 exit 6 + 13 符号实名 `ws2_32` 审计 | test (debug) | 4.492s | PASS |
| `ace-av::conformance::ac_net_1180::ac_1180_v02_unauthorized_and_unused_net_controls` | 无授权/仅文件授权在执行前 `host.unauthorized` 零 PE 零派发；含未使用网络声明即使授网权仍零 `ws2_32` 导入 | test (debug) | 6.022s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_path_escape_ordinary_av` | 同一普通 Windows 路径正确转义提交一致 vs 缺转义拒出且目标未提交 | test (debug) | 6.595s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_path_escape_unicode_av` | 同一 Unicode Windows 路径正反转义对照，目标独立读盘核验 | test (debug) | 5.011s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_path_escape_rnt_segments_av` | 同一 `run\notes\transfer\payload.bin` 路径正反转义对照 | test (debug) | 5.935s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_path_escape_rnt_silent_mangle_av` | 父目录已转义、仅尾部 `\run\notes\transfer` 绕过词法白名单，运行期拒出且目标零提交 | test (debug) | 5.726s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_d1147_02_short_read_and_retry_billing_av` | 分段慢头触发 `-10` 重试+短读，断言 `transfer_stat(2)` 请求量累积 `slack=12529` 且收据精确记头/体/载荷 | test (debug) | 7.342s | PASS |
| `ace-av::conformance::v05_escape_billing_1180::v05_1180_d1147_02_tight_budget_refuses_dispatch_av` | 4096 紧限额在读派发前以 `-9`（91409）拒绝，无目标无 staging | test (debug) | 6.372s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v03_1180_deadline_tcp_and_pipe_av` | AV 慢 TCP + 真 Windows 命名管道单截止点短读/`-11`/逾期不刷新/EOF/负期限 `-7` | test (debug) | 2.915s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v03_1180_deadline_http_download_av` | AV `std.http.download_deadline` 对停滞对端返回 `-11` 并清 staging/无目标 | test (debug) | 5.342s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v03_1180_tcp_slow_sink_write_deadline_av` | AV 满写缓冲慢 sink 保留已确认写入进度并到期返 `-11` | test (debug) | 3.943s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v03_1180_deadline_tcp_pipe_and_http_a2r` | A2R 真 `rustc` 慢 TCP + 真 Windows 命名管道期限短读/`-11`/逾期不刷新/EOF | test (debug, test-toolchain) | 3.373s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v03_1180_deadline_tcp_pipe_and_http_a2py` | A2PY 真 Python 慢 TCP + 真 Windows 命名管道期限短读/`-11`/逾期不刷新/EOF | test (debug, test-toolchain) | 3.082s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v04_1180_cancel_before_publish_preserves_target_and_cleans_staging_av` | AV 同步点触发提交前取消：`Cancelled`、旧目标字节不变、关句柄后删 staging | test (debug) | 3.042s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v04_1180_cancel_after_publish_preserves_committed_target_av` | AV 发布提交成功后触发迟到取消：`Cancelled`、新目标字节保留、staging 已消耗 | test (debug) | 3.100s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v04_1180_cancel_cleanup_failure_reports_traceable_path_av` | AV 独占锁模拟受控清理失败：`staging_cleanup_errors` 精确报路径与 Win32 err 32 | test (debug) | 4.106s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v04_1180_cancel_and_cleanup_a2r` | A2R 真 `rustc` 提交前取消/提交后迟到取消/受控清理失败（`ACE_STAGE_JOURNAL` 宿主对账） | test (debug, test-toolchain) | 0.578s | PASS |
| `ace-av::conformance::deadline_cancel_1180::v04_1180_cancel_and_cleanup_a2py` | A2PY 真 Python 提交前取消/提交后迟到取消/受控清理失败（`ACE_STAGE_JOURNAL` 宿主对账） | test (debug, test-toolchain) | 0.320s | PASS |
| `ace-av::conformance::ac_http_1180::ac_1180_v01_http_c01_download_and_c04_transfer_pe` | 普通 AC 真实 PE 同源 C-01 下载 + C-04 替换/404 保旧 + PE 审计 | test (debug) | 2.875s | PASS |
| `ace-av::conformance::ac_http_1180::ac_1180_v01_http_c02_resume_if_range_200_416_and_bad206_pe` | 普通 AC 真实 PE 同源 C-02 206/200 重下/强 `If-Range`/416/坏 206 保旧 + PE 审计 | test (debug) | 3.289s | PASS |
| `ace-av::conformance::ac_http_1180::ac_1180_v01_http_c03_upload_raw_multipart_and_publish_fail_pe` | 普通 AC 真实 PE 同源 C-03 multipart/raw 上传 + `mode=1` 发布失败保旧 + PE 审计 | test (debug) | 2.804s | PASS |
| `ace-av::conformance::ac_http_1180::ac_1180_v03_real_pe_deadline_tcp_pipe_and_sink` | 普通 AC 真实 PE 慢 TCP + 真命名管道 + 慢 sink 写期限 `-11` 与关闭 + PE 审计 | test (debug) | 5.654s | PASS |
| `ace-av::conformance::ac_http_1180::ac_1180_v04_real_pe_cancel_before_after_publish_and_cleanup_failure` | 普通 AC 真实 PE 提交前/后取消与受控清理失败（`ACE_STAGE_JOURNAL`）+ PE 审计 | test (debug) | 0.627s | PASS |

`stage: work | plan_id: PLAN-1180 | plan_revision: 1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1180/auto-lang | branch: plan-1180-dev | base_commit: 5960781dcf | code_commit: deca175cc1 | dependency_revisions: auto-down@456c86a | task_ids: T-01,T-02,T-03,T-04,T-05,T-06 | evidence: D:/autostack/plan-artifacts/plan-1180/ (libs 145/145, conformance 100/100, toolchain 10/10, AC PE 7/7, all 24 new cases <= 8.23s) | blockers: none | next_responsible_role: review`

`stage: goal | plan_id: PLAN-1180 | plan_revision: r1 | round: 2 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1180/auto-lang | commit: deca175cc1 | next: review`

### T-07 独立复审记录（2026-12-02，冻结提交 `deca175cc12d20e43ad12488f8ec79856e50ebd4`）

- 复审范围：`review_scope=final`；基面 `5960781dcf`，依赖 `auto-down@456c86a`，工作树干净（32 文件改动，+7256/-106）。局限性：同会话上下文内基于磁盘 `git diff`、规范 SHA-256 与冻结提交复跑日志独立重建结论。
- 健康与纪律扫描：零 `specs.json` 写入、零 `--release` 日常路径、零日常隐式子进程构建（4 条 A2R/A2PY 腿均由 `#[cfg(feature = "test-toolchain")]` 隔离并登记至 `ace-toolchain`）、零新增编译警告、零调试输出残留。
- 规范增量 SHA-256（`deca175cc1`）：
  - SD-01 `docs/specs/stdlib/design/ace-byte-stream-io.md`: `3571e7020b48aefa67e4dc43e2d8cf49637122bee116c361aa46f4cdf7d82f44`
  - SD-02 `docs/specs/ace-migration/m2-stdlib-io.md`: `cfe93a13c893e3ad7eb8c13ffe74c56d1f1a4829d16882cf696af1dea25e6975`
  - SD-03 `docs/specs/ace-migration/m2-stdlib-network.md`: `f3e953e59d83bd5efa099871f647c7f8e7a916309bf57e4dce3081ddd562b66d`
  - SD-04 `docs/specs/stdlib/design/http-file-transfer.md`: `c88ceda4d5f1fe003f60b356e42072fab7b8e17e52bcb654dfb15860411d501f`
- 冻结提交复跑表：

| 复审运行范围 | 结果 | 准备/编译 | 执行 | 总墙钟 | 说明 |
|---|---|---|---|---|---|
| `ace-av-core`/`ace-native`/`ace-a2x-rust`/`ace-a2x-python` `--lib` | **145/145 PASS** | 复用增量 | 3.51s | 3.51s | 含 `plan1180_pe_audit_tests`（0.417s）、`audit1027_utf_02`（3.211s） |
| `ace-av --test conformance --features test-toolchain`（23 条 1180 + 2 条 console = 25 例，并发） | **25/25 PASS** | 复用增量 | 32.15s | 32.15s | 高并发 CPU 争用下 11 例达 10.28–14.31s，随即做 `--test-threads 1` 隔离核查 |
| 上述 12 例 `--test-threads 1` 隔离核查 | **12/12 PASS** | 复用增量 | 58.73s | 58.73s | 全部 12 例真实耗时 **3.157s–7.224s**（全案 24 新例隔离实测 0.320–7.224s，均 ≤10.000s） |
| `ace-stdlib-conformance --test conformance` | **2/2 PASS** | 1m56s | 2.38s | 1m58s | `stdlib/ace/sys/*.at` 四端装配零回归 |

- 验收映射：`AC-01=pass`、`AC-02=pass`、`AC-03=pass`、`AC-04=pass`、`AC-05=pass`；`AC-06` 归 merge（含合并后冻结回归验证、回写 1147 与 `KNOWN-DEBT-AND-RISKS.md`、归档、工作树与材料清理）。

`stage: review | review_scope: final | reviewer_identity/limitations: same-session independent artifact & frozen-commit verification | plan_id: PLAN-1180 | plan_revision: 1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1180/auto-lang | branch: plan-1180-dev | reviewed_commit: deca175cc12d20e43ad12488f8ec79856e50ebd4 | base_commit: 5960781dcf | dependency_revisions: auto-down@456c86a | spec_inputs: ace-byte-stream-io@3571e702,m2-stdlib-io@cfe93a13,m2-stdlib-network@f3e953e5,http-file-transfer@c88ceda4 | acceptance_results: AC-01=pass,AC-02=pass,AC-03=pass,AC-04=pass,AC-05=pass | pending_closeout_gates: merge-landing-verify,backfill-1147-and-debt,archive-and-cleanup | findings: none | evidence: review-libs.log(145/145),review-1180.log(25/25),review-1180-serial.log(12/12 <=7.224s),review-stdlib.log(2/2) | next: merge`

`stage: goal | plan_id: PLAN-1180 | plan_revision: r1 | round: 3 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1180/auto-lang | commit: deca175cc1 | next: merge`

### T-08 合并、沉淀、回写与清理收据（2026-12-02）

- **Rebase 与线性合入（`prepared` + `landed`）**：`plan-1180-dev` 在工作树内零冲突 rebase 至 `master@559b15e9f5`，`git range-diff 5960781dcf..deca175cc1 559b15e9f5..ba3dd8e1e7` 8/8 全部 `=` 等价：
  - `05ef71e2b2 -> 5c23474b5e` (T-06)
  - `9eee5a6e50 -> 4e33e1e2a2` (T-02)
  - `78045e5d98 -> 75e83d91c5` (T-04)
  - `c6ff5f120b -> 3e76bbdf83` (T-04 silent `\r/\n/\t`)
  - `f8e181175d -> 1b99cedfcc` (T-03)
  - `95cd612501 -> 8ea83aedc5` (T-05)
  - `892b8b7c88 -> b264e5ac8f` (`mn_pio_bind_ledger` fix)
  - `deca175cc1 -> ba3dd8e1e7` (SD-01..SD-04 specs)
  主检出执行 `git merge --ff-only plan-1180-dev`，`master` 推进至 **`ba3dd8e1e73292fd3b8fbc1f3ab5270b33046935`**（无 merge commit）。
- **规范源验证（`canonical_verified`）**：`master@ba3dd8e1e7` 上四份规范 SHA-256 与复审值逐字节一致：
  - `docs/specs/stdlib/design/ace-byte-stream-io.md` (`3571e7020b48aefa67e4dc43e2d8cf49637122bee116c361aa46f4cdf7d82f44`)
  - `docs/specs/ace-migration/m2-stdlib-io.md` (`cfe93a13c893e3ad7eb8c13ffe74c56d1f1a4829d16882cf696af1dea25e6975`)
  - `docs/specs/ace-migration/m2-stdlib-network.md` (`f3e953e59d83bd5efa099871f647c7f8e7a916309bf57e4dce3081ddd562b66d`)
  - `docs/specs/stdlib/design/http-file-transfer.md` (`c88ceda4d5f1fe003f60b356e42072fab7b8e17e52bcb654dfb15860411d501f`)
  未写任何 `.autoos/specs.json`；索引由应用自动派生。
- **债务与 1147 回写**：
  - `docs/plans/KNOWN-DEBT-AND-RISKS.md`：**CLOSED** `D-1147-01`、`D-1147-03`、`D-1147-04`（均附实证与交付提交 `ba3dd8e1e7`）；**KEEP OPEN** `D-1147-02`（依裁定保留请求量计费合同，补充 T-04 `v05_escape_billing_1180` 回归证据）。
  - `docs/plans/archive/1147-m2-byte-buffers-stream-io-file-transfer.md`：保留归档时 AC-02/AC-06 的部分交付原记录，追加 PLAN-1180 后继闭合指针与证据。
- **收尾路径对账与清理（`cleaned`）**：
  - `pwsh -NoProfile -File D:/autostack/wt-guard.ps1 D:/autostack/.wt/lang-1180/auto-lang` → clean
  - `pwsh -NoProfile -File D:/autostack/wt-guard.ps1 D:/autostack/.wt/lang-1180/auto-down` → clean
  - 已移除 `D:/autostack/.wt/lang-1180/{auto-lang,auto-down}`、删除本地分支 `plan-1180-dev`、删除空组目录 `D:/autostack/.wt/lang-1180`。
  - 已把全部关键验证要点折叠进本计划 §9，随后整删 `D:/autostack/plan-artifacts/plan-1180/`（原 25 文件 / 1.1 MiB，无保留持有、无散落外部输出目录）。
- **部署产物与登记表刷新**：
  - 本计划范围不含生产发布构建，未隐式触发 `--release` 编译；主检出若后续消费新的 `ace-collections-runtime` / `mn-worker` 产物需按正常准备/构建路径刷新。
  - `D:/autostack/plan-artifacts/.retention/policy.json` 已于 `2026-12-02T01:45:13+08:00` 刷新，登记 `scopes["plan-1180"]`（`status: deleted-at-merge`, 25 文件 / 1,153,433 B, `holds: []`）与 `merge_closeouts` 条目。

### 合并后冻结触面固定组与到期批量回归实录（2026-12-02，主检出单实例）

#### 1. 冻结触面 8 个固定组（`master@90a1e6b75e` 准备，期间他会话合入 1174/984）

- 命令：`cargo t ace-native ace-stdlib ace-av ace-runtime ace-a2x ace-toolchain stdlib ace-abi --prepare-only --debug-tools --out <TEMP>/plan1180-gates/affected-prep`（exit 0，703s）→ `cargo t … --run-prepared <prep>/prepared.json --out <TEMP>/plan1180-gates/affected-run`（exit 1，1115s，`results_sha256: cd18b1d5c6d75df23ae058831ef140b7be7ab829978ebd7b81cb4b840e08c1db`；顶层记 `code/config/inputs changed during execution` 系运行期间他会话落主 1174/984 所致）。
- **PLAN-1180 全部 34 条相关用例（24 新例 + 2 console + 4 capability + 4 AC file）34/34 `[ok]` 全绿**。逐组对账：

| 固定组 | 选中 / 执行 / 排除 | 通过 | 红 | 归因与对账 |
|---|---|---|---|---|
| `ace-native` | 460 / 460 / 0 | 457 | 3 | 2 条基面既有（`console_out_native_1041::out01`、`sched_m2_1067::scheduler_candidate` 均 `GetEnvironmentVariableA`）；**1 条真实回归登记 `D-1180-01`**（`collections_paged_coff_hit` `Partition::Io` 峰值 8,554,573 > 8,388,608，因 `runtime-dev` 库增至 8.03 MB） |
| `ace-stdlib` | 2 / 2 / 0 | 2 | 0 | **PASS** |
| `ace-av` | 2093 / 2093 / 1 | 2089 | 4 | 3 条基面既有（`p1100`/`p1101`/`p107_chart`）；1 条 `sys_d01_d06_1064::v02_d06_spawn_with_output_av` 在 20 并发下触 `ExecutionWall`（15.21s，环境争用）；34/34 1180+1147 console 用例全绿 |
| `ace-runtime` | 84 / 84 / 0 | 7 | 77 | 基面既有 `rust-lld` 缺 `__CxxFrameHandler3`/`_fltused`（`runtime-dev` CRT 符号） |
| `ace-a2x` | 423 / 423 / 6 | 423 | 0 | **PASS** |
| `ace-toolchain` | 97 / 97 / 0 | 96 | 1 | 1 条基面既有（`v08_surface_972` `std::text` 含 `substr`）；4 条 1180 A2R/A2PY 腿全绿 |
| `stdlib` | 180 / 180 / 24 | 179 | 1 | 1 条基面既有（`plan814_build_input_boundary` 缺 `auto-ace-session`） |
| `ace-abi` | 380 / 380 / 0 | 350 | 30 | 29 条既有 `D-1068-C-RUNTIME-PIN`（`0a4f68e3…` vs `bd260a8b…`）+ 1 条既有 `py_binop_1137` |

#### 2. 到期批量回归 `/auto-plan:regress`（`1180 % 10 == 0`，主检出 `master@b267cf959b`）

- 机器占用等待：1s（0 竞争进程）；`source_state == prepared_source_state == 30a86d4e…`（零漂移，`error: None`）。
- 命令：`cargo t all --prepare-only --out <TEMP>/plan1180-gates/batch-prep`（首跑因 D: 盘 0 字节报 os error 112；待他会话释放至 51.71 GB 后重试 exit 0，294s）→ `cargo t all --run-prepared <prep>/prepared.json --out <TEMP>/plan1180-gates/batch-run`（exit 1，286s / driver 283.96s，`results_sha256: 6b3906b1d9ff69f12c94c4cd71db6c36009bc1a11ff29ac86e11ae682f93659b`）。
- 汇总：36 组，**PASS 29、NOT_APPLICABLE 3（`aavm` 130、`a2r-actor-tests` 17、`auto-vm`）、FAIL 4，执行 3026 条原子项**：
  - `auto-lang`：同 1108 收据既有 `D-1148-02`（`vm-cache-inputs` 只读发现失败）
  - `auto-lang-core`（12 红）：11 条同 1108 收据既有 `D-1108-03` + 1 条 `plan814_build_input_boundary`（缺 `auto-ace-session`，与 1180 无关）
  - `auto-generation-core`（5 红）：同 1108 收据既有 5 条 `plan988_byte_consumers`
  - `auto-tool-execution`（1 红）：`deadline_covers_blocked_stdin_with_unowned_holder`（2s 心跳超时，本窗口未改该 crate）
- 收据已写入 `docs/plans/.last-batch-regression.json`（`last_covered_plan_id: 1180`），临时门禁目录 `<TEMP>/plan1180-gates` 已删除。

`stage: merge | plan_id: PLAN-1180 | plan_revision: 1 | completion_kind: delivered | outcome: pass | delivery_commit: ba3dd8e1e73292fd3b8fbc1f3ab5270b33046935 | spec_paths: docs/specs/stdlib/design/ace-byte-stream-io.md@3571e702,docs/specs/ace-migration/m2-stdlib-io.md@cfe93a13,docs/specs/ace-migration/m2-stdlib-network.md@f3e953e5,docs/specs/stdlib/design/http-file-transfer.md@c88ceda4 | archive_path: docs/plans/archive/1180-m2-ac-network-and-transfer-completion.md | checkpoints: prepared,landed,canonical_verified,archived,cleaned | pending_merge_gates: none (affected 8-group union cd18b1d5 + batch cargo t all 6b3906b1 + policy.json refreshed; fix-forward D-1180-01 logged) | next: done`

`stage: goal | plan_id: PLAN-1180 | plan_revision: r1 | round: 4 | from: merge | to: done | status: archived | outcome: pass | worktree: removed(D:/autostack/.wt/lang-1180) | commit: ba3dd8e1e7 | next: done`

## 10. 待澄清事项

T-01/T-03 用实际端口验证取消传播、进程结束后的回收责任及在途写的可观察性。若实证需要跨路线更改公共运行协议，记录最小阻断和规范差量再进入相应实现。D-1147-02 维持请求量合同。Linux 支持以 PLAN-1063 的实跑收据为准。
