---
plan_id: PLAN-1349
status: archived
completion_kind: delivered
plan_revision: 1
feature_name: AutoWeb Windows ACE Native 独立服务
author: []
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-web, auto-man, auto-ac]
current_step: 4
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

- [Design 50](../../design/50-autoweb-service-framework-and-repo-boundaries.md) 与 [PLAN-890](890-auto-web-independent-repository-delivery.md) 约束单源与依赖方向。
- [PLAN-983](983-ace-m2-web.md) 的 AV/A2R 夹具、[PLAN-1320](1320-autoui-ace-frontend-and-core-deletion.md) 的前端迁移以及 [AC 装载模块](../../specs/auto-ac/component-loadable-module.md) 提供基线。现有 Native `MnDriver::build_checked` 以单入口生成程序，AC 模块的 DLL 形态可供调用约定参考。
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
- [x] T-02 · work · 在 AutoWeb 接入路由、传输和 PE 构建/发布，覆盖 V-01/V-02/V-03，依赖 T-01。
- [x] T-03 · work · 在 AutoMan 增加显式 Native 启动，消费 AutoWeb 的公开构建入口，覆盖 V-04。
- [x] T-04 · work · 从专用树验证真实 PE 和现有入口，形成提交与验收摘要，冻结规范增量。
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

2026-12-13 用户授权审核及本地合入。stage: review | r1 | final | needs_fix | 27249782d5 / 91e1e8d / 9a5e4f0 | AC-01、02、04。见[正式复审](../../reviews/1349-autoweb-ace-native-windows-service-review.md)。重开 T-02、T-04，修复路径与查询绑定及消费锁，重新验证并复审。UI 仅同步必要消费锁，不修改实现。

### 2026-12-13 · r1 第一轮修复与实机重放

Lang master 已含 PLAN-1336，工作树同步到 7530eb1973。range-diff 0130a8e93e → 20cab4412f、27249782d5 → 50f4cf0bed 均为等价补丁。修复提交为 Lang 6aa1512a32、Web 10db131、Man 1d29cc9、UI 138a72f7（仅 Cargo.lock，基于 02722d41），Down 84f67df。所有操作使用 §8 的同一组工作树。复审开始时两份 PE 先各重放 12 项通过，时间见正式复审。

| 编号 | 修复和实际验证 |
|---|---|
| F-01 | server_route 共享匹配，Native 对 URL 逐字节解码后校验 UTF-8，路径保留 +，查询将 + 解作空格。AV 维持原入口。独立 PE 实测中+🙂、中加空格和加号，非法百分号及残缺 UTF-8 四项均 400。|
| F-02 | auto-api-contract 的 plan_param 按完整路径段分类。GET /foo/:ids，声明 (id int, ids int)，/foo/2?id=3 得 5。POST /foo/{ids}，声明 (ids int, id int)，2 减 body 的 3 得 -1。两者缺参 400。混合 str/int/bool/str 返回末个字符串，静态路由优先，空文本可传。|
| F-03 | Web 和 Man 根锁原先通过，UI、Man core 和四个 Lang 消费夹具首次 locked 返回 101。离线同步新增的依赖后，八处 cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc 均成功，共 12.059s。四个夹具为 lang-web-e2e、web-foundation-consumer、web-port-probe、web-runtime-boundary-probe。未声称构建全套 UI。|

| Windows x64 MSVC dev/test，修复后 | 准备 | 实际运行（秒，含用例内清理） | 墙钟（秒） |
|---|---:|---|---:|
| auto-web 单二进制 --locked --offline -j 1 | 76.943 | 成功 | 76.943 |
| F-01/02 新服务，6 路由 | 57.914 | 独立 TCP 15/15，0.997 | 运行命令 1.147 |
| 原样 P983、乘数变异、float 保旧、IPv6 | 4.330 / 3.017 | 各 12/12，0.905、0.913、1.030、0.968，乘数 2→3 使 22→33 | 前三次含构建 11.656，IPv6 1.161 |
| Web nextest --lib --test http_runtime，Native、plan093、ace_av_p983、av_service_p983、av_text_p983、ace_a2r_lane::lane_tests | 21.850 | 18 通过，163 未选，5.659 | 29.536 |
| auto --no-default-features --features core，service --server native，IPv6 | 92.241 | 12/12，CLI 含链接、启动和退出 8.856 | 运行命令 9.158 |

新增用例完整 ID 及秒数见正式复审。未单独测量发现和用例外清理。原样 PE 14,341,632 B，SHA-256 4a2b9e55379c167a4248142c47b65e4bfdb58c2ec60a3acc08b5ef39f4746ad9。变异件 9a53c0edde3c7a9acaf19fb6e863cecbc97e851d371fc97e66a0bc1579259a6e。独立目录只放 exe，PATH 仅 System32，六项导入沿用前述系统库。错误 float 与不存在的显式 AUTO_WEB_ROOT 均失败且旧件哈希不变，后者 0.224s。四仓 diff --check 与改动 Rust 文件 rustfmt --edition 2021 --config skip_children=true --check 通过。既有编译警告见复审。

04:15:45 起观察到 1336 AV、1337 A2X 及其他任务并发。按用户选择等待统一组。04:55:10 机器空闲，定向契约首试显式 CARGO_INCREMENTAL=1 被 sccache 拒绝，0.379s，执行 0。04:55:27 空闲重试恢复默认 test 配置，cargo nextest run -p auto-api-contract --lib -E 'test(capture_names_match_whole_segments)' 通过 1，未选 23，准备 14.850s，用例 0.009s，运行 0.010s，墙钟 15.965s。

等待期间 Web、Man 工作树与登记消失，原因不明。已从原分支原提交在原路径恢复，并对五树加临时 Git 锁。复核 HEAD 及文档一致。D 盘空间紧张，提前用 cargo clean -p 清除本计划可重建依赖缓存（man-target 3721 文件 2.2GiB，target 2722 文件 1.9GiB，host-target 2104 文件 1.4GiB），PE、CLI 和日志保留至合入清理。

stage: work | r1 | repair 1 | pass | AC-01..03 | T-01..04 | next: final review。合入门为 cargo t ace-native api 两个完整组，api 包含 auto-api-contract 及其 auto-api-gen 消费者。Web、Man 实际入口另按上表验证。

stage: review | r1 | final | pass | 6aa1512a32 / 10db131 / 1d29cc9 / 138a72f7 | AC-01..04。见[第二轮独立复审](../../reviews/1349-autoweb-ace-native-windows-service-review.md)。修复项全部关闭，AC-04 的合入回归、文档回读、归档及清理交 T-05。

### 2026-12-13 · r1 合入

- 独立复审 dd8df4b42f 后，Lang 7530eb1973 上的 20cab4412f / 50f4cf0bed / 6aa1512a32 依次移基到 dd8df4b42f，成为 2eb901d96f / 18a5f7af60 / d15ada6c24。首轮 cargo t ace-native api 两组均通过。期间 1337 合入。再次移基 8fcf2c482b 后为 47435290f7 / 95103a324a / 25ec29f1c4。Man 9a5e4f0 / 1d29cc9 → d7b95ac / 9e60b40。UI 138a72f7 → 5281b719 → ce1539d5 → 2ad5b710。Web 10db131 不变。各次 git range-diff 全部等价，最终移基结果与 git merge-tree 预演一致。
- 独立复核确认 1337 任务回复、分支值和记录移动没有进入直线标量夹具，Man 主干 run 渲染器不触及 service，UI 桌面代理和 Vue 不参与该宿主。沿用上文标明的修复实机基线与哈希。语言固定组按新依赖重建并重跑。
- 资源等待与执行分开。04:15:45 起有 1336 AV、1337 A2X 等任务并发。用户选择等待空闲，04:55:27 定向检查获得窗口。04:57:19 至 07:24:37 期间等候 1337、1341、Forge 等先后释放进程和租约。首轮选择 2.687s，--prepare-only --debug-tools 墙钟 398.833s。07:31:20 双查空闲后执行，同时 1341 在同一秒启动。--run-prepared 墙钟 111.845s，Native 530 项发现 10.941s、运行 98.025s，api 29 项发现 0.521s、运行 0.664s，均通过。原有 k02_full_seam_sweep_every_injection_traps_clean_or_completes 68.562s。源状态 b98ad473b1d146990955eb4f39bef37952064f630e416dae9ebae4e26dc28415，结果 SHA-256 49e8a60f71d3ef32932adc69ec71da82e5d67ef8d0f5574323bc324840f6bf4e。
- 07:33:36 至 07:36:22 期间等待 1341。两轮配置 13ca423842d8d3e660dc93a21c093c6f556ea0a0476c74009fe3c429c8b87564。均使用 Windows debug 工具、runtime-dev 和 test profile。保留原忽略和平台规则，三项 performance 未选，Linux/WSL 按 Windows 裁定排除。无单独的整组清理耗时。

最终门使用 25ec29f1c4，07:36:22 双查空闲后选择 0.264s，cargo t ace-native api --prepare-only --debug-tools 墙钟 149.360s，包含 Native 和 API 归档构建 33.874s、17.573s。07:38:52 至 07:40:34 等待 1341，空闲后 cargo t ace-native api --run-prepared <prepared.json> --out <plan-1349/gate-run2> 墙钟 106.808s。两组均退出 0，子项核验通过，未运行和错误各 0。

| 固定组 | 发现（秒） | 运行（秒） | 结果 |
|---|---:|---:|---|
| ace-native | 11.524 | 92.571 | 530/530，另有 3 项 performance 未选 |
| api | 0.511 | 0.795 | 29/29，含 auto-api-contract 24、auto-api-gen 5 |

已有 k02_full_seam_sweep_every_injection_traps_clean_or_completes 和 parse_then_stringify_is_byte_identical_to_the_interpreter 分别 61.789s、41.215s。新增 capture_names_match_whole_segments 本轮 0.011s。各项原条件保留。来源 ca1cd2261edcfbbe04f2db88e358cb9ee760c975ea2b30cc336b084ea1af6544，results.json SHA-256 3625609b6e87375b4bb4a9c7489f368771d14c58eea12f2b5ab3bf4e47347bad。其后仅同步主线文档，补丁 47435290f7 / 95103a324a / 25ec29f1c4 → 678f5c0dbb / 35334b92e0 / 18f50f5e2f，range-diff 等价且 docs 外树差异为空。

stage: merge | r1 | prepared → landed → canonical_verified → archived。AutoLang 18f50f5e2f、Web 10db131、Man 9e60b40、UI 2ad5b710 均在本地 master。四处原未提交状态保持，SD-01/02 与复审 Git blob 完全相符。见[交付报告](../../reports/1349-autoweb-ace-native-windows-service-report.md)。

### 清理回执 · 2026-12-13

归档提交 ba41c8a6c6。四仓 master 祖先与交付提交复核通过。五棵树逐一运行 pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <绝对路径>，均 clean，已用 git worktree remove 移除。四个 codex/plan-1349-dev 分支经合入检查及 git branch -d 移除。已复核五仓无工作树或分支残留。全部产物集中于 §8 约定目录和计划树 target。三个外置 Cargo target 最终由 cargo clean 清除剩余的 12719、10386、15764 个文件，合计 11742991026 字节。复核时无本计划活动进程或链接。

stage: merge | r1 | archived: delivered | cleanup: blocked。自动审批拒绝以 Remove-Item 移除空组目录 C:/Users/zhaop/.codex/worktrees/lang-1349 和 D:/autostack/plan-artifacts/plan-1349，返回 blocked by policy。后者剩 80 个文件，共 147097578 字节。未请求扩大权限。留置项 H-1349-cleanup 由 AutoWeb 计划维护者负责，待允许清理后重新核实目录身份、链接、占用和数量，仅清理两处并刷新登记表、T-05 计数及收据。无需重合入。Windows 周期批量验证覆盖点 3f9a9926f3 之后有整十交付，队列已由 PLAN-1336 T-04 承接；本计划未另跑全量、未推进批量覆盖点。

## 10. 范围边界

Windows 已完成静态链接与调用 ABI 实机验证。复杂真实项目和完整 AC HTTP 宿主留后续评估。
