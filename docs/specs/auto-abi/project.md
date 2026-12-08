# auto-abi

> PLAN-896当前组织：上述ACE相关实现统一属于`experimental/ace/Cargo.toml`独立workspace（单Cargo.lock/同树target），各子目录为成员包，不再是独立workspace。ace-abi位于crates/abi，Windows/MSVC和真实原生ABI比较条件保持。普通语言cargo t不构建ACE；cargo t ace选择常规集合，模块常规组排除`::performance::`，显式ace-perf保原专项和适用条件。

> **Status**: candidate（`autoabi.win-x64.v0.1-candidate`，PLAN-797 交付）
> 路径：`experimental/ace/crates/abi`（ACE workspace成员，不进普通语言测试构建图）| 工具链：Rust/Cranelift 0.126 + MSVC cl.exe + rust-lld

公共 AutoABI 候选 profile：首平台 Windows x86_64-pc-windows-msvc 上
AutoABI↔AutoABI、AutoABI↔C 双向互调的有限边界合同与 conformance 证据。
目标声明见 [Design 41](../../design/41-interface-metadata-and-foreign-abi.md)
与 [ABI RFC](../../design/strategy/auto-native-abi-rfc.md)——它们是目标文档，
本目录记录的是**已实现并经独立复审的候选现状**。

**周转目标（PLAN-858）**：ACE 开发初期正式样本的当前时间门为
P90≤2000ms；计时和原资源、正确性约束详见 [conformance-cache.md](conformance-cache.md)。
历史 P95 测量保留，长期目标在架构基本成形后另行实测。

## Provider 构建与真实库（PLAN-967，M2-A 已验）

`crates/abi/src/rust_provider.rs` 为 provider 侧构建/装载权威（详见
[ace-migration/m2-host.md](../ace-migration/m2-host.md)）：

- 构建：rustc cdylib+staticlib 同闭包（`build_source`，dev profile）；真 cargo 单元
  （`build_cargo_provider`，`dep` 注解驱动、`--offline`、Cargo.lock 钉版）；C provider
  `open_c_provider`/`build_c_dll[_with]`（真 cl，SDK include 闭包，伴生源暂存）；
  amalgamation 单次编译共享 obj（`compile_c_unit`）；独立 oracle exe（`build_c_oracle`）。
- 装载：`RawLibrary`（LoadLibraryW，Drop 恰 FreeLibrary 一次）/`LoadedRustProvider`
  （导出解析进 AV stub 表，含 `frame` 帧旗标与 panic 标志协议）。
- 缓存与身份：`provider_build_cache`（S967B 层，进 783 store；BuildIdentity 全轴真读，
  精确失效/命中；BuildRecord JSON 分发清单交 978）。
- 会话：`F0Session`/`open_project_session`/`open_session_from_build`/
  `open_assembled_rs_provider_session`（1043 Rs 装配消费）。
- 工具链发现：`locate_second_toolchain`（rustup toolchains 目录真发现第二 rustc）、
  `locate_pinned_sqlite`（SQLITE_VERSION 内容钉版）。

## AAC 外部调用接缝（PLAN-1051）

在 [Windows AAC 服务](../auto-ac/aac-service-boundary.md)中，SDK 启动器独立提供 967 provider 的配置路径及内容摘要，配置绑定声明、导出、目标和库文件字节。CT worker 重验纯 `view-text → I32` 形状，装载实际 DLL，记录 provider 读集。native 对象服务在批准的无全局状态模块中为外部调用发射显式导入，SDK 在链接和部署阶段供给相应库。实际证据覆盖含 NUL 的 9 字节 F0 和 SQLite 事务回滚；有状态的 SQLite 帧在 CT 准入拒绝。

## 目标与范围

- 冻结首个有界 Windows x64 候选 profile 的域/版本/符号/descriptor/类型
  布局/调用约定/ownership/错误与 runtime 最小服务（见
  [windows-x64-v01.md](windows-x64-v01.md)）。
- 独立编译双方真实 COFF 对象、三腿互调与缓存/conformance 基准
  （见 [conformance-cache.md](conformance-cache.md)）。
- **共享接口事实与标量 ABI 桥（CA-D1，PLAN-937）**：backend-free 中立
  模型（`crates/foreign-contract`）+ 双真实消费者（native typed 发射/
  准入与 A2C 标量导出 wrapper）+ 桥层增量/恢复——现状合同见
  [shared-interface-and-scalar-bridge.md](shared-interface-and-scalar-bridge.md)。
  797 candidate/descriptor3 原支持面与拒绝面不变；桥是其上的新入口，
  不是新的 ABI 版本。
- 不做：完整 AutoABI 所有类型/平台、C header importer、Rust shim 产品、
  variadic/bitfield/union/C++ ABI、DLL loader/热重载、跨线程 callback。

## 域与版本分层

1. ABI 域 `autoabi`——与 774 `probes/data-resources` 的内部 ABI-A–E
   **无兼容关系**，禁止"两者可互换"表述（分域声明见
   [auto-ac/data-resource-contract.md](../auto-ac/data-resource-contract.md)）。
2. target/profile：`autoabi.win-x64.v0.1-candidate`（本目录登记的
   有限 profile；PLAN-797 经独立 review R1–R17 + merge 门禁后冻结）。
3. 接口 revision = descriptor canonical fingerprint（blake3）。
4. runtime 服务表版本（descriptor `RuntimeReqs`）。
5. 语义 schema 版本（真实 `ac-sema-contract` 内容版本；本计划消费
   只读，见 [auto-semantics/semantic-contract.md](../auto-semantics/semantic-contract.md)）。

五者分开存在；任一错配在调用前拒绝，native 被调次数 0。

## 支持边界（v0.1 有限 profile）

| 面 | 值 |
|---|---|
| 声明源 | 受限 declaration IR（**非** Auto 源码 parser 支持面） |
| C 工具 | 可定位 MSVC cl.exe 独立编译；缺工具 = infra 阻断，禁止 Rust repr(C) 伪通过 |
| 拒绝面 | 按值聚合、variadic、bitfield、任意 union、C++ ABI、异常/unwind 穿界、跨线程持久 callback、热重载/DLL 事务、跨域自动转发 |

拒绝面是有限 profile 支持表，不是永久删去战略。

## 模块清单

| 模块 | 职责 | 状态 |
|---|---|---|
| descriptor | 机器可读调用前边界（`autoabi.descriptor/3`，canonical JSON + blake3 指纹；出参列表/handle 归属/callback ctx/record mut-out 一等形态；C provider 描述与独立 header 原型逐项对照） | active |
| layout | 两阶段布局引擎（size 记忆化 + 精确表示字节/索引/递归态预算门 + 单向量物化）；ABI-L0 缓存 | active |
| validate | 调用前 admission（12 维拒绝矩阵，native 计数 0） | active |
| emit/build/link | Cranelift 声明 IR→COFF；ac-core link 工具复用 | active |
| cache | ABI-O1 对象层：观测依赖闭包 + 候选位置全集适用域 + 代际键 | active |
| worker | `abiworker/1` 受限执行半体（Job containment、收据化 GC、产物预算） | active |
| cside | 独立审定的 C 参考 provider/consumer（真实 cl 编译对拍） | active |

## 历史与 ADR

- 计划过程记录：`docs/plans/archive/797-autoabi-v01-bidirectional-probe.md`（R1–R17 完整复审链）。
- 关键裁定的理由（为什么不扩大、为什么候选而非发布）见该计划 §5 与
  freeze proposal `docs/reports/plan797/freeze-proposal.md`。


## PLAN-938 增量：有限 source import 与支持矩阵（reviewed）

- 新入口：受检有限 foreign 标量调用（见
  [checked-source-foreign-calls.md](checked-source-foreign-calls.md)）——普通
  Auto 源 + 独立 typed manifest；不升公共 ABI 版本。
- 支持矩阵如实：native（共享 MIR 直调）与 C（HIR 薄 call）已支持；AV/A2R 受控
  具名拒。SDK/MSVC 闭包进程级解析复用（用户 2026-11-07 裁定）：override 键控
  一次解析、每请求仅元数据记账；identity/fingerprint 材料不变。

## PLAN-939 增量：有限资源/句柄/同步回调桥（reviewed）

- 新入口：受检有限 foreign 资源调用与导出（现状合同见
  [resource-and-callback-bridge.md](resource-and-callback-bridge.md)）——
  buffer view/record const-mut-out/opaque handle/同步 callback 接到双真实
  消费者；资源分析唯一权威在 core verifier，后端只消费投影。
- 交付方向矩阵如实：NI/CI=S01..S06 全绿；CE=S01/S02（bridge 臂；certify
  臂=D-960-1 后继）；TP=S07/S05/S06 原宽形态；797 原公开形态逐条有位。
  真实残余见 KNOWN-DEBT D-939-CE-1/D-939-AX-1/D-939-PERF-1——不冒通用
  FFI/M1 通过。

## 2026-12-08 增量：ACE FFI 能力差距审计与补全路线

- 截至 `PLAN-1301` / `PLAN-1302`，`use.c` / `use.rs` 在语言 ABI 层面仍停留在早期 F0 固定 `ForeignCallable` 枚举（缺通用多参数、缺拥有权 `str`/`Bytes` 返回、缺 `i64`/`u64`/`f32`/`f64`/`void`、`repr(C)` struct/enum、RAII 句柄、零注释导入等）。
- 十项语言能力缺口现状审计见 [ACE FFI 语言能力差距审计](ffi-capability-gap-audit.md)；后续三阶段（`FFI-1` ～ `FFI-3`）演进规划见 [ACE FFI 能力补全路线图](../../design/strategy/ace-ffi-completion-roadmap.md)。
