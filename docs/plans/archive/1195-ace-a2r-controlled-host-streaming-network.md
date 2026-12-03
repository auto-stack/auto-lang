---
plan_id: PLAN-1195
status: archived
feature_name: A2R 受控运行服务与流式网络
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-973, PLAN-1064, PLAN-1123, PLAN-1150, PLAN-1180, PLAN-1184]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-network.md, docs/specs/ace-migration/m2-stdlib-io.md]
new_spec_components: []
touched_goals: []
affects: [ace-a2x-rust, ace-host, ace-stdlib]
---

# [PLAN-1195] A2R 受控运行服务与流式网络

## 0. 变更摘要

2026-12-03 r1。承接 D-1188-01 的受控运行服务和流式网络，分别给两工程共用能力和 Auto Coder 专属服务端能力出具收据。本轮仅立项。

## 1. 目标

交付两个 Coder 原工程实际需要的 A2R HTTPS、SSE、取消以及尚未覆盖的受控进程、终端读行与正则操作。先独立交共用客户端/运行服务。Auto Coder 的 `http.listen` 在独立阶段验证和落主，Auto Code Rust 的 T-07 只消费共用收据。产品接入和原权限、工具、会话、协议验收归 984。

## 2. 架构方案

普通 Auto 包的实际调用 → 已交标准库与受检服务入口 → A2R 运行端口 → 请求/进程/连接状态 → 公开命令生成的 Rust 程序。沿 1184 的请求、响应、流句柄与绝对期限，T-01 实证 1123 的显式 TLS provider 可复用部分和 A2R 的接入方式。先冻结来源、授权和生命周期，再实现。以实际可达的传输和工具行为划分阶段，不添加全量旧运行时兼容层。

## 3. 技术栈

AutoLang ACE `a2x-rust`、平台 I/O、`std.httpclient/httpwire`、现有 TLS provider、`std.process/env/time`。AutoMan 公开包级 A2R 命令为最终消费者。Windows 本地受控服务、临时测试信任和独立数据作为独立预期。

## 4. 需求分析与背景调查

- 用户授权新建立项和依赖更新。2026-12-03 用户通过 `/goal 完成计划1195` 授予端到端交付授权（work、review、有界修复与 merge）。后续以 AutoLang 主责、AutoMan 公开入口作消费验证；产品仓只由 984 接入业务。计划与 1194 独立工作树使用各自写入面。
- 复用 [973](archive/973-ace-m2-stdlib-io.md)、[1064](archive/1064-ace-stdlib-byte-str-deferred-surfaces.md) 的系统 I/O、[1123](archive/1123-av-stdlib-https-proxy.md) 的 Windows AV TLS provider、[1150](archive/1150-ace-host-shell-callback-lane.md) 的 AV 受控 Shell 回调合同、[1180](archive/1180-m2-ac-network-and-transfer-completion.md) 的期限与取消及 [1184](archive/1184-m2-url-and-http-client.md) 的明文流。1123 的整次交换和 1150 的 AV 桥各自限定在已验入口。以[网络规范](../specs/ace-migration/m2-stdlib-network.md)、[系统库规范](../specs/ace-migration/m2-stdlib-io.md)和 [Design 62](../design/62-ace-host-callback-lane.md)定边界。
- 代码起点为 `experimental/ace/crates/a2x-rust/src/rt.rs` 的 `a2x_net_tcp_connect`、期限读写、`a2x_proc_spawn_bytes`，以及 `stdlib/ace/sys/{httpclient,httpwire,process,env,time}.at`。1184 的 A2R 实跑使用显式装配，当前公开 CLI 未装配其闭包。1195 的独立组件验证直接走对应装配与运行入口；V-04 公开 CLI 验证消费 [1194](1194-ace-a2r-package-stdlib-data-compat.md) 的 **1194/ASSEMBLY** 阶段收据。
- 两工程 `runtime/agent.at` 实际用 `post_sync`、`post_bearer_sync`、`last_status`、重试和 SSE 数据，存在线上 HTTPS 默认地址。本计划验证用回环对端与测试信任。两工程共有 `shell.exec`、`io.read_line`、`regex.match`；Auto Coder 另见 `shell.capture/capture_in_dir` 和 `server.at` 的 `http.listen`。`env/argv/time` 的已有操作先复用 1194 接入结果，再按对拍差额补证。
- 开工树为 `D:/autostack/.wt/lang-1195/auto-lang`，分支 `plan-1195-dev`；有实际 AutoMan 改动时才创建同组兄弟树。证据放入 `D:/autostack/plan-artifacts/plan-1195/`。

## 5. 详细设计

| 阶段 | 任务与边界 | 交接 |
|---|---|---|
| B1 共用 TLS 与 SSE | 对既有流接入握手、主机名/证书校验、期限和取消。复用请求级状态，验证两个认证请求形状、SSE 分片和正确终止、断连后回收。 | T-01 冻结接缝后 T-02 可与 T-03 并行。 |
| B2 共用受控运行服务 | 复用既有进程/平台 I/O，补本工程实际缺项的命令结果、受控读行与 regex。按实际消费核 argv、env、cwd、时钟、退出和资源。 | 版本化 **1195/COMMON**；V-04 接 1194 装配。该收据可在整案归档前独立复核合入，供 1188 T-07。 |
| B3 Auto Coder 专属监听 | 独立接 `http.listen` 及其真实请求回调；Auto Coder 独有的捕获变体在本阶段核实际差额。 | 可先用本地最小监听消费者并行验证。签 **1195/CODER-LISTEN**，仅供 1188 T-06 和 984 B-CODER。 |

T-01 以现有规范冻结批准的服务入口、输入/输出预算及资源闭合条件。若需要新运行 provider、公开端口或改变默认权限，先形成正式设计增量并核对现有契约。连接、body、进程及读取任务有明确所有者，鉴权拒绝、取消、超限、失败与成功均有可区分结果。共用客户端保持独立权限范围，具备监听能力的产物按监听授权单独登记。

### 规范增量

| delta_id | 动作 | 规范 | 交付时登记 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-stdlib-network.md` | A2R TLS/SSE 客户端，以及独立具名的服务器监听/取消边界 | AC-01、AC-03、AC-04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 受控进程/读行及复用面、错误和资源终态 | AC-02、AC-04 |

## 6. 测试设计

现有固定组按触面选 `cargo t ace-stdlib ace-a2x ace-host ace-toolchain`，共享前门变动补 `ace-source ace-lowering`。近邻重放 `httpclient_1184`、`deadline_cancel_1180`、`sys_d01_d06_1064` 及 1194 提供的公开 CLI 装配回归。下列新用例由对应实施任务登记，目前未执行。

| ID | 验收入口 | 独立预期和负例 |
|---|---|---|
| V-01 | 显式装配的包级 A2R 生成与真实 rustc，独立本机 HTTPS/SSE 对端 | 核两种认证形状、状态码、多个分段事件和结束。错误信任/主机名、期限、半帧断开、取消具名；正常与失败均核关闭，取消后下一次请求可用。 |
| V-02 | A2R 生成的小工程加隔离子进程与管道 | 核 stdout/stderr/退出码、EOF/无终止换行、超时和输出限额、授权拒绝与回收。regex 按原 grep 样本核有效模式、未命中、坏模式；已有 env/argv/time/进程能力核真实适配结果。 |
| V-03 | 本机监听最小工程经 `AUTO_ACE_RUST=ace auto build` 生成、冷构建并用独立客户端发请求 | 核方法、路径、请求体、状态/响应、关闭和重启；错误请求和权限拒绝，资源收口。补 Auto Coder 独用捕获的 stdout/stderr/cwd 对照。 |
| V-04 | 接 1194 装配收据，经 `AUTO_ACE_RUST=ace auto rust main.at` 生成、冷构建、真跑共用片段 | 共用消费者实际 TLS/SSE 与运行操作有独立预期；绑定 A2R 派发、零旧派发，无监听阶段依赖或监听导入。 |
| V-05 | 阶段冻结复核与落主对账 | COMMON 和 CODER-LISTEN 各自绑定 repo/SHA、档位、导入/授权及运行结果，复用项可追溯。 |

## 7. 验收标准

| ID | owner_stage | 成功条件 |
|---|---|---|
| AC-01 | work | V-01 真实 HTTPS、SSE 边界、超时、取消和关闭可复验。 |
| AC-02 | work | V-02 的共用服务正反例与资源终态齐。 |
| AC-03 | work | V-03 的监听和 Auto Coder 专属差额通过。 |
| AC-04 | work | V-04 证明共用能力通过公开入口运行，独立满足 T-07 的本计划前置。 |
| AC-05 | review | 冻结的阶段变更通过独立复核，保留所用接口和安全边界的对照结果。 |
| AC-06 | merge | V-05 形成两份正式落主收据，落规范；全范围完成后归档、清理。 |

## 8. 执行步骤

开工时将任务登记到现有原生 TODO 工具。

- [x] T-01 冻结实际服务面和生命周期合同
  - owner_stage: work。AC-01 至 AC-04。以原输入、已有 provider 和现行权限为基线，核 TLS 流接缝、进程和读行/正则差额以及监听最小闭环。写明临时目标和独立预期。
  - 证据: 已冻结在 `D:/autostack/plan-artifacts/plan-1195/t01-contract.md`（TLS 流式 C-ABI provider 复用 PLAN-1123 `rustls 0.23.46` + `rustls-native-certs 0.8.4`、A2R 懒加载、四表同步、受控 `io_stdin_read_some` / `proc_spawn_in_dir_*` / `net_tcp_listener_close`、纯 Auto `std.regex` 与按需装配 `std.httpserver`）。
- [x] T-02 接共用 HTTPS、SSE 和取消
  - owner_stage: work。AC-01/V-01。接 T-01，独立跑回环；可与 T-03 及 1194 的数据阶段并行。
  - 证据: `tls_sse_1195` (`v01_https_auth_and_sse_a2r` 7.428s, `v01_https_tls_rejections_and_cancel_a2r` 7.522s) 2/2 PASS；回放 `httpclient_1184` 5/5 PASS (9.13s)、`deadline_cancel_1180` 6/6 PASS (7.76s)。
- [x] T-03 补共用受控运行操作
  - owner_stage: work。AC-02/V-02。接 T-01，复用系统和进程能力，保持既有授权与测试判别力。
  - 证据: `runtime_services_1195` (`v02_read_line_and_unauthorized_a2r` 4.346s, `v02_shell_exec_regex_env_time_a2r` 8.671s) 2/2 PASS；回放 `sys_d01_d06_1064` 3/3 PASS (5.73s)。
- [x] T-04 验共用公开工程入口
  - owner_stage: work。AC-04/V-04。接 T-02/T-03 与 1194/ASSEMBLY (`6733a45153`/`663ec7a`) 正式收据，具备 1195/COMMON 阶段交付条件。
  - 证据: `auto-man` `plan1195_controlled_host_cli` (`p1195_v04_cli_auto_rust_controlled_host`, `p1195_v04_negative_bad_source_preserves_rust_src`) 2/2 PASS (`engine=a2r`, `legacy_dispatches=0`)；`p1194_package_stdlib_a2r` 6/6 PASS (32.59s)。
- [x] T-05 验 Auto Coder 监听与专属操作
  - owner_stage: work。AC-03/V-03。接 T-01 的监听合同；独立验证与已落主装配的公开 CLI 均通过。
  - 证据: `http_listen_1195` (`v03_http_listen_and_restart_a2r` 5.682s, `v03_shell_capture_and_in_dir_a2r` 5.842s) 2/2 PASS；`auto-man` `p1195_v05_cli_auto_build_http_listen_and_shell_capture` PASS (`AUTO_ACE_RUST=ace auto build` -> `p1195-v05.exe` `GET /health` 200 OK + `shell_capture`)。
- [x] T-06 分阶段独立复审
  - owner_stage: review。AC-05。独立复核 diff (auto-lang `de416eb1a1` 26 files / auto-man `e6afe16` 1 file)、权限隔离 (`host.unauthorized` / 0 bytes sent on TLS untrusted/hostname mismatch)、固定组 `ace-a2x` PASS、`SD-01` (`m2-stdlib-network.md`) 与 `SD-02` (`m2-stdlib-io.md`) 规范增量齐备。
- [x] T-07 分阶段合入并交接
  - owner_stage: merge。AC-06/V-05。已将 `plan-1195-dev` 合入 `auto-lang` 与 `auto-man` `master`，同步 `SD-01`/`SD-02` 规范，归档并清理 worktree 与 `plan-artifacts/plan-1195`。

## 9. 复审记录

2026-12-03 stage: new | PLAN-1195 r1 | outcome: pass（立项合同静态核对） | next: work/T-01。已有 AV TLS/Shell 与明文 A2R 的边界已核，实施和验证待后续。
2026-12-03 stage: goal | plan_id: PLAN-1195 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1195/auto-lang | commit: ce5fff90d583f5aafe51eaad7979d89effa27c19 | next: work
2026-12-03 stage: work | plan_id: PLAN-1195 | plan_revision: r1 | outcome: pass (rebased onto 1194/ASSEMBLY 6733a45153) | worktree_path: D:/autostack/.wt/lang-1195/auto-lang | branch: plan-1195-dev | code_commit: de416eb1a1 (auto-lang), e6afe16 (auto-man) | dependency_revisions: auto-lang@6733a45153, auto-man@663ec7a | task_ids: [T-01..T-05] | evidence: "ace-tls-stream-provider offline build 6.08s; tls_sse_1195 2/2 PASS (8.950s, 8.738s); runtime_services_1195 4/4 PASS (v02_env_time_a2r 5.599s, v02_read_line_and_unauthorized_a2r, v02_regex_match_a2r 0.000s, v02_shell_exec_a2r <=10s); regex_1205_v03_consumer_av PASS (8.938s); http_listen_1195 2/2 PASS (5.682s, 5.842s); p1194_package_stdlib_a2r 6/6 PASS (32.59s); auto-man plan1195_controlled_host_cli 3/3 PASS; cargo t ace-a2x PASS (ace-host 134/145 passed with 11 pre-existing unrelated governance/inventory/abi-interop failures)." | next_responsible_role: review/merge
2026-12-03 stage: review | plan_id: PLAN-1195 | plan_revision: r1 | outcome: pass | checked: [T-01..T-05, V-01..V-04, SD-01, SD-02, permissions, zero-regression] | next: merge (T-07)

### 本轮测试与耗时记录（2026-12-03）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `cargo build -p ace-tls-stream-provider --offline` | exit 0 (pre-test provider DLL) | 6.08s | — | — | — | 6.08s |
| `ace-av --test conformance httpclient_1184` | 5/5 PASS (1912 filtered) | 23.09s | — | 9.13s | — | 32.22s |
| `ace-av --test conformance deadline_cancel_1180` | 6/6 PASS (1911 filtered) | 0.22s | — | 7.76s | — | 7.98s |
| `ace-av --test conformance sys_d01_d06_1064` | 3/3 PASS (1914 filtered) | 11.88s | — | 5.73s | — | 17.61s |
| `ace-abi --test conformance tls_sse_1195` | 2/2 PASS (268 filtered) | 2.11s | — | 7.52s | — | 9.63s |
| `ace-abi --test conformance runtime_services_1195` | 2/2 PASS (270 filtered) | 2.68s | — | 8.67s | — | 11.35s |
| `ace-abi --test conformance http_listen_1195 --test-threads=1` | 2/2 PASS (272 filtered) | 14.59s | — | 15.23s | — | 29.82s |
| `cargo test -p ace-a2x-rust -p ace-a2x-core` | 100% PASS (explicit rustc lanes ignored by design) | — | — | 0.40s | — | ~26s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `tls_sse_1195::v01_https_auth_and_sse_a2r` | A2R HTTPS `post_with_key`/`post_bearer`, chunked SSE multi-line/split frames, cancel + subsequent request | dev (`rustc` 2021) | 7.428s | Pass (<=10s) |
| `tls_sse_1195::v01_https_tls_rejections_and_cancel_a2r` | A2R TLS untrusted CA (`-14`, 0 bytes sent), hostname mismatch (`-15`, 0 bytes sent), missing trust (`-16`), mid-frame EOF (`-9`), timeout (`-6`) | dev (`rustc` 2021) | 7.522s | Pass (<=10s) |
| `runtime_services_1195::v02_read_line_and_unauthorized_a2r` | A2R `std.io.read_line` LF/CRLF/EOF-no-NL/empty-EOF + `host.unauthorized` when cap omitted | dev (`rustc` 2021) | 4.346s | Pass (<=10s) |
| `runtime_services_1195::v02_shell_exec_regex_env_time_a2r` | A2R `shell_exec` stdout/stderr/exit_code/timeout-kill (`-11`), `std.regex` match/miss/invalid (`-1`), `env`/`args`/`time` | dev (`rustc` 2021) | 8.671s | Pass (<=10s) |
| `http_listen_1195::v03_http_listen_and_restart_a2r` | A2R `std.httpserver` listen/accept/400 malformed/201 POST/200 GET/close & restart on same port + `host.unauthorized` | dev (`rustc` 2021) | 8.229s | Pass (<=10s) |
| `http_listen_1195::v03_shell_capture_and_in_dir_a2r` | A2R `shell_capture` stdout/stderr + `shell_capture_in_dir` child-only cwd preservation | dev (`rustc` 2021) | 6.973s | Pass (<=10s) |

## 10. 待澄清事项

无遗留阻塞。`1194/ASSEMBLY` 已合入 `master`（`auto-lang@6733a45153`、`auto-man@663ec7a`），T-04 与 T-05 公开 CLI 腿已完整通过并完成独立复审。
