# Design 60 · ACE Rust 路线

> **2026-12-13 · v0.6 联合路线。** [联合 M6](strategy/ace-ffi-completion-roadmap.md#v06-m6)验证 AV/Rust provider、AC 原生调用、A2R 工程及 Rust 宿主反向调用。[M7](strategy/aac-delivery-roadmap.md#v06-m7)由 AA2R 生成含自身的 Rust 源码恢复包。AV 调 Rust、转译到 Rust 和从 Rust 快照引导各有独立验收。

2026-11-30 更新。按用户指定顺序先交 AV/RS（含 `*.rs.at` 标准库），再交 A2R 并替换 v0.5 A2R。本文记录原五批及公共语言齐平后续的实施分工与验收，支持状态以 current Spec 和正式交付为准。

## 1. 两条执行链

| 路线 | Auto 应用如何执行 | Rust 在哪一层使用 | 交付形态 |
|---|---|---|---|
| AV/RS | 普通源码经 ACE 绑定、Checked HIR、共享 MIR/ABC 受检后由 AV 执行 | `use.rs` 或显式选择的 `*.rs.at` Auto 适配层调用 Rust provider，经生成的 C-compatible shim、授权、ABI 与资源准入 | 普通 AV 工程、预编译 shim/provider 与可重定位 SDK |
| A2R | 同一普通源码经 ACE 绑定、Checked HIR 和 A2X 共享事实生成 Rust，由 Rust 工具链编译，应用在目标进程运行 | 已生成的业务代码、目标 runtime、Cargo 依赖或受检外库 adapter | Rust/Cargo 工程、可执行程序与可重定位 SDK |

Rust provider 的实现语言、执行后端和目标平台各自有身份。AV/RS 沿唯一 AV 执行器，保 native、C 和显式 Rs 的既有选择规则。A2R 的发布程序可使用声明的 Rust/系统依赖，执行闭包不含 AV、AutoVM 或旧 AST emitter。构建期用于配置求值的 AV 宿主按原 982 分账。纯 Rust 指目标业务执行链，用户显式选择的外部 C ABI 库按原合同验收。

共享事实、装配和 ABI 分别沿 [Design 51](51-shared-a2x-and-hir-to-rust.md)、[Design 41](41-interface-metadata-and-foreign-abi.md)、[Design 56](56-ace-m2-ffi-and-native-stdlib.md)。同一公开标准库 API 归公共 `.at`；`.rs.at` 作为实现来源，由 [1043 装配](../specs/stdlib/design/context-source-assembly.md) 按 backend、provider 和 target 选层。缺少默认 Auto 或点名来源时按约定拒绝。选中 Rust 依赖按 967/978 查 ABI、内容、授权和 owner。Rust 内部 ABI 不充当稳定跨构建边界。

## 2. 从 AV 计划接什么

- [1078](../plans/archive/1078-av-parity-baseline-and-autodown.md) 已交普通 AV 入口和共享语料测试。按语言特性保留唯一 Auto 源，用各目标自己的 check 和独立 expected。Rust 路线逐项领走 A2R 检查；1078–1096 继续签它们的 AV-only 范围。
- [1093](../plans/archive/1093-av-parity-foreign-language-surface.md) 负责普通 AV 的公共 `use.c`/`use.rs`、外部句柄、显式转换、回调和共享准入。967/1043 已有 Rust shim、资源 owner 与有限装配，包含 `open_assembled_rs_provider_session` 和真实调用。1113 用已交的窄入口做合法试点，按 1093 的正式切片接普通工程和仓外分发。1093 可用自己的已交 967 fixture 继续验证。
- 1079–1088、1091–1092 的值域、调用、模块、所有权、错误、泛型和编译期能力供 1115。1089/1090 的生成器/调度、1093 的外部声明、[1095](../plans/1095-av-parity-ordinary-project-composition.md) 的工程组合供 1116。[1094](../plans/1094-av-parity-script-and-python-protocols.md) 只接通用语义切片，Python 专用能力沿原路线验收。
- [1096](../plans/1096-av-parity-full-language-certification.md) 对账全 AV 语言，1117 用其正式适用行核替换候选。1113–1116 按实际接口阶段推进。AC 路线继续按原 Plan 交机器码与共享能力，Rust 路线仅在实际消费的共享输入上依赖它。

## 3. 实施批次

| 顺序 | Plan | 交付接口 | 验收重点 |
|---|---|---|---|
| 1 | [1113 普通工程与 Rust FFI](../plans/archive/1113-ace-av-rs-foreign-projects.md) | `IF-ACE-AV-RS-PROJECT/1` | 普通 AV 执行真实 Rust，含 ABI、回调/资源错误和预编译 SDK。 |
| 2 | [1114 AV/RS 标准库](../plans/archive/1114-ace-av-rs-stdlib-providers.md) | `IF-ACE-AV-RS-STDLIB/1` | 清点标准库全部 `*.rs.at` 与公共 required 操作，按 core/text/math/collections、I/O/系统/网络、数据/显式外库逐批交付。 |
| 3 | [1115 A2R 普通语言与标准库](../plans/archive/1115-ace-a2r-language-and-stdlib.md) | `IF-ACE-A2R-LANGUAGE/1` | 消费 892/902/904 与后续正式共享切片，生成 Rust 并真编译运行，按特性启用 A2R 检查。 |
| 4 | [1116 A2R 运行时、外库与工程](../plans/archive/1116-ace-a2r-foreign-and-project-delivery.md) | `IF-ACE-A2R-PROJECT/1` | 任务和资源生命周期、同源 `use.rs`、Cargo/SDK 在仓外构建、执行、重定位及恢复。 |
| 5 | [1117 v0.5 接管与替换验收](../plans/archive/1117-ace-a2r-v05-replacement-readiness.md) | `IF-ACE-A2R-V05-REPLACEMENT/1` | 冻结原对外分母，接入旧用户操作的新路由，验证真实消费者、数据兼容及回滚，交发行链。 |

1114 可先对账标准库，正式生产验证消费 1113 的实际交付。AV/RS 出口是本路线新增 A2R 实施的起点。A2R 各能力可消费上一批已审落主的正式切片，整批验收须核本批完整分母。切片包含合同版本、源码与产物哈希、构建身份、平台、owner、逐 Case 结果及缺口。已交的 A2R/M2-A 基线可按原范围复用，原阶段 required 与产品顺序继续按原合同推进。

### 同源语料齐平与 W3 签收

[1145](../plans/archive/1145-ace-a2r-language-corpus-parity.md) 已交首批 A2R 同源语料结果。[1168](../plans/1168-ace-a2r-av-autodown-parity.md) 逐项对账 AV 公共语言义务，补齐适用 A2R 检查及生产缺口，交 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1`。1097 的正式 W2 继续解锁 1074 的图形端到端实施。1074 同时核正式齐平收据和原 Iced 工程/图形证据后签发 W3，982 据此做桌面 CLI 联验。1068 直接接 1168 的语言结果，并独立接收 W3 的图形结果。

## 4. 标准库实施和 v0.5 接管边界

- 现有 `*.rs.at` 资产角色不同。`stdlib/auto/platform/io.rs.at` 当前是实现层存在性 witness，`stdlib/auto/str.rs.at` 部分为旧目标的 `#[rs]` 体。1114 逐操作明确复用、改适配或迁移方案，保 v0.5 消费直到切换。通过真实 Rust 运算、故障和源码/产物变更证明实际来源。保共享 Auto 算法单源与默认自有库语义。
- 1115/1116 给 [1068](../plans/1068-ace-m2b-three-backend-parity-and-aac-proof.md) 供应真实 A2R 语言与工程结果。AutoUI W3 仍从 W2 接给 [1074](../plans/1074-autoui-w3-a2r.md)，AGE 从 [1103](../plans/1103-age-a2r-gallery-fusion-and-capabilities.md)、[1076](../plans/1076-age-a2r-game-2d.md)、[1077](../plans/1077-age-a2r-game-3d.md) 收实际发布能力；这些任务按具体接口消费，1068 的最终汇总位于其后。
- 1117 对应 v0.5 的真实 CLI/AutoMan 动作、生成 Cargo 工程和外部消费者，候选可显式选用新 A2R。[985/B](../plans/archive/985-ace-m2-certification.md) 接 1068 与 1117 的结果，[986](../plans/archive/986-ace-m2-release.md) 验真安装、默认和升级回滚，[987](../plans/archive/987-ace-m2-retirement.md) 验生产闭包断开旧转译器、旧桥和旧运行时后的重建与运行。现役 AutoMan/领域入口变更由原 owner 接收。这条顺序延伸到替换完成。

## 5. 验证和平台

独立核结果、源位置、退出、权限、取消、资源与恢复。FFI 用 provider 调用计数/真实输出验证，A2R 分开记录发射、编译和执行，发行另外观察真实入口、运行闭包及回滚读回。原旧行为同时核适用的独立预期，旧缺陷或仅 emit 的旧金样按原身份记录。

Windows/MSVC 为本路线首个正式执行平台。Windows 不执行 Linux 目标/WSL；Linux 标准库等延期 required 项沿 [1063](../plans/1063-ace-stdlib-linux-deferred-validation.md)，其余按已有平台 owner 单列。固定组保原条件、分组与测试工具边界，普通门排除 `ace-perf`；真编译及 SDK 发行验证用显式构建阶段。所有拟验项当前待执行。
