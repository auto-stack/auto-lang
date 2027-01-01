# AAC 原生对象与 CT 执行服务

PLAN-1051 在 Windows x64 MSVC 上交付 AAC 的机器后端和 AV 编译时执行接缝。Auto 前端拥有源码语义、实例化、HIR→MIR、CT 编排与发布。服务消费已定型的 Typed MIR，以 ABC 编码传入，另带全局表和初始化序列。Rust 侧负责消费端重验、Cranelift 对象发射、AV 执行和显式运行库。

## Windows 传输与身份

一次请求由 Windows Job 隔离的 worker 执行。`ace-aac-bridge --exchange <绝对请求路径> <绝对响应路径>` 是 Auto 客户端的入口，Rust SDK 也可通过 `Client` 调用。AQ01 请求、AR01 响应均由 4 字节 magic、两个小端 u32 长度、32 字节 BLAKE3、UTF-8 JSON 元数据和二进制载荷组成。摘要覆盖两个长度及精确的元数据和载荷字节。读入先验证长度再分配。每次只接受一帧。

请求带 16 字节 ID 和源码、grammar、pass、stdlib、依赖摘要，以及 build、host、target、执行域和 ABI。消费端校验支持的目标与类型，依据闭包 profile 重建逻辑 MIR 身份并复验类型、所有权、引用和声明能力。初始化函数只能由启动序列调用。`GlobalSet` 的结果槽为 i32。序列化的 Checked 标志没有授权含义。

父进程检查响应 ID、请求摘要、结果种类及载荷。对象按单元及启动对象返回，每个分段带长度、摘要和导入。文件交换以同目录暂存后原子发布，已有响应保留。Auto 客户端核对帧摘要和请求绑定，提供 i32 CT 值读取，并清理请求和响应文件。

| 维度 | 上限 |
|---|---|
| 整请求 / JSON 元数据 | 8 MiB / 64 KiB（PLAN-1143，2026-12-06 用户裁定：自举编译器自身的 ABC 超过 4 MiB，上限由 4 MiB 上调） |
| 整响应 / 单 COFF / stderr | 64 MiB / 16 MiB / 64 KiB |
| 机器请求墙钟 | 调用方剩余预算，至多 5 s |
| CT 请求墙钟 | 调用方现有 CT root 剩余预算，至多 10 s |

超时及超限、取消、准入与语言错误、外部工具故障各有分类。进程树清理结束后才报告可恢复的取消或期限结果。外部链接和运行由调用方显式进行。

## Windows 已验证的服务范围

| 服务 | 当前范围 |
|---|---|
| `native_objects` | 共享 Cranelift 产生 Windows COFF，支持标量全局及显式初始化。已有文本运行库保持独立。获批准的 967 外部调用走无全局状态的对象模块。 |
| `native_collections` | 共享运行时执行动态值、对象与带所有权的全局 cell；成功退出和 trap 均清理注册的全局 frame。 |
| `native_scheduler` | 共享调度器处理标量和 owned 文本，支持受检的 Windows 内存、文件和 TCP 组合。该 ABI 当前要求无程序全局及初始化序列。详见[原生调度](native-async-scheduler.md)。 |
| `compile_time` | AV 执行受检闭包，返回 typed 值、读集及资源情况。普通 CT 无环境 I/O；显式批准的纯 967 `view-text → I32` 可在隔离 worker 内执行。 |

外部 provider 由 SDK 启动器提供 `ACE_AAC_FOREIGN_CONFIG` 的绝对路径及 `ACE_AAC_FOREIGN_CONFIG_BLAKE3` 的十六进制摘要。两个值须成对配置。请求只能用摘要选择已安装 provider。worker 独立复验声明、域、库内容与可调用形状。SQLite 等有状态 provider 走真实 native 显式导入，CT 拒绝其状态帧。详见 [AutoABI](../auto-abi/project.md)。

这是 [AAC 阶段合同](aac-baseline-and-subject.md)的一项 Windows 交付。1044 的 41 条 required CL 与已有 Linux/其他 host deferred 行继续按原归属验收。1053 保完整 Gen1，1054 保代际认证，1068 保 M2 三端最终收口。

## PLAN-1252 Gen1 C/Rust FFI 准入与 Python 边界（2026-12-07）

- **Gen1 Worker 外部准入**：`gen1-worker.rs` 通过 `ForeignConfig`、`AAC1047_FOREIGN_PATH` 与 `AAC1047_FOREIGN_AUTHORITY`（BLAKE3 摘要校验）签发 `ForeignPermit`；`ace-aac-bridge` 经 `verify_abc_native_foreign` → `emit_foreign_unit_coff` 生成 COFF 单元，父进程显式链接导入 `.lib` 并将对应 `.dll` 暂存到产出的 PE 同目录。
- **Provider 解析与负控**：经 `ACE_AV_PROVIDER_ROOT` 解析由 `prepare-av-providers` / `load_provider_for_native` 生成的预处理闭包（`f0_text`、`parity1093_c`）；集成测试 `plan1252_t06_foreign_providers_and_controls` 覆盖正例与 4 项负控（缺少 `foreign.scalar`、裸 C 头文件 `use.c <string.h>`、缺失 provider root、被篡改的 DLL 摘要）。
- **Python 边界映射**：`ac_gen1.rs` 将 `gen1.scope.foreign-python` 映射为具名边界 `AC-SCOPE-PYTHON`（`ffi`，owner `PLAN-1164`），与 AV/A2PY 车道职责对齐。

## Spark Linux ARM64 的本机服务（PLAN-1406）

[复建命令和范围](../../plans/archive/1406-m35-spark-aac-native.md)适用于 aarch64-unknown-linux-gnu。AQ01/AR01 的长度、摘要、请求绑定、源码身份、ABC 及能力重验与上述服务相同。Client 每次请求启动一个独立进程，通过受限管道或受检的文件交换调用，按进程树回收。服务只接受本机 build、host、target 三元组同时匹配的请求。

| 接口 | ABI 和执行域 | 本机可依赖的结果 |
|---|---|---|
| Domains::spark(CompileTime) | av-value/1，hosted-av | AV 重验后执行闭包，含初始化序列。可读取 i32 和资源事实。指令耗尽、期限和进程取消各有诊断，下一请求独立执行。 |
| Domains::spark(NativeObjects) | aapcs64/priv-i32-bool-v1，native-object | options.lang_nonce 须非零。无模块状态、无宿主导入、槽为 i32 或 bool、入口 () → i32 的纯标量闭包。返回 ARM64 ELF 可重定位单元、启动支持、陷阱和宽退出报告对象、ac_start 包装及 runtime=none。调用方显式链接。 |

本机拒绝把 Windows 域、错 ABI、外部 provider 或集合、宿主集合与调度器服务请求送入这些执行器。拒绝保留具名错误，不隐式切换。S3d 运行库可支撑 Auto 的 Host 客户端，未由此开放 Gen1 集合输出。静态链接、装载与重定位检查沿用 [ARM64 平台](linux-native-platform.md)。

### Spark 上的 Gen1 最小调用

显式以 ACE_PREPARE_GEN1_COMPILE_ONLY=1 调用 prepare-gen1。由 Gen0 对 Auto 语义驱动和编译模块作 A2R 制备，使用本机 rustc 生成编译器。原目录命名中的 .exe 后缀保留。编译器、worker、Bridge 为 ARM64 宿主 ELF，读取工具前校验机型、清单和摘要，Windows 的 PE 归一化不接受 ELF。worker 只接单源，Auto 驱动将报告、ABC 和全局描述写入独占工作目录。桥消费 ABC 发射对象，LLD 链接无动态依赖的 ELF，worker 校验后从封存描述符执行。窄退出值直接读取，宽值报告同时核 nonce 与 OS 低字节，算术陷阱另验原因。请求结束清理暂存。源码错误、制备失配和服务拒绝分开报告。

此入口不提供 Windows 的整树启动映像、外部库加载、后继代编译或完整认证。[原认证基线](aac-certification.md)继续有效。

## PLAN-1443 AACE 工程检查会话与结果持有期（研发线 `aace-dev`）

本节仅记录 M5 研发线 `aace-dev` 在 Spark Linux ARM64 已交付的 Auto 检查会话；不改变产品入口、M3/M3.5 候选、Windows/Aunix 行为或跨进程协议。后续 AGE/LSP 服务化与 1440 进程化接入另案验收；跨端适用项交 M8.5。

- **入口与容器边界**：`aac/driver/check_session.at` 是唯一会话实现，只经公开操作和 `session_stats` 报告访问结果；调用方不取得底层行、源码或槽位句柄。会话状态与结果缓冲分开存放，结果行沿用 1431 的 9 列 `[stage, code, source_id, raw_start, raw_end, ast_row, flags, 0, 0]`，同时保存工程文件身份表与原始字节，以 `render_result` 从结果自己的字节缓冲回读 `[<原始切片>]`；不解析 `diagnostic_report`，也不从消息猜位置。
- **状态表**：`session_open`（绑定会话键与实现标识，签发永不复用的会话令牌）→ `session_submit`（绑定会话令牌 + 单调请求序号、入口名/入口状态、全部打开文档版本与打开纪元、配置、真实前端身份，生成快照键）→ `session_complete` / `session_cancel` → `session_hold` / `session_read_current` / `session_read_hold` → `session_release` / `session_reset` / `session_close`；`session_world_reset` 清空活动存储但保留令牌与代次计数器。
- **请求代与准入**：完成时先核会话令牌、实现标识、当前请求序号（同快照反序完成时较旧请求返回 `13 stale-request`），并核对请求保存的入口名与当前入口名（两文档同 `<version>:<epoch>` 时切换入口也按 `1 stale-version` 拒绝，空当前入口名按 `6 unknown-identity`），再按 `admit_result` 对**当前**快照核入口版本/重开、全部文档变化、配置与前端身份；取消返回 `5`。未获准、工具失败（非 `PUBLISH`/`CHECK syntax|bind|typecheck|event`，如 `CHECK MODULE_ERR`；PLAN-1458 起组件配置的 `CHECK event` 与 `check_response.outcome_status` 一致按诊断结果发布）和各拒绝均不改写上一版；只有干净的零诊断 `PUBLISH` 才发布清空，诊断结果零行按 `16 bad-result` 拒绝，避免误清空。
- **可读性与发布状态表**：

| 状态 | 新持有 | 会话当前结果读取 | 已显式持有读取 | 当前请求发布 / 清空 |
|---|---|---|---|---|
| 打开-空闲（有结果） | 允许 | 可读 | 可读 | 允许 |
| 打开-检查中（重检） | 拒绝（`-7`） | 上一版保持可读 | 可读 | 仅当前请求序号；旧请求 `13` |
| 已关闭 | 拒绝（`-6`；旧令牌未知时 `-5`） | 拒绝（`11`） | 最后释放前可读 | 拒绝（`11`） |
| 重置后（无结果） | 拒绝（`-7`） | 拒绝（`24`） | 可读 | 需先有新请求完成 |
| 结果最后释放 | 无对象可持有 | 无结果 | 旧凭据 `22`/`20` | 槽复用以新代次隔离 |

- **持有与释放**：每份 `session_hold` 签发独立凭据并递增结果引用计数；重新检查中与关闭后拒绝新持有，已显式持有的只读结果在最后释放前仍可读，关闭/重置只释放会话发布引用。重复释放返回 `22`；已释放凭据的读取或再次释放返回 `22`；跨会话释放返回 `21`；陈旧/未知凭据返回 `20`；错误实现标识不能接管、读取、完成或持有已有会话（`-1`/`12`）。最后一次释放清除结果槽的元数据、长度与标签，旧凭据永久失效；槽复用使用新的全局结果代次，旧凭据读不到也不能释放新对象。
- **限制与具名拒绝**：4 个会话槽、4 个活动结果槽、8 个持有槽；每个结果最多 32 条诊断行、8 个文件、4096 源码字节。会话槽或持有槽耗尽返回 `err_capacity (-4)`；活动结果槽耗尽返回 `refused_capacity (17)`；结果内容越界（行数/文件数/字节数）、行定位不合法、诊断结果零行或干净结果带非零行返回 `refused_bad_result (16)`；空会话键/实现/入口/配置/前端/清单在打开或提交时返回 `err_invalid_identity (-3)`，完成时未知/空身份按 `admit_result` 的 `6` 拒绝。均不截断结果。会话/持有令牌与结果代次单调递增，关闭、重置、世界重置均不回绕复用。
- **工程检查会话入口（PLAN-1458，2026-12-25）**：`aac/driver/project_session.at` 在同一状态表上接真实多次工程检查：`submit` 登记请求代，`complete` 用结果快照跑与 1440 单次入口同一个 `project_check`，再经 `session_complete` 准入后才原子发布或清空；被检用户程序从不执行（只有 parse/bind/typecheck）。连接模块在每次提交/完成时逐项复核完整请求身份（request/package/entry/config/frontend/inventory/versions/epochs）与**工程全量字节**（结果快照、已提交请求、当前打开文档三方按清单逐文件 blake3）：同版本同打开代而字节不同返回 `18`，结果帧身份或字节与已提交请求不符返回 `19`，两者均保留上一版。进程化入口 `tests/aac-syntax/examples/m5-project-session.rs` 以 `M5PS/1` 长驻成帧（与 `M4PC/1` 同语法、magic 不同），`rejected` 在物化前按名拒绝（含 `config-unknown`/`config-mismatch`/`frontend-unknown`），`ok` 载荷以 `rc`/`seq`/`applied`/`publish`/`---check---` 报告会话层结果与逐文件发布计数（`0` 即清空），宿主只做帧读写、私有快照、启动已制备驱动与见证（`executed`、`stats`）。同一未保存工程经单次与会话两入口得到逐字段相同的诊断与清空集；编辑器据 `rc 0` 且 `applied 1` 区分"空诊断（已清空）"与"结果不可用（拒绝、工具失败、取消、过期代，上一版保持）"。命令、帧、返回码与持有规则见 [M5 工程检查会话入口](../../guides/m5-project-session.md)。未接入 LSP/AGE/组件宿主，未改 UI 或工具选择，未重建 Gen1 构建模式，未在 Windows/Aunix 运行。
- **后续跨进程映射**：本节不承诺线程安全、跨进程指针或槽位布局。若未来移出同进程，会话/请求/结果/持有必须作为显式值重新识别，接收端重新核对会话绑定、请求代次、当前快照、实现标识、引用计数与最终释放；未知、过期、跨会话或错实现的值 fail-closed，不得沿用进程内槽位含义。
- **已验证范围与调用者**：仅 Spark Linux ARM64，经生成 `aac` 包真实 `project_check` 结果在 AV 上验证（`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 的 V-01～V-03 用例）。会话入口另经 `tests/aac-syntax/examples/m5-project-session.rs` 的 V-01～V-05 与单次入口 `m4-project-check.rs` 对照验证（含 PLAN-1454 组件配置的事件诊断、持有、乱序、取消与两个独立进程复现）。未实现编辑器宿主、AGE 或 LSP 实际接入；这些消费方沿用本节状态表与拒绝分类。`master` 产品线不受本节影响。

## 可验证的调用方向与依赖类别（PLAN-1441，2026-12-24）

本节取代此前只以文字描述的局部服务约束。拆分或移除一个模块前，先在同一提交与选项下定位它的真实调用和隐式装配；无法解析或缺少来源的边记为缺口，不得解释为无依赖。

**三类来源分别计算，再按包 ID、装配模块名和具名调用点连接。**

| 来源 | 取自 | 保留的条件 |
|---|---|---|
| Cargo 依赖 | `cargo metadata --offline --locked` 的声明条件与解析边；`cargo tree --offline --locked -p ace-source-cte -e normal` 独立对照 | 依赖类别 normal、build、dev；可选；启用特性；目标 cfg。声明但未启用的项单列 |
| Auto 装配 | 真实 `prepare-m4-profile` 输出，经既有严格重开后走真实 AV 绑定；另以独立文本扫描读 `use`，排除注释和字符串 | 九模块清单与摘要、逐模块导入、函数级实际直接调用；外部注入、缺项、重名、未支持的导入形式分别记录 |
| 调用点 | [调用点清单](../../guides/aace-module-dependencies.md) 中逐条对源码核对的条目 | 类别（生成、项目检查、语义查询、编译期调度、执行、结果准入）、方向、线、归属、适用范围 |

**依赖类别。** normal 与 build 类边构成产品的构建和运行闭包。只在 dev 类可达、且由根的 dev 边进入的包是测试依赖，不计产品运行必需。调用点的归属分为参考工具、验证依赖、运行必需和待判；标为待判的调用点在补到实际调用证据前不得标为可移除。

**调用方向。** 下列方向取自各清单已写明的约束，对全部依赖类别生效。

| 规则 | 起点 | 不得到达 | 出处 |
|---|---|---|---|
| L01 | `ace-source-cte` | `ace-av` | `crates/source-cte/Cargo.toml` |
| L02 | `ace-source-cte` | `ace-native`、`ace-comptime*` 探针包 | 同上 |
| L03 | `ace-source-query` | `ace-source-cte`、`ace-av`、`ace-native`、`ace-lowering`、`ace-abi`、`ace-a2x-*` | `crates/source-query/Cargo.toml` |
| L04 | `auto-host-runtime` | `auto-lang-ace-host` | `crates/auto-host-runtime/Cargo.toml` |

**检查命令。** `python3 scripts/aace-module-dependencies.py --assembled <config>=<dir> --check`，用例在 `scripts/test_aace_module_dependencies.py`。违反方向时输出起点、终点、带依赖类别的具体路径和出处，退出码为 1。解析器拒绝的图（例如环）原样转述解析器的报错，同样按 1 计，不得记为无依赖。清单条目在源码中找不到时记为过期映射。

Auto 侧跨到 Rust 只有 `use std.<模块>.<符号>` 的注入和经 `app.client.exchange` 启动 `aac-bridge` 两类。实现选择的透传入口是宿主拼装的 `main`、`project_check` 和 `client`。本节及命令在 Spark Linux ARM64 的研发线 `aace-dev` 上验收；其他平台只核声明和依赖方向，平台专属项交 M8.5。

### PLAN-1447 Gen1 预制缓存、组件复核与强制冷建（2026-12-24）

Spark compile-only 的原命令与未启用缓存行为保留。新增显式专树缓存根（`--cache-dir <绝对目录>`）与强制冷建（`--cold`）。最终编译器按完整输入键复用：有序模块名与内容、驱动、标准库、装配参数、锁、Gen0/生成器可执行身份、后端及版本、宿主目标、rustc 与链接器身份和有效参数、运行库与格式版本；每轮输出目录、缓存根和生成/增量位置不进入键。rustc 增量目录按工具、ABI、代码生成选项和专树隔离，允许兼容源码编辑沿用同一兼容目录；目录存在本身不算有效命中。强制冷建忽略命中并关闭共享增量目录。

每次校验编译器、Worker、Bridge 的 ARM64 Linux ELF 身份与内容（含程序段/节表完整性，拒绝错架构与截断件），分别绑定工具摘要与所需协议；组件变化时复核兼容性并重写本轮 `tools.manifest`，编译器仍可复用。完整验证后才原子发布 `compile.manifest` 和配套工具，历史清单前缀与读取方式保留。相同键的并发写入须协调；失配、损坏、取消和写入失败均不得发布半套工具或破坏上一良品；坏条目有据可查地拒用并可在同一路径重新冷建。显式缓存根与 `ACE_PREPARE_GEN1_RUSTC_INCR` 同时指定时必须解析到同一缓存增量根，冲突拒绝并记录。缓存范围只限 A2R 编译入口；本案不增加公开模式，直接 AC 的 `debug` 与优化版 `release` 的接入、身份准入和跨模式隔离归 PLAN-1449。原参数对照独立保存，不能被优化版 `release` 命中。

<a id="plan-1449-gen1-debug-与-release-构建模式真实消费与同源差分2026-12-24"></a>
### PLAN-1449 Gen1 debug 与 release 构建模式、真实消费与同源差分（2026-12-24）

**变更摘要。** 本节将 Spark compile-only 的制备入口由 1447 的原 A2R 单路参数过渡为仅两种公开构建模式，并收口真实消费、同源差分与回退边界；不改变非 Spark legacy 行为、产品 M5 实现选择、M7 自举或 M8/M8.5 接管。详见指南 [`docs/guides/gen1-build-modes.md`](../../guides/gen1-build-modes.md)。

- **仅两种公开模式与默认选择**：`prepare-gen1 [--mode debug|release] [--cache-dir <绝对目录>] [--cold] <新绝对目录>`。Spark 省略 `--mode` 等同显式 `debug`，其余输入相同即可复用同一缓存键（实测同键 `d13ae104…`，命中 `total_ms=161`）。未知模式（含 `fast`/`dev`/`baseline` 等）、重复/冲突 `--mode`、缺值、未知选项与缺工具直接报错且不创建输出目录。`debug` 为直接 AC → 受检 MIR → Cranelift → ARM64 ELF（不调用 A2R/rustc；需 `ACE_LINUX_ELF_LINKER`）；`release` 为 A2R → rustc/LLVM（固定实测 `opt-level=3`，保留 `-C debug-assertions=yes -C overflow-checks=yes` 与既有 ABI/资源/陷阱约束）。`debug` 始终 `IncrementalPolicy::Disabled` 并忽略 rustc 增量环境变量；仅 `release` 使用 1447 隔离的 rustc 增量目录。
- **清单 v3 与真实后端绑定**：`compile.manifest` 升级为 `format=gen1-compile-manifest/3`，保留旧读取前缀并绑定生效 `mode`、实际 `compile_path`（`direct-ac`/`a2r`）、`codegen_backend`（`cranelift`/`rustc-llvm`）、`backend`/`purpose=gen1-compile-entry`、源码与标准库闭包指纹、目标/ABI、`linker_identity`、`rustc_identity_digest`、有效参数与 `key`，并分别记录 `frontend`、产品实现选择轴（`independent-m5-ace-impl`）与 `execution_target`。收据同字段并含按模式的 `skipped_stages`、`generation_details`（真实阶段与 `rustc_invoked`/`a2r_invoked`；命中轮顶层无该字段，产出轮明细在 `produced_by.generation_details`）；`tools.manifest` 追加 `mode`/`compile_path`/`codegen_backend`/`compiler_key`。旧格式/两行清单与 `baseline-a2r` 不能冒充任一公开模式。
- **缓存隔离与失效**：完整编译器键包含模式、生成路径、代码生成后端、目标/ABI、前端/实现/执行目标、源码闭包、运行库、制备器/链接器/rustc 身份与有效参数；条目收据另核对模式、路径/后端/轴与有效参数一致性；`debug` 与 `release` 同根缓存互不命中（实测键 `d13ae104…` vs `182c1f89…`）。改变链接器身份、运行库字节、opt-level 或源码闭包均换键冷建；恢复原输入回原键命中。仅替换 Bridge/Worker 不换编译器键，每轮重新校验并重写 `tools.manifest`。缓存条目失配/损坏在查键时记 `cache_refusals`、隔离至 `<cache>/quarantine/` 并重建；缺失/截断/错协议工具在构建前拒绝；同键并发、取消、写入失败不发布半套输出且保留上一良品。
- **消费准入与预期模式**：编译器、Worker、Bridge、`admit_compile_from` 及经其消费的 `gen1-worker`/`gen-next` 在启动前核对 v3 模式、路径/后端/作用/目标/ABI、源码指纹、ELF 机型/摘要、`preparation.receipt.json` 全部绑定字段（含 frontend/implementation/execution_target/有效参数）、固定 `opt-level=3`/断言/溢出约束与 `tools.manifest` 模式/键/协议/工具摘要；`debug` 不得记录 rustc 代码生成参数。跨进程 Worker 可在请求中以 `mode` 声明预期模式。1482 起进程内只复用路径，每次重新准入；`ACE_GEN1_MODE` 指定时强制匹配。`aac-cert` 的 `evaluate` 与 `emit-cs --gen gen1` 均要求 v3+`release` 全链准入并显式拒绝 `debug`/`baseline-a2r`/旧两行清单（`debug` 不授予自举认证资格；Gen2/Gen3 保持原读写）。`m4_checked_events` 为不依赖 Gen1 套件的直接读取者，独立核 v3、公开模式、路径/后端/purpose/目标/ABI 与可执行件摘要。1482 起对新增原生件另核生产收据，实验件另核调用方预期。
- **对照隔离与回退**：同版同工具、1406 原参数（不显式 opt-level）的冷建只保留在独立入口 `prepare-gen1-baseline`，清单 `mode=baseline-a2r`、`comparison_only=true`，只用于对照比较，不是公开模式、不被正常消费者接纳、不得作为失败回退。失败/取消后恢复只允许显式选择上一良品目录或重新制备（记录首次失败，不用回退结果覆盖）；不自动切模式或换后端。
- **同源差分与实测结论**：两模式与对照侧对固定输入先对独立预期（报告、阶段、原位置、受检 HIR、ABC 字节、AV 值、退出通道）再互比，并用 `mode_diff` 预列非语义忽略字段（路径/准备键/时间/提交/ELF 哈希等）做位置偏移、错 ABC、错结果与报告差异的变异控制。`debug` 生成阶段无 rustc/A2R 实测、`release` 实测调用 A2R 与 `rustc -C opt-level=3`；两模式与对照对 `14/257/43/17/42/missing_name`、Worker/Bridge 执行与 V-05 事件/spec 形参一致。优化 release 制备器下 `debug` 冷建 17.9–22.1s（部分 ≤20s、未稳定达标）、`release` 66.3–69.0s（差约 49s，rustc 57–60s 为主）、无变命中均 0.16–0.17s（达标）、单模块编辑 debug 20.5–25.4s / release 62.6–71.5s（5–10s 目标未达）；编译器纯编译 release 比对照快约 9.5–10 倍、debug 慢约 3 倍，Worker 固定开销约 1.7–1.8s/请求主导单例端到端。默认保留 `debug`，复杂/性能验证显式 `release`；不按用例大小自动切换。M4 集中签收与 V-05 冻结重放仍按路线记录，M7 三代固定点与 M8/M8.5 边界不变。

### PLAN-1482 Spark Gen1 函数配置与制备件身份

本节补充 1449 的直接 AC 路径。模式仍为 `debug` 和 `release`。RACE 仍是产品默认。实验配置只影响 Spark Linux ARM64 的 Gen1 函数对象，启动包装、平台 shim、预制库和用户程序的 Bridge 各按原生产路径处理。原始降级、授权、单元与接口准入、ABI 和预算继续生效。

- 直接 AC 在查缓存前按准许列表规范化 `AAC1448_REQUEST_CAPS`。未知项拒绝。缩权换键，缺必需权限须由原授权链拒绝。实际请求、授权和导入随生产记录保留。对每个函数检查 ObjectModule 实际 ISA 的目标、调用约定、共享选项和特性，逐项比对冻结身份。接口错配、读回缺失或重复均在发布前失败。制备器记录有序符号、读回数与摘要，直接 AC 保持空 rustc 参数。
- 新普通 debug 用 v3、`ac1-` 键和默认 `none + backtracking`。实验专用子命令只制备 debug，使用首行 `exp1:<源码指纹>`、`format=gen1-compile-experiment/1` 和 `exp1-` 键。两域独立绑定目标、CPU 特性、ABI、有效选项、Cranelift 与 regalloc2 版本、预算、权限、关闭的中端及版本和参数。额外字段 `native_id` 绑定请求，`native_proof` 绑定键、ELF、请求和实际生产明细。历史 v3 只按普通合同准入，禁止剥离新身份后回退。命中核对原生产收据，单换 Worker/Bridge 只重验当轮工具。坏缓存隔离后重建。
- 实验驱动从明确请求与内存中的制备结果取得独立预期，在产出目录之外保存。通过 `ACE_GEN1_EXPERIMENT_EXPECT` 传递配置摘要、键、ELF 摘要以及两份清单和收据的摘要。未提供或不匹配均不得执行实验件。每次实际消费前重验当前文件，即使前一次在同一路径成功或失败。事件读取者独立核原生收据、热命中原生产身份与当前权限。新原生件还须匹配工具清单里的编译器键和模式字段。历史路径遇到冲突键同样拒绝。实验入口在外层另行核全链。普通 `admit_compile_from*`、`admit_producer_entry`、`gen-next` 保持正式准入。`aac-cert evaluate` 和 `emit-cs --gen gen1` 仍仅接受合规 v3 release。生成参数必须与固定向量一致。

见[制备与复验](../../guides/gen1-build-modes.md#spark-identity)、[原生配置](../../../crates/native/src/gen1_codegen.rs)、[制备与消费](../../../tests/aac-gen1/src/native_identity.rs)及[事件侧核对](../../../tests/aac-syntax/src/gen1_native_record.rs)。

<a id="plan-1463-spark-ct-entry"></a>
### PLAN-1463 Spark Auto CT 入口的本机域选择与真实验证边界（2026-12-25）

- **本机 CT 域的可信来源**：`aac/host/cte-entry/invoke.at` 的 `invoke_ct` 不再硬编码 Windows 三元组，也不允许运行时调用方注入或覆盖域字段；改为在装配期通过 `#in sys is current` 由可信宿主 `PackageAssemblyContext` 的 `TargetOs` 静态绑定同目录域模块：`Windows` 绑定 `aac/host/cte-entry/ct_domains_win.at`（保留 `x86_64-pc-windows-msvc` 三元组、`av-value/1`、`hosted-av`，与 `Domains::windows(Mode::CompileTime)` 一致），`Linux` 绑定 `aac/host/cte-entry/ct_domains_lnx.at`（`aarch64-unknown-linux-gnu` 三元组、`av-value/1`、`hosted-av`，与 `Domains::spark(Mode::CompileTime)` 一致）。直接嵌入 `invoke.at` 的装配点（`tests/aac-gen1/src/lib.rs`、`tests/aac-syntax/src/native.rs` 与 Spark ELF 集成测试）显式携带两份平台域模块。
- **拒绝条件与失败分类（fail-closed）**：未受支持的目标（如 `TargetOs::Macos`）或缺少对应平台域模块时在装配/编译期失败，不静默回退到另一平台。桥侧 `execution::run` 域准入与协议不放宽：任一单变量篡改 `build`/`host`/`target`/`abi`/`execution` 仍返回 `bridge.domains`（`CtResult.status = 1` 且带校验过的 `AR01` 失败帧，与传输错误 `status < 0` 或非 1 进程退出码区分）；空 `owner` 或错配 `mir_schema` 返回 `bridge.mir-identity`；`AR01` 的 `id`/`request_hash` 或 BLAKE3 校验失配返回 `-4`；返回值类型与 `expected` 不符返回 `-6`；期限过期或 `> 10000 ms` 返回 `-3`；含非法字符的 64 字符 pin、错误长度 pin 或非法 `expected` 在本地返回 `-6` 且不启动桥进程；预置 `request_path`/`response_path` 冲突返回 `-2` 且不覆盖、不误删已有文件；不因失败重试换轨。
- **真实验证范围与 M6 服务边界**：在 Spark Linux ARM64 上以独立原生 ARM64 ELF 探针（`crates/aac-bridge/tests/m5_spark_ct_entry.rs` + `driver.at`）实测真实 `invoke_ct → exchange → spawn5 → ace-aac-bridge --exchange`，消费无能力、无全局初始化的合法 `MirModule::new_data`（`app.main`、`auto.mir.av-data/1`，离线 AV 独立期望 `42`），核对直连与透明观测两路 `AQ01`/`AR01` 帧关联、自建文件清理及 `MN-COLL` 零泄漏（`allocs == frees > 0`），并核对两模式 Gen1 重建、旧缓存失效与 `ace-aac-gen1` + `ace-aac-bridge` 固定组。Windows 实机执行、Aunix 与正式产品替换仍归 M8.5；`ace-aac-bridge` 与 AV CT 执行器继续作为 M6 保留的受限 Rust 本地服务。

<a id="plan-1464-semantic-modules"></a>
### PLAN-1464 生成前端适配层与语义树最小模块边界（2026-12-25）

- **严格重开前置与发布合同不变**：消费生成前端适配层（层 F）或语义树（层 T）前，必须先从磁盘经公开入口 `m4_profiles::reopen_assembled_profile` 严格重开完整九模块装配目录与 `manifest.json`，逐文件核对来源、SHA-256 与预期配置；其中 `semantic_frontend.at` 必须来自生成适配层（`tests/aac-syntax/aace_generated_frontend.at`），不得误取手写同名实现（`aac/semantics/semantic_frontend.at`）。最小集合 F 与 T 仅在完整包核准之后从内存按模块名选取，**仅供独立边界核验，不替代九模块发布合同，也不放松 `profile_identity` 与 `manifest.json` 校验**。
- **层 F（`semantic_frontend` 最小闭环）**：闭包恰含 7 个模块（`paged`、`aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_lexer`、`aace_gen_parser`、`aace_gen_ast`、`semantic_frontend`），闭包外驱动仅导入 `app.paged` 与 `app.semantic_frontend`；**0 个外部 `std.*` 依赖**，不含 `semantic_tree` 与 `profile_identity`。`aac` 与 `auto-plain` 两档实测均为 14 条跨模块直接调用（`semantic_frontend` 直接调用 `paged`、`aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_ast`，经 `aace_gen_ast` 间接调用 `aace_gen_parser`；入口可达符号 `aac=1915` / `auto-plain=1285`）。可独立执行 `frontend_parse_semantic_source` 及字段、规则、角色字典查询，区分合法空角色（0 角色行但 `domain_map_hash`/角色表完整）与缺表，并在合法输入与非法语法诊断上与人工预期及完整九模块装配逐字节一致。
- **层 T（`semantic_tree` 最小闭环）**：在层 F 上加入 `semantic_tree`（共 8 个闭包模块），闭包外驱动仅导入 `app.paged` 与 `app.semantic_tree`，并显式注入 `std.bytes`（按需携带 `IN_CAPABILITY`）与 `std.text` 两项外部标准库依赖；不含 `profile_identity`。`aac` 与 `auto-plain` 两档实测均为 18 条跨模块直接调用，严格单向 `semantic_tree -> {paged, semantic_frontend, std.bytes, std.text}`、无 `semantic_frontend -> semantic_tree` 逆向边（入口可达符号 `aac=1828` / `auto-plain=1238`）。支持多字节 UTF-8 单/双文件、改第二文件 + `copy_unchanged_module`、文件换序及坏输入拒绝（不发布伪树），与人工预期及完整九模块装配逐字节一致。
- **两层失败边界与范围说明**：(1) 磁盘层负控（删任一必需模块或 `manifest.json`、篡改字节、代入手写 `semantic_frontend.at`、互换配置目录）均在核准前具名拒绝且无回退，禁止从缺件目录直接构造 F/T；(2) 核准后的模块层负控（缺 `aace_gen_parser`/`paged`/`semantic_frontend`、隐藏 `parse_cst_for_semantics`/`frontend_parse_semantic_source`、插入 `semantic_frontend -> semantic_tree` 反向导入、省略 `std.bytes` 或 `std.text`）均在独立依赖检查或绑定器层精准定位调用者与缺失/违例目标，复原原件后两层及完整九模块恢复通过。本边界在 Spark Linux ARM64 研发线上以独立示例 `tests/aac-syntax/examples/m5-semantic-modules.rs` 验收，默认产品仍保持 RACE，Windows/Aunix 与 x64 ELF 归 M8.5；PLAN-1464 先于 PLAN-1457 合入 `master`（与 1457 的 `profile_identity` 调用者登记零差额），1457 后续合入时负责在双含候选上复验交点。

<a id="plan-1457-profile-identity"></a>
### PLAN-1457 装配身份独立生产单元与依赖方向（2026-12-25）

- **独立身份生产单元**：`app.profile_identity` 模块文本与 `manifest.json` 的渲染已从装配器 `tests/aac-syntax/src/m4_profiles.rs` 拆入独立零外部依赖单元 `tests/aac-syntax/src/m4_profiles/profile_identity.rs`（仅依赖 `std`，可由 `rustc --edition 2021 --crate-type lib` 单独编译、dep-info 仅列自身）。输入为受检的 `IdentityFacts`（配置、档、叠层、生成器、GrammarId、来源/映射/模块摘要、契约与编解码版本、形状），非法事实在渲染前以具名 `IdentityError` 拒绝；原门面 `profile_identity_source`、`custom_identity_source`、`manifest_json` 与公开常量全部保留并唯一委托给新单元，禁止第二份渲染模板并存。
- **等价与最小入口消费**：拆前后八固定档 × 10 文件（80/80）与六定制档身份逐字节 SHA-256 一致，保留既有文件数、路径、公开符号、校验与拒绝顺序。最小驱动 `m5-module-inputs --identity <config>=<dir>` 经严格重开后仅绑定 `app::main` 与 `app::profile_identity`（0 闭包导入、25 导出），在真实 AV 上逐字段核对 `manifest.json`；负控 `--identity-override` 可定位全部不符字段（实测 `aac` 覆以 `auto-plain` 检出 13 处 `BAD`）。
- **独立依赖与防回退检查**：`scripts/aace-module-dependencies.py` 新增 `--identity` 与源码身份段检查，核验：(1) 身份单元源码零反向引用（含测试模块之后位置）；(2) 门面零重复渲染模板且实际委托；(3) Rust 调用者均已登记且无过期登记；(4) 独立文本扫描与 AV 绑定交叉核对读取器程序无反向边；(5) 移除 `profile_identity.rs` 导致真实装配器编译失败（`E0583`），防止隐式回退旧内嵌路径。与 PLAN-1464（层 F/T 九模块边界）、PLAN-1458（工程会话）、PLAN-1459（离线 SDK）及 PLAN-1452（回放消费者）已在主线双含候选上完成交点复验；默认产品仍为 RACE，Windows/Aunix 与 x64 ELF 归 M8.5。

<a id="plan-1460-ace-impl"></a>
### PLAN-1460 ACE 实现选择、透传与隔离（2026-12-25）

- **中立实现选择契约（`crates/auto-host-runtime/src/ace_impl.rs`）**：在中立层 `auto-host-runtime` 新增 `AceImplChoice`（默认 `Rust`，显式 `Auto`）、`AceImplOrigin`（`DefaultOmitted`/`CliFlag`/`EnvVar`）、`AceImplSelection`、`AceImplError`、`AceGen1BuildMode`（`None`/`Debug`/`Release`）与 `AceImplExecutionIdentity`，保持既有 `AceEngineChoice` 与旧入口完全兼容，且对 `auto-lang-ace-host`、`ace-av`、`ace-source-query`、`ace-source-cte` 及研究包保持零依赖（L04 不倒置）。
- **严格解析与正交轴**：CLI 选项 `--ace-impl=rust|auto`（支持双词 `--ace-impl rust|auto`，遇 `--` 停止扫描）与环境传递 `AUTO_ACE_IMPL`。省略默认 `Rust` 且禁止按磁盘或工具存在性猜选；空值、缺值、大小写/别名/未知值、重复选项（`ace.impl/duplicate`）及 CLI 与环境冲突（`ace.impl/conflict`）均在启动前具名拒绝。`AceImplChoice`、`AceEngineChoice`、`AceGen1BuildMode` 与 `frontend_config` 四轴各自独立解析与记账。
- **真实父子透传与零隐式切换**：独立研究命令 `crates/auto-lang-ace-host/examples/m5-ace-impl.rs` 在入口解析一次后通过真实子进程（`race-child` / `aace-child` + 外部制备 `m4-project-check` `M4PC/1`）透传 `--ace-impl=<id>` 与 `AUTO_ACE_IMPL=<id>`，子进程经 `verify_child_ace_impl` 强制核对并拒绝缺失、冲突或失配身份。默认省略与显式 `--ace-impl=rust` 在完全移除 AACE 可见性（清除 `AAC1053_GEN1_DIR` 且无 AACE 工具）下独立成功且 `auto` 启动计数为 0；显式 `--ace-impl=auto` 核真实工具来源/版本/64 位包身份并在同一合法与非法源码上输出同源结果，且 `rust` 启动计数为 0。任何选项错误、伪造子进程身份、缺件、错配置或坏包均具名失败，另一实现启动计数严格为 0，绝不暗换实现。
- **缓存、目录与会话隔离**：按实现、工具、包、配置、代次、目标与 ABI 生成隔离键（`isolation_key`）并分区落盘；切换实现后注入跨实现、跨代、异目标或异 ABI 缓存及旧/跨实现会话句柄均被拒绝，仅显式 `--restore-from` 在校验 SHA-256 与全部隔离轴匹配后才复用已验产物。产品默认仍为 RACE，完整产品 CLI 接线、Windows/Aunix 与正式默认切换归 M8.5。

<a id="plan-1462-host-session"></a>
### PLAN-1462 三类宿主同源会话消费与失效约定（2026-12-25）

- **真实生产者串联（禁止回放文本代签）**：`tests/aac-syntax/examples/m5-host-session.rs` 以真实 `m5-project-session serve`（`M5PS/1` 长驻成帧）与真实 `m4-checked-events check`（`M4CE/1` + 制备 Gen1）加上 `ace_av_core` 受检执行构建三类宿主（LSP、AGE、组件）共享同源快照与会话代次的联合适配入口；`M5PS/1` 负责诊断发布/清空与持有生命期，`M4CE/1` 负责受检事件与发布 ABC，两者保持独立协议职责。
- **三类宿主同源消费与保旧规则**：
  - **LSP 适配**：未保存双文件（`rules-v1`）与连续组件编辑（`rules-age-component-v1`）经同一 `M5PS/1` 会话实跑 `good → bad → repaired`，独立 UTF-16 坐标与 UI-292 单次 `M4PC/1`（`(3,42)–(3,44)` `.d`、`(3,46)–(3,48)` `.s`）逐字段一致；仅 `rc=0 && applied=1` 的零诊断发布才清空当前版本，任何拒绝或工具失败保旧。
  - **AGE 适配**：仅在 `M5PS/1` 干净发布且 `M4CE/1` 返回 `status=ok` 时才采纳新代受检 ABC，入队前按类型/实参数/消息名/代次拒绝（零副作用），并维持多实例隔离与旧代票据拒绝。
  - **组件适配**：按作者精确字节区间与原文切片绑定事件实参（不退回字符串匹配），发射并经 `ace_av_core` 执行真实受检行为；坏编辑与失败检查永不覆盖 `last_good`。
- **执行授权分离与失效清理**：通过 `M5PS/1` / `M4CE/1` 检查绝不自动授予执行权限，无匹配代次 `HostExecPermit` 时以 `exec-unauthorized` / `exec-permit-generation-mismatch` 拒绝且零派发。交错迟到（`rc=13`）、取消（`rc=5` / `--cancel-file`）、同版本改字节（`rc=18`）、错实现（`-1`/`12`）、错前端/错编译器、硬工具失败（`rc=15`）、坏诊断行（`rc=16`）、超时及重启后复用旧会话/旧持有句柄（`10`/`-5`/`20`）均保旧无副作用；末次 `release` 后会话结果/持有/引用/行/字节全部归零。
- **宿主采用与 M6 边界**：只读 `auto-ui@1940ef37`（含 UI-289/290/291/292）已复验单次 `M4PC/1` / `M4CE/1` 四组测试全绿，其生产宿主尚未在 `auto-ui` 仓内切换至 `M5PS/1` 长驻会话（须由 `auto-ui` 单独立案采用，本节不代签未采用宿主）。仍依赖 Rust 私有布局的所有权、统一错误/诊断 ABI、跨进程不透明句柄与执行授权边界已成文移交 M6；默认产品保持 RACE，Windows/Aunix 归 M8.5。

<a id="plan-1472-spark-gen1-foreign-execution"></a>
### PLAN-1472 Spark Gen1 外部调用原生执行与 1093 实链（2026-12-26）

- **对先前 Spark 拒绝条款的精确替代边界**：本节仅就 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）的 `Mode::NativeObjects` 显式外部静态归档执行替代 PLAN-1406 与 PLAN-1469 中关于 Spark 一律拒绝外部 provider 的条款；Spark `Mode::CompileTime` 及非 `NativeObjects` 模式携带 `external_provider` 仍严格以 `bridge.foreign-domain` 拒绝（CT 外部调用严格为 0，`ForeignPermit::load` 在非 Windows 上继续以 `bridge.foreign-host-domain` 拒绝），Python provider（`use.py`）仍以 `gen1.scope.foreign-python` 拒绝，默认产品继续保持 RACE。
- **Native 发射与归档链接契约（`ace-native`）**：
  - `TargetDesc::check_runtime_archive_bytes` 对单次读入的静态归档字节执行 GNU `ar` 成员与目标架构校验，避免重开 TOCTOU。
  - `linux_lang::emit_aarch64_foreign_objects` 仅接受非零 `nonce`、无全局/无初始化/无 `host_imports` 的零参 `i32`/`bool`/`char` 入口受检外呼闭包，经 `emit_arm_language_unit` 产出 ELF64 AArch64 单元、`_start`/`mn_exit` 支持对象、trap/exit shim 与 `ac_start` 包装器，并依据 `ac.text/1` 能力或未定义 `ac_rt_*` 符号返回 `needs_text_runtime`。
  - `link_driver::link_aarch64_elf_with_foreign`（`ArmRuntime::Foreign`）在暂存与链接前逐成员核验可选文本运行库与外部 `.a` 归档（ELF64 LE `ET_REL` `EM_AARCH64`）并启用 `--allow-multiple-definition` 以支持 `std` Rust 静态库与 freestanding 文本运行库同链；错机器或坏归档在链接前拒绝且逐字节保留既有 `out.elf`。
- **Bridge 服务门禁（`ace-aac-bridge`）**：`ForeignPermit::admit` 在 Spark 上按 `aarch64-unknown-linux-gnu` 核验清单目标并经 `verify_abc_native_foreign` 重验受检 ABC；`ForeignPermit::verified_image` 单次有界读取（上限 64 MiB）静态归档 `.a`，依次校验 BLAKE3（失配报 `bridge.foreign-library-identity`）与 `check_runtime_archive_bytes`（错机器/坏归档报 `bridge.foreign-library-machine`），再经 `spark_foreign_objects` 产出带 BLAKE3 摘要的 ARM64 ELF 对象包与精确 `NativeRuntime::Text`/`None`。
- **Gen1 Worker 包外审批与密封执行（`tests/aac-gen1`）**：`gen1-worker` 在 Spark 上经 `load_provider_for_native` 加载显式非 Python provider，单次读取并校验 `.a` 架构与 BLAKE3；若宿主配置 `ACE_GEN1_FOREIGN_APPROVAL`（`m6.foreign-approval/1`），则在调用 Gen1 编译器与 Bridge 前强制核验清单位于包外（拒 `approval.self-certifying`）且目标/ABI/描述符 SHA-256/静态归档 SHA-256/`decls_blake3` 全一致（拦截同名换库、连同局部描述符篡改与旧批准）。响应核验后经 `ACE_AAC_TEXT_LIB` 与 provider `.a` 双重 `library_digests` 前后复核，由 `link_aarch64_elf_with_foreign` 链接并通过 `/proc/self/fd` 密封执行，证据记录 `foreign_provider` 与 `foreign_archive_blake3`。双模式（`debug`/`release`）端到端实跑 1093 三正例返回 `9`、`0`、`5`，与普通直接 AC 和 AV 同提交结果一致。

<a id="plan-1477-ft-query-service-layering"></a>
### PLAN-1477 生成前端 F/T 独立调用适配与查询服务分层（2026-12-26）

- **可复用 F/T 严格重开适配（`tests/aac-syntax/src/m6_ft_adapter.rs`）**：从 `m5-semantic-modules/harness.rs` 提取可复用 F/T 准入、选层、方向检查与 AV 执行原语，保留 `m5-semantic-modules`（18/18）全部入口与独立判据。对 `aac` 与 `auto-plain` 两档均先经 `m4_profiles::reopen_assembled_profile` 校验 9 模块与 `manifest.json` 完整装配包，拒绝手写 `aac/semantics/semantic_frontend.at` 顶替、错档、缺模块、隐藏入口、反向导入（`semantic_frontend -> semantic_tree`）及 T 层缺标准库（零回退手写前端）。
- **F/T 两层严格闭环**：层 F（`observe_frontend_sources`）仅载入 7 模块且零 `std.*` 依赖；层 T（`observe_tree_sources`）增载 `semantic_tree.at`（8 模块）并显式注入 `std.bytes` 与 `std.text`，核验 `build_child_index` 链接与叶节点 UTF-8 拼写，产出作者精确字节区间与直接调用目标（`FrontendSourceFacts`）送入中立查询服务。
- **单向依赖与无执行授权上限**：查询服务不暴露 Rust 私有 AST 布局，不依赖上层执行器或 `auto-host-runtime`（L01–L04 零反向边，`aace-module-dependencies.py --check` 0 违规）；强制 `grants_execution_permit == false`、`ct_executed == false`，对 `ac.source.cte.*` 具名拒绝（`query.ct-execution-forbidden`）。剩余 Rust 核心解析/绑定/求解耦合（`parse_program_with` + `compile_scalar_product`）及 Gen0 AV 驱动编译边界已成文交 PLAN-1478 与 M7 承接。

<a id="plan-1475-persistent-session-client"></a>
### PLAN-1475 长驻会话中立客户端、连接代次与跨进程句柄生命期（2026-12-26）

- **中立共享客户端库（`crates/auto-host-runtime/src/service_session.rs`）**：将 `M5PS/1` 长驻会话与 `M4PC/1` 单次检查协议收发、有界帧校验（长度、BLAKE3、尾标、重复/冲突键与重签错请求拦截）、进程组超时回收与 `auto.service-diagnostic/1` 投影提取至中立包 `auto-host-runtime`（仅新增 `blake3` 依赖，对 `ace-core`/`auto-lang-ace-host`/`ace-av`/UI/测试包保持零反向依赖，L01–L04 干净）。`tests/aac-syntax/examples/m5-host-session.rs` 委托该库并保留独立原始线帧对照；`crates/auto-host-runtime/examples/m6_session_consumer.rs` 提供仅依赖 `auto-host-runtime` 的最小独立 Rust 消费方。
- **连接代次与私有构造句柄隔离**：每次新连接分配单调不可复用的本地 `connection_gen`。`SessionHandle`、`PendingCheck`、`ResultHold`、`RequestBinding` 与 `ConnectionInvalidation` 全部采用私有构造，禁止宿主以裸数值重建或跨连接/跨主体释放。服务重启后即使复用相同数值令牌，旧句柄在本地即以零远端调用拒绝；同活连接内跨主体释放由本地拦阻并经线协议确认服务端 `rc=21`。同一 `ResultHold` 的多个本地克隆在末次所有者显式 `release` 或 `Drop` 兜底时恰好发起一次远端 `release`，显式关闭后已持有的历史快照仍按原槽与原代可读，末次释放后旧读返 `rc=20`、重复释放返 `rc=22`。
- **发布撤销、阻塞断连与资源终态**：分开 `submit`/`cancel`/`complete` 与同步 `check`，提交发布前重核快照与 `validate_correlation`；服务端前进但本地失配时置 `desynced` 禁止签发新持有并保留上次良品。取消先撤销本地发布资格并丢弃迟到帧；单线程服务端阻塞期间绝不虚报远端取消成功，超时/断连按 Unix 进程组回收整棵进程树、失效旧连接、区分已确认释放计数与不可达远端计数，并支持 `reconnect()` 干净重建。W4 30 轮连续编辑（含持有、迟到、取消）关闭前 `sessions/results/holds/refs/lines/bytes` 全归零且零残留子进程。
- **组件两协议接受范围与外仓边界**：`1462 Panel`（`node Panel`）与 `UI-291` 最小 `widget Calendar` 事件实参发送均获 `M5PS/1`、`M4PC/1`、`M4CE/1` 同源接受；`UI-291` 完整 `CALENDAR_SRC`（含内联 `if` 表达式、`input (onchange: .Touch($event))` 与 `for cell in [3, 5]`）目前被锁定 1429 `age-component` 文法在 `M5PS/1` 拒绝（`CHECK syntax 50`/`rc=16`），已如实留档供生产方及 `UI-296` 跟踪。执行许可签发交 PLAN-1478，进程内反向调用交 PLAN-1476，`auto-ui` 生产宿主采用归外仓 `UI-294`～`296`。

<a id="plan-1478-service-execution-authority"></a>
### PLAN-1478 中立服务执行许可、撤权与阶段隔离（2026-12-26）

- **十轴中立许可合同（`crates/auto-host-runtime/src/service_authority.rs`）**：在 `auto-host-runtime` 新增宿主独占的 `HostAuthorityRegistry` 与不透明不可序列化 `ServiceExecPermit`（零向上依赖，L01–L04 干净），按 `PermitOperation`（`AgeDispatch`、`ComponentExecute`、`ComponentVerifyProduct`、`CompileTimeEval`）逐项绑定并核验十轴范围：`holder`、`operation`、`impl_choice`、`connection_gen`（直连 PLAN-1475 `ConnectionInvalidation`）、`session_id`、`open_gen`、`instance_id`、`source_snapshot_hash`、`published_result_gen` 与可选 `candidate_artifact_digest`（`ComponentVerifyProduct` 强制非空，同快照换入不同候选产物即令旧许可失效，供 `UI-296` 直接消费）。
- **禁止自授与持久化，持有与执行严格分离**：诊断包络、ABC 载荷、冻结页与跨进程请求不得自授许可（`refuse_self_issuance` / `authority.foreign-registry`），许可不随冻结页持久化；撤权、到期、取消后迟到与连接重建（`reconnect()`）在 `consume` 与 `verify_for_publish` 两端均以零派发、零发布拦截并保旧，而 PLAN-1475 的只读历史持有仍可独立按末次所有者释放，绝不产生执行权。
- **双宿主迁移与 CT 零外调实证**：`tests/aac-syntax/examples/m5-host-session.rs` 的 `HostExecPermit` 已完整迁至 `service_authority`（支持 AGE、组件及 UI-296 候选验证）；Spark `ace-aac-bridge`（`m5_spark_ct_entry::v05_plan1478_*`）在执行器边界独立实证运行期 `print(42)` 正常派发（1 次）而 `Mode::CompileTime` 拒绝带主机能力的 `print(42)` ABC（`bridge.capability`）及有效原生外部 provider（`bridge.foreign-domain`，0 外部调用），同时保持纯标量 `invoke_ct -> I32(42)` 与 PLAN-1472 原生正控全绿。

<a id="plan-1476-inprocess-service-dispatch"></a>
### PLAN-1476 Rust 进程内派发、受检发布准入与非标量全局服务（2026-12-26）

- **中立合同与生产入口分层**：在中立库 `auto-host-runtime`（`crates/auto-host-runtime/src/inprocess_contract.rs`）定义值、持有句柄、视图、发布契约、受信任期望、实例票据、预算、传输策略、指标与错误类型（L01–L04 干净，无裸指针、容器私有布局、`ProgramSnapshot` 或 `AvValue` 跨界泄漏）；`crates/auto-lang-ace-host/src/inprocess_service.rs` 提供 `InProcessServiceHost`，负责准入校验、链接与进程内 AV 实例派发。`tests/aac-syntax/examples/m5-host-session.rs` 的 AGE/组件宿主适配器已迁移消费同一生产入口，移除对 `ProgramSnapshot`/`AvValue`/`link_published_abc`/`read_i32_globals` 的直接耦合，并保留 PLAN-1475 的 `M5PS/1` 与 `M4CE/1` 进程协议作为来源与对照。
- **双阶段准入与执行许可强制隔离**：准入（`admit_artifact`）逐项核对发布方身份、源码/配置摘要、签发请求、ABC 摘要、模块 owner、导出签名、全局槽类型/可变性与初始化函数，并对实际解码后的单元重验；仅含检查诊断而无执行载荷的 `CheckOnlyDiagnostics` 产物在准入阶段具名拒绝（`inprocess.check-only-no-payload`）。派发前（`PreDispatch`）核对 PLAN-1475 实例/代次与 PLAN-1478 `ServiceExecPermit`，并在调用 `registry.consume` 前显式拒绝 `PermitOperation::CompileTimeEval`（`authority.operation-mismatch`，0 消耗、0 派发）；状态提交前（`PreCommit`）经 `verify_for_publish` 复核撤权与当前代次，确保失败、撤权或换代不污染旧实例。制备完成后，每次进程内派发新增外部进程数恒为 `0`。
- **双生产方实际支持矩阵（交 `UI-295` 消费）**：`M4CE/1` 受检事件生产方（`artifact_from_m4ce_publication`）经 `Panel` 实证双实例隔离（A `Add(7)->[7,0,7]`、`Add(5)->[12,0,5]`，B 保持 `[0,0,0]`）与整数全局；独立受检 Auto 模块（`compile_checked_auto_module_artifact`）经同一生产入口实证拥有所有权的 `Str` 全局与有类型结果返回。不伪造 Rust 槽值、不手拼 ABC，也不宣称所有组件均可直接执行。

<a id="plan-1469-spark-gen1-foreign-admission"></a>
### PLAN-1469 Spark Gen1 显式只编译外部声明准入与受检 ABC（2026-12-26）

- **职责分离与权限上限**：本入口（`tests/aac-gen1/examples/m6-foreign-admission.rs`）仅在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成**只编译（compile-only）**外部声明准入与消费端受检 ABC 重验，**不执行任何用户外部代码、不签发运行期执行许可、不改变原生发射/链接/运行状态**（原生发射、链接与 1093 实链执行交 M6 B1）。既有 Spark Worker 外部 provider 拒绝（`gen1.foreign` / `gen1.scope.foreign-python`）、Bridge 拒绝（`bridge.foreign-domain`）及 CT 零外部 I/O 边界保持不变。
- **包外宿主审批清单（`m6.foreign-approval/1`）**：`prepare --root <providers_dir> --out <approved.json>` 由受信宿主独立冻结包外清单，强制要求清单位于 `<providers_dir>` 之外（拒绝自证清单 `approval.self-certifying`）。逐 provider（`f0_text` Rust、`parity1093_c` C）记录并重开复核目标（`aarch64-unknown-linux-gnu`）、ABI（`aapcs64-linux-gnu`）、描述符 SHA-256、共享对象 `.so`（ELF64 AArch64 `ET_DYN` + SHA-256）、静态归档 `.a`（GNU `ar` 全部 `.o` 成员 ELF64 AArch64 `ET_REL` + SHA-256）、源码与 shim/stamp 摘要、导出清单及由 `load_provider_for_native` 实得的 `source_declarations_ref()` 规范 JSON SHA-256 / BLAKE3 授权摘要与长度（`<= 60,000` 字节）。即使攻击者同时替换 `.so`/`.a` 并改写局部描述符 `artifact_sha256`，包外清单仍在调用编译器前拦截。
- **受限环境调用与受检 ABC 重验**：经 `admit_compile_from_with_mode` 校验 `ACE_GEN1_MODE`（`debug` / `release`）后，仅以受限环境（`env_clear` + `AAC1047_FOREIGN_PATH`、`AAC1047_FOREIGN_AUTHORITY`、`AAC1147_CAPS`、`AAC1147_CAPS_STATED=1` 及预算/进程树回收）调用已核准 Gen1 编译器，禁止回落 Rust 前端生成 ABC。消费新产出的 ABC 时，经 `decode_abc` 与 `verify_abc_native_foreign` 对照宿主实际 `AdmittedForeign` 重验；双模式对 1093 三正例（`text_byte_len("A中😀\0")` 9 字节含末尾 `\0`、`""` 0 字节、`c_strlen("hello")` 5 字节）产出逐字节一致的受检 ABC。
- **分层拒绝与旧件防顶替**：缺 `foreign.scalar` 在 Gen1 报 `ERROR source.foreign-capability`；裸头文件 `use.c <string.h>` 报 `ERROR source.use-rs.provider`；错页摘要与超过 60,000 字节的声明页报 `ERROR foreign.authority`；编译拒绝或失败时预置旧 `closure.abc` 绝不顶替新输出；消费端 `verify_abc_native_foreign` 逐项拒绝错 provider 授权、同型声明符号替换（`foreign.unauthorized`）、错 `OwnerScope.schema`、篡改声明所有者与无外呼许可的 `verify_abc`（`foreign.unsupported`）。合法输入恢复后可立即产出并重读新鲜受检 ABC。

<a id="plan-1470-service-diagnostics"></a>
### PLAN-1470 四类宿主统一诊断值与请求关联（2026-12-26）

- **中立版本化诊断与终态包络（`crates/auto-host-runtime/src/service_diagnostic.rs`）**：在中立包 `auto-host-runtime` 定义 `ServiceDiagnosticEnvelope`（schema `auto.service-diagnostic/1`、`version = 1`），规范编码为 UTF-8 JSON（不暴露 Rust 枚举内存布局），保留原始来源协议、操作、原始阶段与代码、消息、半开 UTF-8 字节区间（`ByteSpan`）、文件/版本/请求/快照/代次/组件或实例/持有令牌、可选 `SurfaceFact` 与多条诊断次序。可选字段缺失保持 `None`；包络不含授权许可、裸指针、可执行 ABC 或活动句柄。`auto-host-runtime` 对 `ace-core`、`auto-lang-ace-host`、`ace-av` 及 UI 保持零反向依赖（L04）。
- **四类生产源统一投影与非源码终态隔离**：
  - `M5PS/1` 与单次 `M4PC/1`（`tests/aac-syntax/examples/m5-host-session.rs` 的 `project_m5ps_reply_envelope`、`project_m4pc_projection_envelope`）、`M4CE/1`（`project_m4ce_outcome_envelope`）、Rust 前端 `ace_core::Diagnostic`（`crates/auto-lang-ace-host/src/service_diag_adapter.rs`）与宿主运行终态 `AceOutcome`/`AceRunReport`（`auto-host-runtime::service_diagnostic::from_ace_run_report`）共享同一版本包络与独立编解码校验器（`encode_service_diagnostic`/`decode_service_diagnostic`）。
  - 区分七类终态（`Success`、`SourceDiagnostic`、`AuthorizationDenied`、`ResourceDenied`、`Cancelled`、`Stale`、`TransportFailure`）与四类发布意图（`PublishCleanClear`、`PublishDiagnostics`、`RetainLastGood`、`ControlOnly`）。授权拒绝、资源不足、取消、过期与传输失败强制携带 `RetainLastGood`，严禁降级为源码诊断或清空已发布状态；`SourceDiagnostic` 至少携带 1 条诊断防止误清空。
- **发布前关联核验与保旧合同（关闭 1462 O-1）**：
  - 提交诊断或采纳运行代次前先验原协议帧完整性（长度、BLAKE3、尾标与重复冲突键拒绝），再由 `validate_correlation` 交叉核验内层 `request_id`、快照摘要、代次与组件/实例。即使篡改内层 `request` 后重算外层摘要通过传输层，也会在发布前被 `diag.correlation-request-mismatch` 拦截并保持 `last_good` 与可见诊断不变。
  - 无 `---check---` 体的控制操作（`open`/`submit`/`hold`/`release`/`close`/`stats`）按 `ControlOnly` 合同放行；`read_hold` 与 `read_current` 按会话 `RESULT slot=<s> gen=<g>` 快照标识核验（`read_hold` 以 `is_historical_hold_read = true` 对照被持有的历史快照，与修复后的当前快照互不混淆）。
- **UTF-16 转换与执行授权分离**：`byte_span_to_utf16_range` 依据作者 UTF-8 文本计算 0 基 UTF-16 坐标，处理 LF/CRLF/CJK/emoji 代理对/空文档/EOF，并拒绝越界、倒置及截断 UTF-8 码点（`diag.span-mid-codepoint`）。有效源码错误可更新诊断，运行实例（AGE/组件）仍仅接受匹配的已核准良品与显式 `HostExecPermit`；撤权或错代时派发次数零增加，生产者失败后重开可恢复且关闭/末次释放后计数归零。保留原 `M5PS/1`、`M4CE/1`、`M4PC/1` 协议兼容；非标量所有权与进程内反向调用留 B3，查询/CT/权限服务边界留 B4，`auto-ui` 生产采用留 B6。

<a id="plan-1521-bridge-codegen-experiment"></a>
### PLAN-1521 AACE 共享 Bridge 隔离代码生成配置与真实消费（2026-12-31）

本节在既有 Spark Linux ARM64 共享 Bridge 合同之外，登记隔离的代码生成配置实验入口与核验边界；**公开 `AQ01`/`AR01` 帧格式、普通 `--worker`/`--worker-foreign`/`--exchange`、RACE 编译链、产品默认值与 M7/M8 正式准入均保持不变**。

- **隔离启动与严格白名单**：实验配置仅由受信实验宿主通过 `ace-aac-bridge --worker-experiment <config-path> <config-blake3> <witness-path>` 显式启程（`crates/aac-bridge/src/experiment.rs`、`worker.rs`、`main.rs`）；普通进程永不读取实验配置或环境变量。配置须为非符号链接常规文件且精确匹配命令行 64 位十六进制 BLAKE3，白名单限定 Spark Linux ARM64 集合模式（`native_hosted_collections` / `native_collections`）、`opt_level ∈ {none, speed}`、`regalloc_algorithm ∈ {backtracking, single_pass}`、`mir_rules_version == "off"`，并绑定 `purpose`、目标/ABI、`tool_digest`、`runtime_blake3` 与 `bridge_blake3`（worker 启动时自核 `current_exe` BLAKE3）。禁止 Auto 源码、AQ01 载荷或继承环境变量控制选项与输出根。
- **实际 `ObjectModule::isa()` 逐单元回读与非适用对象分离**：`crates/native/src/collections_lower.rs` 在 `emit_admitted` 构造 `ObjectModule` 处调用 `gen1_codegen::Audit::record(om.isa(), &symbol)` 逐单元核对实际目标、ABI、调用约定、`opt_level`、`regalloc_algorithm`、`is_pic=false`、`enable_verifier=true` 与 CPU 特性（`has_lse`），记录有序符号、读回数与聚合摘要；普通集合默认入口传 `None` 保持零改动。托管集合有效默认实测为 `speed + backtracking`，普通集合有效默认实测为 `none + backtracking`。非集合对象（`linux_support`、shim、`ac_start` wrapper 及 `m8-aace-cli` 标量 profile）维持原生产路径并单独列示（标量记录 `applicable: false`）。任一单元回读失配或显式单点故障注入（`opt_level:<idx>`、`regalloc_algorithm:<idx>`）均在发布前以 `mn.admit.isa` 具名拒绝，不回落默认配置且不发布产物。
- **独立见证与双宿主链接前核验**：worker 经 `persist_noclobber` 原子落盘独立见证（`aace.bridge-codegen-witness/1`），覆盖配置摘要、请求 `id`、`request_hash`、ABC 摘要、模式/域/能力、完整 `isa_identity`、读回清单、逐单元/非适用对象/wrapper 长度与 BLAKE3 及运行库类别。`Client::run_experiment`、`m8-aace-cli` 与 `gen-next` 在返回或送链前均独立复核 `AR01` 帧校验和、`id`、`request_hash`、载荷摘要及全部见证字段（`m8-aace-cli` 同时核对 `w.capabilities == record_capabilities(abc)`），拒绝换件、改工具/SDK/运行库/选项声明、改 ID 或 `request_hash` 及 `--ace-impl=rust` 或非 `build` 子命令携实验参数（`rc=2`）。
- **`gen-next` 隔离缓存与账本恢复**：实验组将有效 ISA 身份并入 `passes` 与 `stage2-exp` 键（`gen-next.stage2.bridge.exp.v1`），实验期间强制禁用 `ACE_GEN_NEXT_SEED_DIR`；冷建计测固定 `--no-cache` 禁止跳过发射。显式 `--experimental-cache-dir` 下，`load_stage2_exp_cache` 从本轮可信输入与独立生产账本 `production-ledger/<key>.json` 交叉核验键、用途、ABC、单元表、长度、符号、wrapper、运行库与对象摘要，遇整套换键或篡改时拒用（`stage2-exp cache-refused`）并重新经 Bridge 发射修复，重开后恢复命中。
- **实测结论与默认值保持**：Spark 48/48 配对（`cpu15-18`，`--pinned-cores`，0 排除）表明托管集合在 D/B 两场景均应保持默认 `speed + backtracking`（`none+backtracking` 虽令纯 Bridge 降 `-11.21%`，但端到端冷建/日常均 `<0.5%` 未过门槛；`speed+single_pass` 因 `.text +41.39%` 在发射、链接与暖批全链路退化）。隔离实验入口保留供 PLAN-1485 / 1486 / 1488 / 1489 / 1492 复用，见 [PLAN-1521 交付报告](../../reports/plan-1521.md)。

<a id="plan-1539-auto-cte-authority-and-handoff"></a>
### PLAN-1539 Auto 受检求值三点撤权、严格 AAV 派发与 1533～1539 联合复验（SD-03，2027-01-01）

- **显式内部查询/求值入口与 RACE 零探测隔离（`crates/auto-lang-ace-host/examples/m8-aace-cli.rs`）**：在保留公开 5 条 `AaceCliCommand` 与默认 RACE 轨道不变的前提下，新增显式内部入口 `--ace-impl=auto cte-query --request-json <file> [--cte-cache-dir <dir>]`（默认 RACE 下以 `rc=2, sdk_probed=false, aace_invocations=0` 拒绝；普通 `check`/`run` 永不隐式求值）；复用 `run_aac_compile` 与 SDK 校验，接入 PLAN-1478 `HostAuthorityRegistry`（`PermitOperation::CompileTimeEval` + `HostConnectionAnchor`）。
- **三点撤权与许可不入缓存**：所有求值路径严格核验三处授权关口：（1）**派发前** `consume`（撤权/错代/超预算/取消时零 AAV 派发、零执行增量）；（2）**执行后发布前** `verify_for_publish`（保留真实执行数且零新缓存发布，保旧页不动）；（3）**缓存命中返回前** `verify`（撤权后热缓存拒绝返值）。任何尝试在缓存中注入伪许可（`permit_id` 等）一律拒为 `aace.cte/forged-permit-in-cache`，只读签名事实绝不自授执行许可。
- **严格 AAV 执行与真实外调计数（`aav/core/exec.at`、`aav/host/cte_exec.at`）**：仅将受检零参入口 ABC 派发至 `$SDK/bin/aav cte-eval "$ABC" - strict <fuel>`，校验工具身份、结果标签与归属；`exec_core_with_state` 跟踪真实 `ext_calls` 并传入 `emit_ar01`（取代原固定 `"0"`），同时经独立允许外调的运行期正控校准（`ab470d7b…` 打印 `"forbidden"` 退出 42）与 1514 三条严格反控（`samp_cte_ok` `i32:42`/4 步、`samp_cte_foreign` 退出 3 `cte.foreign-forbidden`/11 步、`samp_cte_fuel_loop` 预算 2000 退出 2 `av.resource.instr-steps`/2001 步，零外调、零存活）实证执行边界。
- **M9 首批联合复验与跨平台交接边界**：在冻结同候选上联验 PLAN-1533～1539（含 1536 真实 460 `794 B` ABC 直入 1537 AAV 返回 `42`、真实 park/wake、零泄漏，及 470 Verify `130..136` 原位拒绝，正式关闭 `D-1529-01`），并完成全量三代 C1（Gen2 == Gen3 4/4 + 生成器 5/5、CL 821/821 零差 647 PASS）、完整三路独立恢复（未跳 Gen3、三路零字节收敛）与 M8-B4 `--replay-only`；M9-W（Windows x64）与 M9-A（Aunix AMD64）平台复验及 460 Native（`D-1144-01`）/ AA2R（`a2x.unsupported-op`）边界如实保留不代签。
