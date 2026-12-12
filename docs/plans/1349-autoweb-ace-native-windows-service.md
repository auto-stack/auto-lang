---
plan_id: PLAN-1349
status: executing
plan_revision: 1
feature_name: AutoWeb Windows ACE Native 独立服务
author: []
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-web, auto-man, auto-ac]
current_step: 2
total_steps: 5
---

# [PLAN-1349] AutoWeb Windows ACE Native 独立服务

## 0. 变更摘要

2026-12-13 r1。用户已授权立项及实施已讨论的 Windows Native 首版。AutoLang、AutoWeb、AutoMan 的 work 属本授权。独立复审、合入、归档、清理及远端发布不在本次 work 授权中。

## 1. 目标

原样输入 Web 仓 `tests/fixtures/ace-p983/a2r-service` 的 `#[api]` 源。构建一个 Windows x64 PE，携带 HTTP 路由与 ACE 机器码 handler。产物在只有系统运行依赖的目录直接启动。新增显式构建和 `auto service --server native` 启动入口。

## 2. 架构方案

ACE 受检源码和 MIR → Native/Cranelift COFF → 版本化受限调用帧 → 与固定 AutoWeb HTTP 宿主静态链接 → PE。业务源码没有 Rust 发射步骤。构建机可以编译固定宿主，部署机只运行产物。HTTP 使用既有 transport、端点合同和配置。语言侧不反向依赖 Web。AV、生成 Rust 和 Native 三入口各自显式选路。

## 3. 技术栈

Windows x64 MSVC，ACE Native、COFF、Rust 固定宿主、Axum/Hyper/Tokio。现有 `auto-api-contract` 与 `auto-web-contract` 提供契约。

## 4. 需求分析与背景调查

- [Design 50](../design/50-autoweb-service-framework-and-repo-boundaries.md) 与 [PLAN-890](archive/890-auto-web-independent-repository-delivery.md) 约束单源与依赖方向。
- [PLAN-983](archive/983-ace-m2-web.md) 的 AV/A2R 夹具、[PLAN-1320](archive/1320-autoui-ace-frontend-and-core-deletion.md) 的前端迁移以及 [AC 装载模块](../specs/auto-ac/component-loadable-module.md) 提供基线。现有 Native `MnDriver::build_checked` 以单入口生成程序，AC 模块的 DLL 形态可供调用约定参考。
- Web `http_server` 持有协议宿主，`api_gen` 和 A2R 夹具有类型端点先例。Man `http_service::serve_project_with_api` 负责 CLI 分派。
- 首版只准入单个 `src/back/api.at` 的同步普通 JSON 路由，参数和返回值限定 int、bool、借用 str 参数及 str 返回。现有带 DB/伴生模块、上传、文件、流式、异步、用户状态与外部 provider 的工程先具名拒绝。其他实用项目在独立 exe 证据成立后再评估其约束。

## 5. 详细设计

1. AutoLang 复用受检 lowering、MIR verifier 和 Native 机器码发射。构建绑定全部路由目标、参数和返回形态。Windows ABI 宿主侧自持输入、输出缓冲，Native 不留下借用地址。对平台能力、未验证类型及无法受控的执行形态具名拒绝。
2. AutoWeb 用既有 API 合同建立方法、路径、参数来源和返回类型。复用同一 HTTP transport 与生命周期。产物的路由身份和被链接 handler 必须一致。配置在启动时显式传入。
3. 构建阶段先在独占暂存区验证，完整链接后发布。失败保持目标旧产物。CLI 复用 owned 子进程设施。安装链与公开 SDK 文档需说明构建机输入和目标运行依赖。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | auto-web/docs/specs/http-contracts.md | 两条既有服务实现补显式 Native 首版和拒绝范围 | 标明客户端与发布边界 | AC-01/02/03 |
| SD-02 | modify | auto-web/docs/specs/delivery.md | 增加 Windows PE 构建及独立运行合同 | 区分构建与运行依赖 | AC-02/03 |

## 6. 测试设计

| ID | 入口和输入 | 可观察结果 |
|---|---|---|
| V-01 | Native 发射与宿主构建，原样 P983 A2R 夹具 | PE x64，普通与 Unicode 字符串、布尔、整数路由由机器码实现。更改 handler 算术并重编，独立 HTTP oracle 观察变化。 |
| V-02 | 将生成 exe 单独复制到干净目录，PATH 仅系统目录，无 Auto 源码或 SDK；发 GET/POST、404、坏形参和关停 | 已知响应、错误和退出符合合同；无运行期构建或 AV 回退，PE 导入核对。不在日常用例中构建前置。 |
| V-03 | 把原夹具变为域外签名或工程，先保留有效 exe；重新构建 | 错误带端点或源位置，原 exe 字节不变且仍工作。 |
| V-04 | 公开 build 与 launch；定向 Web AV 和 Rust 原入口回归 | 公开入口消费同一实现且回归保留原断言。 |

## 7. 验收标准

- AC-01（work）：全部 Native 路由的受检类型与调用帧一致，V-01 有区分性机器码证据。
- AC-02（work）：真 PE、真实 TCP、干净目录、状态响应及进程生命周期，V-02/V-04。
- AC-03（work）：域外拒绝与构建失败保旧，V-03。
- AC-04（review/merge）：独立复核依赖方向、Windows 证据、契约增量与回归，随后执行合入门。

## 8. 执行步骤

三仓使用 `C:/Users/zhaop/.codex/worktrees/lang-1349/` 下独立仓工作树，`codex/plan-1349-dev` 分支。临时构建、日志和验证使用 `D:/autostack/plan-artifacts/plan-1349` 或工作树内正常构建目录。统一回归选测走拥有者组，work 先做 package/real consumer 验证。

- [x] T-01 · work · 在 `crates/native` 提供受检有界机器码调用对象和 ABI，覆盖 V-01 发射及域外拒绝。
- [ ] T-02 · work · 在 AutoWeb 接入路由、传输和 PE 构建/发布，覆盖 V-01/V-02/V-03，依赖 T-01。
- [x] T-03 · work · 在 AutoMan 增加显式 Native 启动，消费 AutoWeb 的公开构建入口，覆盖 V-04。
- [ ] T-04 · work · 从专用树验证真实 PE 和现有入口，形成提交与验收摘要，冻结规范增量。
- [ ] T-05 · review/merge · 独立复审后执行合入、回读和清理门。

## 9. 复审记录

`stage: new | plan_id: PLAN-1349 | plan_revision: 1 | outcome: pass | next: work`。依据用户确认先讨论的静态链接、独立 PE、原样 P983 夹具方案，当前仅 work 已授权。验收尚未运行。

2026-12-13 work 取证。实施基线 AutoLang `cc8f9bd241`、AutoWeb `9d26397`、AutoMan `61a5239`。AutoUI `7f2e29ab` 与 AutoDown `84f67df` 为只读 detached Cargo 路径依赖。专用积累目录 `D:/autostack/plan-artifacts/plan-1349` 只放缓存、验证脚本及原始日志。本次源码编辑都在实施树。主检出已有无关未提交编辑保持原样。

- AutoLang scoped `cargo check --locked --offline -p ace-native -j 3` exit 0，Cargo wall 9m34s。该项确认编译接口，机器码链接与 HTTP 正反控仍待实跑。
- AutoMan 默认 Full check 最初缺 detached AutoDown，补齐后转实际 Core 构建以验证同一 HTTP CLI 分派。默认 Full check 的中止不计通过。
- T-01/T-02 固定工作态提交：AutoLang `27249782d5`，AutoWeb `b60c9f4`。首轮正例与域外对照均被 `d_nonce` 过严白名单提前拒绝。读回受检 MIR 后仅放行无运行副作用的 `BorrowEnd`，保留原样业务与 MIR 验证。原错误收据留本地。
- V-01～03：`auto-web native-build` 原样夹具生成 14,322,688 B PE。仅复制单个 exe 至净目录，PATH 仅 Windows System32，PE 导入只有 Kernel32、同步 API set、WinSock、NTDLL、BCrypt/BCryptPrimitives。每次真实 TCP 12 项，验证六条路由、布尔类型、Unicode、JSON 坏参数 400、算术溢出 500 后继续服务、404 与关停。基线构建 16.026s，运行含清理 1.194s。乘数由 2 改为 3 后相同请求从 22 变为 33，构建 5.195s，运行含清理 1.162s。float 入口具名拒绝，旧 PE SHA-256 `c2bfdf3b32c94e3e228462af829d27eff7063b4658591612753c51ab354ed9a6` 保持，复跑 12 项、1.094s。
- AutoWeb nextest `--lib --test http_runtime` 的精确过滤执行 3/3，176 未选，准备 11.29s，执行含用例清理 2.040s。新用例 `checked_fixture_emits_win64_handler_objects` 0.392s，`effectful_or_unbounded_handlers_cannot_link` 0.342s。原 AV 真 TCP `ace_av_service_serves_member_delivery_routes_over_real_tcp` 1.692s。发现与调度未单独测量。
- 既有 Rust 发射 `ace_a2r_lane::lane_tests` 定向 5/5，164 未选，准备 1.89s，执行 0.429s。该记录验证发射与引擎选择。A2R 冷编服务套件未在本轮运行。

**最终 work 收据。** AutoLang `27249782d5`，AutoWeb `91e1e8d`，AutoMan `9a5e4f0`。三树均 clean。Windows x64 MSVC，rustc 1.98.0。后置检查发现配置允许 IPv6，Web Host 改用 `SocketAddr` 格式化，最终版本重放 V-01～04。验收产物 `D:/autostack/plan-artifacts/plan-1349/baseline-service.exe`，14,322,688 字节，SHA-256 `c94cdba0f6c8664f87d325433a97ed845b442274a840d6ada08d7c2db46dd73f`。缺失显式 SDK 的产物保留反控也通过。

| 最终范围 | 准备 | 实际执行及结果 |
|---|---:|---|
| `cargo build --locked --offline -p auto-web --bin auto-web -j 2` | 13.21s | exit 0 |
| 原样发布、变异、坏源码保旧、IPv6 独立 PE | 原样 6.876s，变异 3.839s | 每组 12 项；分别 0.900s、0.895s、0.956s、1.076s（含清理） |
| Core AutoMan `cargo build --locked --offline -p auto --no-default-features --features core -j 2` | 17.12s 增量，初次 Core 冷构建 18m48s | `auto service --server native` IPv6 TCP 12 项通过，启动、内部链接、请求与清理共 4.224s；前一 IPv4 CLI 实跑 12 项、9.984s |
| Web nextest Native 两例、AV 实连一例、A2R 发射五例 | 6.10s | 8/8 通过，171 未选，执行 1.207s；日常新增两例分别 0.080s、0.081s |

发现、重叠构建锁等待及用例外的清理未单测。V-01～04 和 AC-01～03 均有当前工作态直接证据。SD-01 与 SD-02 随 Web 提交准备，独立复审、合入及更大回归待相应阶段。

`stage: work | plan_id: PLAN-1349 | plan_revision: 1 | outcome: pass | completed: T-01..T-04 | next: review`。保留三仓计划工作树、两个只读依赖工作树、分支与本地实机证据。

2026-12-13 用户授权审核及本地合入。stage: review | r1 | final | needs_fix | 27249782d5 / 91e1e8d / 9a5e4f0 | AC-01、02、04。见[正式复审](../reviews/1349-autoweb-ace-native-windows-service-review.md)。重开 T-02、T-04，修复路径与查询绑定及消费锁，重新验证并复审。UI 仅同步必要消费锁，不修改实现。

## 10. 待澄清事项

Windows 机上验证可复用的静态链接输入与进程 ABI。由 T-01/T-02 在既定边界内验证。复杂真实项目和完整 AC HTTP 宿主留后续评估。
