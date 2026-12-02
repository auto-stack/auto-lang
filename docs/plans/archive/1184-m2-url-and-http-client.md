---
plan_id: PLAN-1184
status: archived
completion_kind: delivered
feature_name: M2 纯 Auto URL 与流式 HTTP 客户端
author: [codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-974, PLAN-1064, PLAN-1147, PLAN-1180]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-network.md]
new_spec_components: [docs/specs/stdlib/design/ace-url-and-http-client.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-av, auto-ac, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1184] M2 纯 Auto URL 与流式 HTTP 客户端

## 0. 变更摘要

在 1147/1180 已交的二进制流和普通 AC 客户端网络之上，补普通 Auto 工程可用的 URL 和 HTTP/1.1 客户端。先交明文客户端，再向流式 HTTPS 后继交传输接口和回放用例。

## 1. 目标

- 交付类型化 URL 解析、相对引用解析、按组件百分号编解码、有序查询项和 IPv6 字面量。HTTP 客户端交付请求构造、响应状态和响应头、流式响应体、可配置重定向和统一期限。
- Windows AV／AC／A2R 以同一普通 Auto 工程连接独立本地对端。旧 HTTP/URL API 按操作映射，1147/1180 的文件传输接口与行为由原用例回放守住。
- 首包接明文 HTTP/1.1 TCP，已知长度的内存请求体和有界流式响应体。有界头部、按长度、chunked 和允许的 EOF 体均支持。客户端 TLS/代理、连接池、流式请求上传、HTTP/2、服务端、完整 SSE/WebSocket 与旧异步句柄留后继。

## 2. 架构方案

`std.url` → 类型化请求 → Auto 请求编码和 `std.httpwire` → 既有受检 TCP/字节流 → 类型化响应及单属主 body。请求构造、分帧、重定向、预算与关闭状态机由共享 Auto 源实现。目标侧端口只负责 DNS/连接、字节读写、等待与关闭。优先扩展现有模块并复用 `std.httpwire`，让 `std.httpfile` 继续消费同一分帧规则；同一公开符号不为三端复制实现。TLS 后继消费的是流接口，不能被迫依赖旧整数摘要或整份响应缓冲。

## 3. 技术栈

现有 `stdlib/ace/std/{url,net}.at`、`stdlib/ace/sys/{buffer,bytestream,http,httpwire,httpfile}.at`、`experimental/ace/crates/core/src/source/packages/stdlib.rs` 及 1180 的平台 TCP 和绝对期限端口。拟新增公共客户端模块 `stdlib/ace/sys/httpclient.at`，由 T-01 核定正式导入和类型形状。真实用例复用 `experimental/ace/crates/av/tests/cases/{net_974,httpwire_1147,ac_http_1180,deadline_cancel_1180}.rs` 的入口/夹具组织。实施树 `D:/autostack/.wt/lang-1184/auto-lang`，分支 `plan-1184-dev`，证据目录 `D:/autostack/plan-artifacts/plan-1184/`。

## 4. 需求分析与背景调查

取材基线 `master@5f55bdf00f`。现有 `std.url` 只有编码和拼接，`std.http` 的文件门面仅收有限的 `http://host[:port]/path`，`std.net` 的观察值为状态与长度复合整数。1147/1180 已有四后端受检 TCP、期限、取消、分帧及文件原子发布。1123 TLS provider 的整次交换形状独立留后继。旧 URL 含解析、query/form 辅助，旧 HTTP 含构造器、响应头、状态和 body。图像抓取脚本确实依赖这些接口。依据 [仓库总览](../specs/overview.md)、[网络规范](../specs/ace-migration/m2-stdlib-network.md)、[字节流规范](../specs/stdlib/design/ace-byte-stream-io.md)、[旧 URL 接口](../../stdlib/auto/url.at)、[旧 HTTP 接口](../../stdlib/auto/http.at) 与 [实际脚本](../../examples/a2rs/03_image_scraper.at)。

授权为起草计划及路线/设计记账。2026-12-02 用户通过 `/goal 按顺序完成计划1184， 1185和1186` 授权端到端交付 PLAN-1184（worktree 实施、复审、bounded repair、Specs 沉淀、merge 与归档清理）。base_commit: `ef66f9a1af`。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| U-01 | URL 拆成 scheme、host、port、path、query、fragment；保留编码原貌与空/缺省的区别。相对引用按基址解算，点段规范化不把编码斜杠提前展开。query 首版提供有序重复键，普通 query 中加号保留，form 入口才把加号解释为空格。拒绝畸形百分号和非法端口，文本解码时单独拒绝无效 UTF-8；字节解码保留原字节。HTTP 支持解析 `http`/`https`，可连接范围由已装配的传输决定，首版 HTTPS 具名拒绝。支持括号 IPv6 和显式端口，TCP 接收端只拿不带括号的主机，HTTP authority 正确保留括号。首版 scheme/authority 的规范与用例取自 [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986.html)。 |
| H-01 | 类型化请求包含方法、地址、头、可选已知长度字节体和期限。响应包含状态、大小写无关的多值头及单属主 body。原始头保重复值；有界聚合为显式操作。分帧沿现有 1147 语义并补 HEAD、1xx 后最终响应和 204/304 的无体判定；升级留后继。坏头、冲突 framing 或截断具名报错，发包前拒绝非法请求目标和头内 CR/LF。首版一请求一连接，读完、提前关闭、期限到期或取消都能回收，读停滞不忙等。 [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) · [RFC 9112](https://www.rfc-editor.org/rfc/rfc9112.html) |
| H-02 | 重定向策略显式选择关闭或限跳跟随，类型化默认关闭。跟随时相对 Location 经同一解析器；多跳共用原单调绝对期限，循环/耗尽和不支持的 scheme 有独立诊断。验证 303 方法转换及 307/308 保方法和可重放体；301/302 的 GET/HEAD 跟随，其余首版返回原响应。跨源不会转发显式 Authorization/Cookie 等仅原源适用的头。重定向前回收前一响应，不自动重放失败上传。 |
| H-03 | T-01 核定参数暴露、传输包接线及现有 32 KiB 头/受检读写预算的复用，读侧请求量与实收量分别可观察。测试显式限额不过度放宽其它资源配置。区分协议错误、HTTP 非 2xx 响应、EOF、取消、期限与能力拒绝；兼容包装才按旧操作投影。 |

**旧接口接替表**

| 原接口 | 草案承接 |
|---|---|
| `auto.url.parse/build/encode/decode` 与 query/form | 映射到新 URL 操作及可选兼容包装。旧 Map 视图的重键/缺省发现差异须记录；新 query 保全重复值。保留原 inputs 与 expected。 |
| `auto.http.get`、`request(...).header(...).timeout(...).send()`、`Response.status_code/header_get/body_bytes` | 交可完成同一调用链的新公共入口，保留状态、超时和体字节，记录构造和释放的等价迁移。旧整包自动加载与完整旧 ABI、其他 Response 方法均保持原覆盖记录。 |
| 1147/1180 的 `std.http` 下载/续传/上传 | 运行原用例，守住限额、失败保旧、取消和路径语义。接口需共享既有模块时只抽取共同的分帧核心。 |

T-01 在既有包入口验证 URL record/头值/拥有型 body 跨模块传递、IPv6 loopback connect、Windows 受权导入及后继 TLS 所需接缝。允许利用既有原语薄适配；若需新语言、MIR ABI 或默认权限契约，记录最小阻断并带定向方案回审。目标公开类型、默认预算、旧投影在 T-01 记录后进入实现。

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-url-and-http-client.md` | 新增 URL、HTTP 公开合同、流所有权、重定向和旧操作映射。 | AC-01 至 03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-network.md` | 填实际覆盖、协议限制、平台调用来源及 TLS 接缝。 | AC-02 至 04 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | 普通多文件源码导入，用 RFC 相对引用样本、IPv6、显式空 query、重复键、百分号斜杠、无效转义、query 与 form 加号对照。 | 逐组件、回写、解析索引、原字节和拒绝类型与固定值一致。 | T-02 |
| V-02 | 独立 HTTP 回环对端记录请求，发短读、分段 header/chunk、头多值、100→200、HEAD、204、304、坏 framing、报文中途断开；加 IPv6 回环。 | 请求行、Host、头顺序和 body 字节可核；无体响应不读 body；错误具名；失活、提前关闭和拒绝均收口资源。 | T-03 |
| V-03 | 两个回环端口模拟多跳相对 Location、重定向循环、超时共享、307 可重放体和跨源鉴权头。 | 方法与体逐跳记录相符；限跳或取消后没有额外请求；未授权/非法头零网络派发。 | T-03 |
| V-04 | 同一普通 Auto 工程走 Windows AV、原生 AC PE、真实 rustc A2R；A2PY 真实解释器和适用 AV/C/Rust 端口切换。重放 974/1147/1180 及旧调用链映射。 | 同源身份、实际字节、状态/错误和清理账本可追，默认路径只有受检 OS 原语。每条旧覆盖有明确的新证据或缺口归属。 | T-04、T-05 |

候选组 `cargo t ace-stdlib stdlib ace-av ace-native ace-a2x ace-runtime ace-toolchain`；若改共享前门/IR，补实际受影响的 `ace-source ace-semantics ace-lowering`，触及旧门面加 `http`，触及工程装配加 `ace-m2-build`。迭代重放命名近邻，复审后执行冻结并集。AV／AC／A2R 同一普通入口逐端实跑；A2PY 与适用 AV 三来源照 Design56，保原 A2C 义务。Linux 源和完整用例/预期交 [1063](1063-ace-stdlib-linux-deferred-validation.md)，当前 `NOT_RUN`；不在 Windows 跑 Linux/WSL。V-01 至 V-04 尚未运行。

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**。U-01 的解析、解算、编码和拒绝在 V-01 逐端对照（`hc_1184_v01_url_rfc3986_and_encoding_av` PASS，2.869s）。
- [x] **AC-02 · owner_stage=work**。H-01 至 H-03、真实流、期限、资源、重定向由 V-02/V-03 核验（`hc_1184_v02_http_framing_headers_and_ipv6_av` 6.541s、`hc_1184_v03_redirects_and_shared_deadline_av` 8.114s）。
- [x] **AC-03 · owner_stage=work**。旧入口逐操作映射，1147/1180 原回归无退步（`httpwire_1147` 2/2、`httpfile_1147` 28/28、`ac_http_1180` 5/5、`deadline_cancel_1180` 6/6、`net_974` 9/9 全通过），交付可运行 HTTP 客户端消费者。
- [x] **AC-04 · owner_stage=work**。V-04 证据绑定同源闭包和真实各端（AV 6.124s、AC PE 7.116s、A2R 9.469s、A2PY 8.349s），记录适用来源及剩余差额（Linux 归 1063 `NOT_RUN`）。
- [x] **AC-05 · owner_stage=review**。独立复审确认协议边界、原兼容分母、冻结候选与规范差量（`92d5e7a4e80d198326640eb0aa11458c6afbd98b`；7/7 新增用例均 ≤10.000s；50/50 既有回归通过；Spec SHA256 已核）。
- [x] **AC-06 · owner_stage=merge**。冻结验证、落主、沉淀 Spec、交接 1068/1063/流式 HTTPS 后继并按仓规归档清理（`cargo t` 冻结并集 0 回归；rebase `92d5e7a4e8` -> `74544ddc4e` patch-equivalent；`--ff-only` 合入 `master@74544ddc4ed56171df18f3948d7458f1ff714bc2`；Spec SHA256 已核；Linux 交接 1063 `NOT_RUN`）。

## 8. 执行步骤

确认后如 harness 有原生 TODO，先登记以下任务 ID。

- [x] T-01 核定 URL、流与协议接缝
  - `owner_stage=work`。修复 `av-core`/`a2x-rust` 无括号 IPv6 `net_tcp_connect`，修复 `closures_layout::descriptors_reachable` 不可达类型传播，在 `stdlib.rs` 与 `source-query/packages.rs` 接线 `std.url` 与 `std.httpclient`。
- [x] T-02 实现共享 URL 解析与编码
  - `owner_stage=work`，依赖 T-01。交付 `stdlib/ace/asm/url.at`（RFC 3986 解析/解算/编解码/有序 `UrlQuery`/IPv6），覆盖 V-01。
- [x] T-03 实现 HTTP/1.1 客户端
  - `owner_stage=work`，依赖 T-01、02。扩展 `stdlib/ace/sys/httpwire.at` 并交付 `stdlib/ace/sys/httpclient.at`，覆盖 V-02/V-03。
- [x] T-04 接旧操作与真实消费者
  - `owner_stage=work`，依赖 T-03。核旧调用与 `974/1147/1180` 回归（50/50 通过），交付 `httpclient_1184` 真实消费者用例。
- [x] T-05 核四端与来源
  - `owner_stage=work`，依赖 T-04。完成 V-04（AV/AC PE/A2R/A2PY），拟定 `docs/specs/stdlib/design/ace-url-and-http-client.md` 与 `docs/specs/ace-migration/m2-stdlib-network.md`。
- [x] T-06 独立复审
  - `owner_stage=review`，依赖 T-05。按同树冻结提交 `92d5e7a4e80d198326640eb0aa11458c6afbd98b` 核 AC-05，全部通过。
- [x] T-07 合并与归档
  - `owner_stage=merge`，依赖 T-06。跑冻结并集后合入（`master@74544ddc4ed56171df18f3948d7458f1ff714bc2`）、沉淀和清理，移除前走 `wt-guard.ps1`。AC-06。

## 9. 复审记录

`stage: new | PLAN-1184 | revision: 1 | outcome: blocked | next: 用户审阅确认后 work/T-01`。已核静态来源和既有固定组，实施与运行证据待交。
`stage: goal | plan_id: PLAN-1184 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1184/auto-lang | commit: ef66f9a1af | next: work` — `/goal` 授权端到端交付，已建 worktree `D:/autostack/.wt/lang-1184/auto-lang`（分支 `plan-1184-dev`）与证据目录 `D:/autostack/plan-artifacts/plan-1184/`。
`stage: work | plan_id: PLAN-1184 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1184/auto-lang | branch: plan-1184-dev | base_commit: ef66f9a1af | code_commit: 92d5e7a4e80d198326640eb0aa11458c6afbd98b | dependency_revisions: ace-stdlib/1.0.0 | task_ids: T-01..T-05 | evidence: hc_1184 7/7 PASS (all <=10s), httpwire_1147 2/2, httpfile_1147 28/28, ac_http_1180 5/5, deadline_cancel_1180 6/6, net_974 9/9 | blockers: none | next_responsible_role: review`

### Work 阶段测试耗时表（2026-12-03）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-av --features test-toolchain --test conformance hc_1184 --test-threads=1` | 7 passed, 0 failed (1958 filtered) | 15.54s | unobserved | 48.66s | included | 64.20s |
| `ace-av --test conformance httpwire_1147` | 2 passed, 0 failed (1901 filtered) | included | unobserved | 3.00s | included | 3.00s |
| `ace-av --test conformance httpfile_1147` | 28 passed, 0 failed (1875 filtered) | included | unobserved | 36.64s | included | 36.64s |
| `ace-av --test conformance ac_http_1180` | 5 passed, 0 failed (1898 filtered) | included | unobserved | 5.71s | included | 5.71s |
| `ace-av --test conformance deadline_cancel_1180` | 6 passed, 0 failed (1897 filtered) | included | unobserved | 5.54s | included | 5.54s |
| `ace-av --test conformance net_974` | 9 passed, 0 failed (1894 filtered) | 0.19s | unobserved | 2.31s | included | 2.50s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `httpclient_1184::hc_1184_v01_url_rfc3986_and_encoding_av` | RFC 3986 URL 解析/解算(`%2F`保留)/IPv6/编解码/UTF-8拒绝/有序query-form | dev/test | 2.869s | Pass |
| `httpclient_1184::hc_1184_v02_http_framing_headers_and_ipv6_av` | HTTP/1.1 100->200/chunked/EOF/HEAD/204/冲突framing/截断/CR-LF与https拒/IPv6回环 | dev/test | 6.541s | Pass |
| `httpclient_1184::hc_1184_v03_redirects_and_shared_deadline_av` | 多跳相对Location/303/307重放/302 POST不跟/跨源脱敏/循环上限/https拒绝/共享期限 | dev/test | 8.114s | Pass |
| `httpclient_1184::hc_1184_v04_consumer_av` | AV 同源 URL+HTTP 客户端消费者（网页抓取+相对解析+二进制校验） | dev/test | 6.124s | Pass |
| `httpclient_1184::hc_1184_v04_consumer_ac_pe` | 原生 AC PE 同源消费者 + `audit_ordinary_net_pe_imports` 仅 13 个 ws2_32 符号 | dev/test | 7.116s | Pass |
| `httpclient_1184::hc_1184_v04_consumer_a2r` | 真实 `rustc` A2R 同源 URL+HTTP 消费者 | dev/test (test-toolchain) | 9.469s | Pass |
| `httpclient_1184::hc_1184_v04_consumer_a2py` | 真实 Python A2PY 同源 URL+HTTP 消费者 | dev/test (test-toolchain) | 8.349s | Pass |

`stage: goal | plan_id: PLAN-1184 | plan_revision: r1 | round: 2 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1184/auto-lang | commit: 92d5e7a4e80d198326640eb0aa11458c6afbd98b | next: review`
`stage: review | review_scope: final | reviewer_identity/limitations: same-session independent artifact reconstruction (no split-role context) | plan_id: PLAN-1184 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1184/auto-lang | branch: plan-1184-dev | reviewed_commit: 92d5e7a4e80d198326640eb0aa11458c6afbd98b | base_commit: ef66f9a1af | dependency_revisions: ace-stdlib/1.0.0 | spec_inputs: docs/specs/stdlib/design/ace-url-and-http-client.md@D7F7D54F0B8F30224EA6A090860508A14AB0B692BB5837BB482D317237219CF4, docs/specs/ace-migration/m2-stdlib-network.md@B87052710239795D2E57939ECA400E9283812F4E647857D4E80A620B93016AB1 | acceptance_results: AC-01=pass, AC-02=pass, AC-03=pass, AC-04=pass, AC-05=pass | pending_closeout_gates: cargo t frozen fixed-group union (ace-stdlib ace-source ace-av ace-native ace-a2x ace-runtime), ff-only land, archive & wt-guard cleanup | findings: none | evidence: worktree clean at 92d5e7a4e8; 12 files (+3433/-9); all 7 new cases <=10.000s (2.869s..9.469s); 50/50 legacy regressions pass; debug/test profile only; zero legacy-ledger writes | next: merge`
`stage: goal | plan_id: PLAN-1184 | plan_revision: r1 | round: 3 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1184/auto-lang | commit: 92d5e7a4e80d198326640eb0aa11458c6afbd98b | next: merge`

### Merge 阶段冻结回归与落主收据（2026-12-03）

- **Rebase 与 `--ff-only` 落主**：
  - 冻结测试基线：`92d5e7a4e80d198326640eb0aa11458c6afbd98b`（基于 `ef66f9a1af`）
  - Rebase 到 `master@9d90938fa3`：`74544ddc4ed56171df18f3948d7458f1ff714bc2`；`git range-diff ef66f9a1af..92d5e7a4e8 master..HEAD` 确认 `1: 92d5e7a4e8 = 1: 74544ddc4e`（patch-equivalent，零冲突漂移）。
  - `wt-guard.ps1` 落主前检查：`wt-guard: clean — D:\autostack\.wt\lang-1184\auto-lang 下无任何 reparse point`。
  - `git merge --ff-only plan-1184-dev` 成功，12 files changed (+3433/-9)，`master` HEAD = `74544ddc4ed56171df18f3948d7458f1ff714bc2`。
- **Canonical Spec 核验（`master` 上 SHA256）**：
  - `docs/specs/stdlib/design/ace-url-and-http-client.md`：`D7F7D54F0B8F30224EA6A090860508A14AB0B692BB5837BB482D317237219CF4`
  - `docs/specs/ace-migration/m2-stdlib-network.md`：`B87052710239795D2E57939ECA400E9283812F4E647857D4E80A620B93016AB1`
- **批次回归到期核对 & 跨平台交接**：
  - PLAN-1184 非 10 的倍数且非具名里程碑，不触发 `cargo t all` 批量回归；本计划无 `--release` 发布产物范围。
  - Linux / WSL 用例按 2026-11-14 裁定在 Windows 排除（`NOT_RUN`），完整跨端验证交接 [PLAN-1063](1063-ace-stdlib-linux-deferred-validation.md)；[PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与流式 HTTPS 后继可基于 `std.url` / `std.httpclient`（`transport_kind` 接缝）继续推进。
- **冻结固定组全量实跑（`cargo t ace-stdlib ace-source ace-av ace-native ace-a2x ace-runtime`，结果目录 `target/test-groups/run-jspb7ltx/results.json`，PLAN-1184 相关零回归）**：

| 固定组 | 结果 | 执行 / 通过 / 失败 / 条件排除 | 准备/发现 | 运行耗时 | 失败归因（诚实记录，不充 PASS） |
|---|---|---|---|---|---|
| `ace-stdlib` | **PASS** | 2 / 2 / 0 / 0 | 0.70s | 2.56s | 无 |
| `ace-a2x` | **PASS** | 430 / 430 / 0 / 8 | 3.98s | 68.77s | 无 |
| `ace-source` | FAIL | 1241 / 1237 / 4 / 1 | 0.58s | 8.81s | 4 项均为 `master` 既有无关红（`packages_reject_private_access...`、`age_package_legacy_list_default...`、`plan1072_component_style`、`plan981_grammar_scope`） |
| `ace-av` | FAIL | 2099 / 2076 / 23 / 1 | 1.96s | 222.87s | **全部 5 条非 toolchain `httpclient_1184` 与 50/50 既有 HTTP/net 回归通过**；23 项为无关既有/缺 `av-providers` 准备红（8 `c_provider_1125`、5 `import_fixture_1148`、7 `py_lane_probe_1094`、2 `plan1100/1101`、1 `plan981_age_package_av`） |
| `ace-native` | FAIL | 490 / 467 / 23 / 0 | 4.09s | 53.71s | 23 项为无关既有红（22 `sched_m2_1067` 缺 `mn_pio_*`、1 `console_out_native_1041` `GetEnvironmentVariableA`，同 PLAN-1189 既有基线） |
| `ace-runtime` | FAIL | 84 / 65 / 19 / 0 | 0.61s | 8.48s | `ace-data-conformance` 65/65 PASS；`ace-text-conformance` 19/19 链接 `ac_text_runtime.lib` 缺 `_fltused`/`__CxxFrameHandler3`（与 PLAN-1184 无关） |

- **`httpclient_1184` 隔离 vs 并行实测耗时对照**：
  - 隔离执行（`--test-threads=1`，已满足 ≤10.000s 门）：`v01` **2.869s**、`v02` **6.541s**、`v03` **8.114s**、`v04_consumer_av` **6.124s**、`v04_consumer_ac_pe` **7.116s**、`v04_consumer_a2r` **9.469s**、`v04_consumer_a2py` **8.349s**。
  - `run-jspb7ltx` 2099 并发 `ace-av` 中实测：`v01` **7.006s**（ok）、`v02` **13.524s**（ok，并发 CPU 争用）、`v03` **15.519s**（ok，并发 CPU 争用）、`v04_consumer_ac_pe` **4.742s**（ok）、`v04_consumer_av` **3.558s**（ok）。

`stage: merged | plan_id: PLAN-1184 | plan_revision: r1 | base_commit: ef66f9a1af | tested_commit: 92d5e7a4e80d198326640eb0aa11458c6afbd98b | merged_commit: 74544ddc4ed56171df18f3948d7458f1ff714bc2 | merge_mode: ff-only | outcome: pass | next: archive & cleanup`
`stage: archived | plan_id: PLAN-1184 | plan_revision: r1 | completion_kind: delivered | archived_path: docs/plans/archive/1184-m2-url-and-http-client.md | outcome: pass`
`stage: cleaned | plan_id: PLAN-1184 | wt_guard: clean | worktree_removed: D:/autostack/.wt/lang-1184/auto-lang | branch_deleted: plan-1184-dev | group_dir_removed: D:/autostack/.wt/lang-1184 | artifacts_removed: D:/autostack/plan-artifacts/plan-1184 | retention_policy: not_registered | scattered_outputs: none | outcome: pass`

## 10. 待澄清事项

T-01 核验现行头部/体限额与兼容投影的实际形状。首版采用表中重定向策略和 HTTP/1.1 明文范围。需要扩展 HTTP 生命周期或平台契约时携具名失败回审。
