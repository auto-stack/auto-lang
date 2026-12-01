---
plan_id: PLAN-1147
status: archived
feature_name: M2 字节缓冲、流式 I/O 与文件传输
author: [codex]
created_at: 2026-11-27
updated_at: 2026-12-01
plan_revision: 2
depends_on: [PLAN-1043, PLAN-1051, PLAN-1064, PLAN-1065]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-io.md, docs/specs/ace-migration/m2-stdlib-network.md, docs/specs/stdlib/design/http-file-transfer.md]
new_spec_components: [docs/specs/stdlib/design/ace-byte-stream-io.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-av, auto-ac, auto-a2r]
current_step: 0
total_steps: 1
---

# [PLAN-1147] M2 字节缓冲、流式 I/O 与文件传输

## 0. 变更摘要

2026-12-01 r2。用一套 Auto 字节缓冲与流式 I/O 串起真实磁盘和 TCP，在普通多文件 Auto 工程交付 HTTP/1.1 文件下载、续传、raw 与 multipart 上传。接替旧库文件传输规范列明的四条 Windows 用例。确认前保持草案。

## 1. 目标

- 公共字节 API 可操作任意二进制，文件与 socket 使用同一套短读、短写、EOF、期限、取消和关闭合同。
- Windows x64 上由同一个 Auto 工程分别经 AV 执行、AC 生成并运行原生 PE、A2R 生成后经真实 `rustc` 构建执行。独立回环端核对请求和收到的文件数据，宿主重开目标文件核对结果。
- 本包覆盖客户端文件传输。完整 `auto.http` facade、旧 `FileTransfer` 的队列/进度/异步句柄、上传自动重试、服务端上传/Range、重定向、TLS/代理、连接池、通用 URL API、摘要库和整支 `03_image_scraper.at` 迁移各自保留原归属或后续登记。文件替换合同覆盖运行期失败与取消，断电持久性沿用旧规范的范围边界。

## 2. 架构方案

`普通工程 → std 字节缓冲/视图 → 已绑定的流式读写 → Auto HTTP 与文件事务 → 受检 platform.* → 目标 OS`。

- **共享 Auto 源**负责缓冲游标、端序/varint、部分读写循环、限额、HTTP 报文与 multipart、续传判断、临时文件提交次序。内存流和真实流共用语义。复用既有装配、平台导入、能力门和资源台账。
- **OS 适配**负责独占打开、读写、seek/stat、同步、原子发布、关闭、删除，以及 TCP 建连/读写/等待/关闭。Windows AV 与 AC 默认路径走公开 Win32/WinSock 接口。A2R 目标侧的文件/套接字薄适配可用 Rust 宿主接口，A2PY 可用 Python 宿主接口。协议和文件提交策略保留在共享 Auto 源。
- **实现边界**沿用 Design56。默认路径不装配业务 `use.c`/`use.rs` provider，不取用旧 VM、`a2r-std` 文件传输核心、C stdio 或第三方 HTTP 客户端。AV 显式 C/Rust 来源复用同一 Auto 上层，只更换实际使用的底层端口，资源从创建到关闭由同一来源负责。

## 3. 技术栈

工作范围为 `auto-lang`。拟新增 `stdlib/ace/std/io.at`、`stdlib/ace/std/http_transfer.at`；字节入口优先扩 `stdlib/ace/asm/bytes.at` 或按现有正式装配划分公开 byte-buffer 模块。系统侧复用 `stdlib/ace/sys/{file,syscommon,sysplat_win,sysplat_lnx}.at`、`stdlib/ace/internal/platform_mem.at`、`experimental/ace/crates/core/src/source/{packages/stdlib,platform_io}.rs`，后端接缝为 `av-core/src/platform_io.rs`、`native/src/platform_io.rs`（及 1051 既有 WinSock 接缝）、`a2x-rust/src/rt.rs` 和 `a2x-python/src/ports.rs`。上述 crate 均位于 `experimental/ace/crates/`。T-01 以实际通路确定签名和最小改动清单。

同一工作树实施、验证和独立复审。拟用 `D:/autostack/.wt/lang-1147/auto-lang`，分支 `plan-1147-dev`，材料按仓规登记至 `D:/autostack/plan-artifacts/plan-1147/`。

## 4. 需求分析与背景调查

取材基线 `master@8a61741ae`。先读[总览](../specs/overview.md)，以 [Design56 §0.2、§0.5–0.8](../design/56-ace-m2-ffi-and-native-stdlib.md)、[M2 核心库](../specs/ace-migration/m2-stdlib-core.md)、[系统库](../specs/ace-migration/m2-stdlib-io.md)、[网络库](../specs/ace-migration/m2-stdlib-network.md)和[旧文件传输合同](../specs/stdlib/design/http-file-transfer.md)为依据。

- PLAN-1043 已交来源装配。PLAN-1064 的 `std.bytes` 已有 UTF-8/Hex/Base64 解码和字节 region 用例，`std.file` 的公开 `read_bytes` 为 `?List<int>` 整读接口。PLAN-973/1065 的平台合同已有 file open/read/write/seek/sync/close/replace，Windows `CREATE_NEW` 有实际适配。现存文本、字节编解码、文件哨兵值与权限语义由原用例守卫。
- [PLAN-974 的源码入口](../../stdlib/ace/std/net.at)仍用固定小缓冲和 `status*10000+body_len`，`net_974` 含真实回环；AV 当前 Windows TCP 走 Rust `std::net`。PLAN-1051 有经 WinSock 的 AC 原生网络证据，适用车道与本包普通工程组合需先实证。`MAX_PLATFORM_CALL_BYTES=65_536`，既有文件和网络各有 1 MiB 运行总量限制。已有文件或 TCP 单独运行通过，不能替代三端工程组合、预算或发布语义证据。
- [旧文件传输接替合同](../specs/stdlib/design/http-file-transfer.md#ace-http-文件路径接替验收)已明确 PLAN-954 的四条真实路径义务。原始用例在 `plan349_tests.rs` 与 `plan727_http_transfer_tests.rs`，Rust 侧规模锚为 `crates/a2r-std/tests/http_transfer.rs` 的 12 MiB 下载。旧队列、并发、1 GiB 默认单文件上限和进度收据仍属于旧库合同。本包的局部支持范围见 §5。
- [PLAN-1068 T-03](1068-ace-m2b-three-backend-parity-and-aac-proof.md)接收共享前端和三端组合证据。若与其共享下沉故障，沿唯一实现修复并双向交付对应证据，不另造一套端口。`03_image_scraper.at` 调用 `http.request(...).header(...).timeout(...).send()`、`body_bytes` 和 `file.write_bytes`；[PLAN-982](982-ace-m2-man-gen.md)负责整支脚本及其 HTTPS、CLI/argv。该计划可消费本包的传输入口。Linux 代码/用例按适用域提交，实跑沿 [PLAN-1063](1063-ace-stdlib-linux-deferred-validation.md)。
- 授权记录：用户要求创建本计划并先审阅。授权本轮写草案与中央取号。实施、建工作树和执行验证等待用户确认。本轮未编译或运行新能力。
- **实施授权（2026-12-01）**：用户 `/goal 完成计划1108，接着完成计划1147`（auto-plan-goal，一次授权贯穿 work、review、merge），视为对 §10 草案范围的确认。实施树 `D:/autostack/.wt/lang-1147/auto-lang`，分支 `plan-1147-dev`，基面 `master@2aef5b188f`（含 PLAN-1108）；材料 `D:/autostack/plan-artifacts/plan-1147/`。从 T-01 开始。

## 5. 详细设计

### 字节缓冲与流

| 规则 | 可观察合同 | 对应任务 |
|---|---|---|
| B-01 字节和值 | 拟提供 owned buffer 和有界只读/可写视图，公开长度、容量、读、写、切片以及追加/复用。数据在 `0..255` 域，NUL、无效 UTF-8 不改变字节；显式 UTF-8 解码沿用既有方法。越界或容量不足具名失败且不部分改写；跨模块传递沿现有借用/移动规则，视图不能活过 owner 或跨失效操作。 | T-01、T-02 |
| B-02 二进制读写 | 首片提供 `u16/u32/u64` 两种端序和无符号 LEB128。截断、溢出或超长编码可区分；失败不推进游标，成功推进实消费字节数。 | T-02 |
| B-03 流与生命周期 | 公共读写协定区别 `Data(n>0)`、EOF、暂未就绪、超时、取消和 I/O 错误。零长度请求不派发且不消耗 EOF。`read_exact` 提前结束报截断；`write_all` 保留短写偏移，暂未就绪有界等待，零进展不忙等。`copy`/`copy_limited` 只在收到 sink 确认后增加已写计数。文件/socket 句柄错来源、过期或重复关闭具名拒绝，出作用域回收漏关资源，每个 OS 句柄只关闭一次。 | T-02、T-03 |
| B-04 有界资源 | I/O 单次 ≤64 KiB，每传输至多两个 ≤64 KiB 的载荷块，流缓冲高水位不随文件长度增长，独立计 HTTP 头、响应体和路径元数据。首版建议每笔传输载荷上限 16 MiB，头部总计 ≤32 KiB、上传响应体 ≤64 KiB；较小调用方限额生效。T-01 核定现有账本上的局部计费与期限：文件字节、网络字节（含 framing）、运行预算分别受限，不提高其他平台调用的 1 MiB 默认值。跨 1 MiB 与 12 MiB 均走实际流，超限必须具名失败。 | T-01、T-03、T-05、T-06 |

首任务用同一正式包入口探测 `buffer/view → file read/write → TCP region read/write → close` 的最短往返，分别记录 AV/AC/A2R 实际通过的阶段。准入或派发尚缺时，保留原失败并用有界探针确认现有各段真运行、薄适配能闭合接缝；正式组合结果由 T-03/T-06 补齐。对照平台授权、取消轮询、staging 所需独占和原子发布能力，写出 A2PY 与 AV/C/Rust 的实际端口及阻断证据，验证 1 MiB 上限触发位置。允许基于现有端口的薄适配和追加操作。若必须改变公共语言语义、MIR/ABI 所有权模型或全局预算，T-01 提交可复现阻断与备选设计，停止依赖实现并交回范围裁定。

### HTTP 文件传输

- 以请求参数承载 HTTP 地址、路径、限额与期限，首片支持 `http://` 和回环验收。HTTP/1.1 接收支持 `Content-Length` 与 chunked；仅在允许关闭界定的响应中接受 EOF 结束。Auto 处理分段头部、chunk 边界和响应计数，含冲突 framing、截断、非成功状态的具名错误。有界期限用单调时钟。上传源文件先打开并核定长度，raw/multipart 均流式读取；回环核对 `Content-Length`、文件 part 和原字节。非幂等上传本包只发送一次。
- 下载先验证状态与长度约定，再在目标同目录排他创建 staging。完整接收、预算/校验、文件同步并关闭后才进入一次原子发布。`overwrite` 原子替换，`fail` 使用 OS 不覆盖的提交操作，禁止先检查后覆盖或先删目标。网络/写入/同步/发布失败和发布前取消保留已有目标或保持缺席，并清理 staging；清理失败独立报告残留路径。发布成功后的迟到取消不回滚。首包以单笔同步入口验收，不扩大为旧版跨传输队列仲裁。
- 正偏移续传要求目标实长等于 offset，请求 `Range` + `Accept-Encoding: identity`，按旧合同可带强 ETag 或 Last-Modified 的 `If-Range`。合法 `206` 校验起点、末尾、总长和实际字节，分块复制前缀进入 staging；返回 `200` 时重下完整体；`416`、坏/短范围、弱 ETag 和错前缀不能提交。下载计数包含已校验前缀，上传计数只含实际文件数据。

### 旧版兼容矩阵

| ID | 旧入口／原用例 | 本包兼容承诺 | 路径特有行为 |
|---|---|---|---|
| C-01 | `http.download(url,path) -> bool`，`plan349_tests::test_http_download` | 新包提供同形的同步 `download` 兼容入口；2xx 且已发布返回 `true`，失败 `false`。回环响应与目标文件逐字节相等。 | 旧 `use auto.http` 的自动装载与旧 VM yield 调度另记；新用例显式导入正式包。 |
| C-02 | `http.download_resume(url,path,offset) -> bool`，`plan349_tests::test_http_download_resume` | 新包同步兼容入口接收受检 offset，保留旧合法非负值、`206` 拼合和 `200` 重下的输出校验；`416` 和不匹配失败保旧。 | 保留旧 VM i32 offset 限制事实，新增逻辑使用显式宽度并验溢出。 |
| C-03 | `http.upload -> Response`，`plan349_tests::test_multipart_file_functional` | 行为等价：真实文件以默认 `file` part 上传，保留文件名、载荷、HTTP 状态与有界响应体。本包另验 raw；端点读取整份请求并断言 multipart 文件内容。 | 完整旧 `Response` 方法族、builder 链及 Rust `u32` 门面保持 legacy，新增入口返回类型化收据。 |
| C-04 | `transfer_download` + `transfer_wait`，`plan727_vm_transfer_download_wait_success` | 新入口同步返回等价终态，验证状态、`bytes`/`total`、错误类别和已有目标的原子替换。 | 不用同步结果充旧非阻塞提交、进度单次交付、JSON 收据 ABI、异步 future 或句柄 Drop 的兼容证据；这些义务继续登记。 |

四条替代用例均覆盖真实 Windows 路径 `root\run\notes\transfer\…`（`r/n/t` 开头段）、Unicode 与普通路径。若夹具把路径转成 Auto 源字面量，另验证回转并用缺少转义的对照变红。合并后逐项回链到原用例和迁移台账。未覆盖的 legacy 入口、预算、生命周期及目标维持各自状态。

### 规范增量

| ID | 动作 | Spec | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-byte-stream-io.md` | 冻结字节缓冲/视图、流状态、预算、错误和选择规则，供多个消费者复用。 | AC-01、02、05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 补真实文件端口、staging 原子发布、传输计费和逐端来源。 | AC-02、03、05 |
| SD-03 | modify | `docs/specs/ace-migration/m2-stdlib-network.md` | 用核验过的 HTTP 文件传输切片替换相应 pending，登记默认 WinSock、范围和其余缺口。 | AC-03、05 |
| SD-04 | modify | `docs/specs/stdlib/design/http-file-transfer.md` | 四项逐一引用新证据，保留旧合同和未接替 API，允许按实际覆盖讨论后续退役。 | AC-04、07 |

## 6. 测试设计

同一 `.at` 工程及库版本，按目标装配薄端口。永久用例由各任务挂到既有 conformance 入口，底层故障注入和真实 I/O 分别观察。真回环用例由独立测试服务器同步确认监听就绪，临时目录独占，避免公共网络与固定端口。校验预期来自测试输入和独立读盘/报文分析，不由被测 Auto 程序自己生成。

| ID | 入口与输入 | 独立预期 | 适用路径／任务 |
|---|---|---|---|
| V-01 | 普通多文件包导入，空缓冲、NUL、`0xff`、边界切片、端序与 varint 公共操作，加上越界和非法借用。 | 字节和游标逐项相等；截断/溢出/越界走约定拒绝，失败后原数据和游标一致；逃逸前置拒绝。 | 三端同源 + A2PY，T-02 |
| V-02 | 同一 `copy` 在受控端口和真实文件/TCP 上运行。注入短读/写、暂未就绪、零进展、EOF、停滞、错 handle/跨来源、重复关闭和缺授权。 | 传输字节相等；短写后继续剩余区间；期限/取消/EOF 可区分；越权零派发；正常、拒绝、失败均核资源关闭与高水位。 | 三端真实腿 + 适用来源，T-03、T-06 |
| V-03 | 四条旧源对应输入。回环 `200` 下载（分别以长度、chunked 和允许的 EOF 分帧）、合法及坏 `206`、`200` 重下、`416`、multipart 上传与替换旧文件，加 raw、Unicode/Windows 路径和受控缺转义。 | 读盘和回环请求逐字节核验；Range/If-Range 与 multipart 元数据正确；成功态只在发布后出现；负控保旧。 | 三端同源真运行，T-04、T-05 |
| V-04 | 真实旧目标和目标缺席各做失败控制；冲突 framing、截断 chunk/响应体、超限、写/同步/发布失败、发布时已有目标。分别在实际传输停滞、发布前及发布后注入取消。 | 旧文件哈希保持或目标仍缺席；`on_exists=fail` 不覆盖竞争者；已发布的成功不因迟到取消丢失；句柄和 staging 收口或明确报告清理失败。 | 三端；真实中断及链路故障注入分别记录，T-05 |
| V-05 | 固定二进制载荷跨 1 MiB 和 12 MiB，确认分段报文和连续流；另测低限额正反对照。 | 回环和磁盘数据/计数吻合；常驻载荷块 ≤2×64 KiB，峰值不随体长同比增长；原接口超预算行为保持。规模取证与固定正确性用例分别执行。 | 三端 12 MiB 专项，A2PY 和适用 AV 来源运行代表文件传输，T-05、T-06 |
| V-06 | 同源工程装配/产物来源审计，移除可选 provider 的默认路径和选定来源路径，注入缺端口或错来源。 | AV 用生产 ABC、AC 启动生成的 Windows PE、A2R 启动真实 `rustc` 产物；记录源闭包和导入/依赖。OS 适配与共享算法可追溯，无业务外库回落，缺端口/错来源具名拒。 | 三端主验；A2PY 真解释器、AV/C/Rust 实际切换，T-06 |

- Windows 主矩阵为 AV 默认、AC、A2R 的 V-01 至 V-06，逐端记录字节、状态、错误类别和资源。A2PY 保既有新增公共能力适用要求，验证同模块和实际 transfer 入口。AV/C 与 AV/Rust 分别验证本包所用实际平台端口、真实文件/回环和来源释放；纯 Auto 计算复用并核同一源码身份，不复制算法。同一失败语义须覆盖适用路径，故障注入允许复用已有对照。原 A2C 义务和可运行近邻保留，完整对齐按 M2-B 增强口径列示。Linux 记具名 `NOT_RUN` 交 1063，Windows 禁跑 WSL/Linux 用例。
- 固定组经 `cargo t --list` 核对。冻结候选计划运行 `cargo t ace-stdlib stdlib ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x ace-runtime ace-abi`；如实际改动涉及工程/SDK 入口，加入 `ace-m2-build`，涉及普通语言对齐适配时加入对应 `case-av-language-parity`、`case-a2r-language-parity` 或 `case-a2py-language-parity`。回放 `bstr_1064`、`stdlib_sys_973`、`net_974` 及本包命名反例。若修改旧门面，增跑对应 `http`、`a2r-std`。规模用例按仓规走 `cargo t ace-perf` 的具名 `::performance::` 路径，单实例，不附加整套性能门。T-06 定稿合并组并记录选择理由。
- 上述 V-01 至 V-06 均为计划验证。本轮只读源码、规范与旧用例并列出固定组。记录各组的选中/实跑/排除数、产物身份、阶段耗时和原始退出状态；跨端共同输出不替代独立预期。

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**。缓冲与视图是运行期保证（裁定 2）：不透明缓冲句柄加受检区间，有可批量写入任意字节的入口。释放、复用或换代后，旧区间访问具名失败且零修改；覆盖越界、错实例、重复释放，以及含 NUL 和无效 UTF-8 的 64 KiB 数据。端序与 varint 符合 B-02。V-01。（§9 复审：满足，`buffer_1147` AV/A2R/A2PY）
- [ ] **AC-02 · owner_stage=work——具名部分（待用户裁定）**。流状态可区分暂未就绪、超时、取消、I/O 错误和不支持（裁定 5）；发布前取消保住目标并清理 staging，发布成功后的迟到取消按已提交处理。V-02。**已满足**：暂未就绪（`-10`）/I/O 错误/不支持三态可区分（`wait_1147` 5 例）。**未满足**：超时与取消在 Auto 层不可区分、"发布前取消清 staging/迟到取消按已提交"无实现载体——**已裁定（2026-12-01）选 B**（见 §10 裁定 8）：调用方期限用单调时钟绝对截止点、重试共用同一期限，`-10` 暂未就绪、`-11` 到期，取消沿宿主运行终态；实现由后继承接，登记 D-1147-03。本项仍按部分交付归档，不冒充已交付。**后继闭合（2026-12-02，[PLAN-1180](1180-m2-ac-network-and-transfer-completion.md) `ba3dd8e1e7`）**：四端（AV/AC/A2R/A2PY）绝对期限 `-11` 与发布提交点前/后取消及受控清理失败已实证闭合，D-1147-03 已关闭。
- [x] **AC-03 · owner_stage=work**。AC 能力接线（裁定 4）：显式能力经 `MnDriver::build_checked` 传到 lowering。同一普通工程在授权后文件往返成功，缺授权时拒绝且无文件副作用。V-02a。（§9 复审：满足，T-02b 真实 PE + 三组反控）
- [x] **AC-04 · owner_stage=work**。传输预算（裁定 1）：新增显式授权、按传输实例计费的 I/O 路径，平台层分别约束文件与网络 I/O，Auto 层算有效载荷。每笔默认 16 MiB、单次 ≤64 KiB、最多两个载荷块。三端真实 12 MiB 通过，低限额具名拒绝，旧入口仍在 1 MiB 拒绝。V-05。（§9 复审：满足，`xfer_1147` 7 例；读侧按请求量计费见 D-1147-02）
- [x] **AC-05 · owner_stage=work**。原子发布（裁定 3）：新增发布操作，区分 `fail-if-exists` 与 `overwrite`，沿用 `replace` 签名，两种模式都从目标同目录的 staging 提交。并发同目标的 `fail-if-exists` 至多一个成功，已有目标内容完整，失败方清理 staging。V-04。（§9 复审：满足，`publish_1147` 7 例含跨进程同目标至多一成功）
- [ ] **AC-06 · owner_stage=work——具名部分（待用户裁定）**。Windows AV/AC/A2R 三端真实下载、续传、raw/multipart 上传主链，C-01 至 C-04 有原用例到新入口和实际文件/报文结果的映射；A2PY 跑代表用例。Linux 记具名 `NOT_RUN`。V-03、V-06。**已满足**：AV/A2R/A2PY 下载、续传（含 If-Range）、raw/multipart 上传、chunked/EOF 分帧、C-01…C-04 与差异映射、A2PY 代表用例，Linux 记 `NOT_RUN`。**未满足**：AC 端网络体——**已裁定（2026-12-01）选 (a)**（见 §10 裁定 8）：只对实际可达且显式授权的网络调用启用普通 AC 的最小 `ws2_32` 导入审计，最小实名符号集由链接后的真实 PE 核定；实现由后继承接，登记 D-1147-04。AC 文件正控已在授权普通车道交付，不冒充 AC 下载腿。**后继闭合（2026-12-02，[PLAN-1180](1180-m2-ac-network-and-transfer-completion.md) `ba3dd8e1e7`）**：普通 AC 真实 PE 已打通受权 TCP（13 符号实名 `ws2_32.dll` 审计、零序号导入）与同源 HTTP 下载/续传/上传/失败保旧及三条负控，并补齐 V-03 缺转义负例，D-1147-04 已关闭。
- [x] **AC-07 · owner_stage=review**。独立复审逐条核 AC-01 至 AC-06，重放三端代表性的成功与失败控制，绑定冻结提交和证据身份。
- [x] **AC-08 · owner_stage=merge**。冻结验证通过后落主并沉淀 Spec，回链 PLAN-1068、PLAN-982 与 Linux 交接，归档并清理。

## 8. 执行步骤

确认后从第一个未勾选的任务开始。当前 harness 若提供原生 TODO，先登记以下任务 ID。r2 的执行顺序：AC 能力接线与文件正反控、内存缓冲、取消探针并行推进；然后 TCP 端口、传输预算、原子发布；再用最小同源工程证明磁盘与回环闭合；最后做下载、续传、上传与规模档。接缝若要求改变全局授权模型或 MIR/ABI 所有权合同，在该点单独评审后停下。

测试安排：保留 10 秒门。先在空闲机器复测；按后端复用身份固定、可核验的 A2X 装配，把纯 I/O 语义检查留在快速组；确需真实 `rustc`/Python 的产品用例接入现有 `ace-toolchain` 显式组，保留真正的冷启动证据。

- [x] T-01 核定正式入口与平台接缝
  - `owner_stage=work`，r1 完成。探针 `experimental/ace/crates/av/tests/cases/io_seam_1147.rs`（`0d938f3216`），阶段矩阵与五项停止条件见 §9。未决：四个 A2R 用例 9.2–10.2s、取消未探测，由 T-03、T-04 接手。
- [x] T-02 传递 AC 显式能力（能力入口与构建期反控完成；同一工程的真实 PE 正控由 T-02b 交付——复审把正控归到 T-02b，本行据此收口）
  - `owner_stage=work`。`MnDriver::build_checked_with_capabilities` 与三组构建期反控已落（`33d4a5f486`、`a70471e4fd`）。
- [x] T-02b 闭包发射路径的受检 PlatformCall
  - `owner_stage=work`，裁定 6(a)。在实际发射接缝补能力（`closures_lower.rs`、`closures_driver.rs`），按所需平台调用链接 `mn-platform-shim`，发射模式、平台调用集合与 shim 身份进产物缓存键；原冻结入口不变。构建期按入口可达平台操作核定能力（含可达闭包与间接调用）。同一普通工程：授权后生成并运行真实 PE，文件写/关/重开/读回逐字节一致；缺授权无 PE、无文件副作用；无关授权被拒；原闭包与容器回归通过。AC-03。
  - `owner_stage=work`。给 `MnDriver::build_checked` 增加能力入口（`native/src/driver.rs`），把能力传到 lowering 与执行期授权；用同一普通工程做文件往返正控与缺授权反控（无文件副作用）。AC-03。
- [x] T-03 实现缓冲、受检区间与批量写入
  - `owner_stage=work`，依赖 T-01。不透明缓冲句柄、游标、端序与 varint、批量写入入口；换代后旧区间具名失败。V-01，含 64 KiB NUL 与无效 UTF-8。同时把 A2R/A2PY 探针的装配成本降到 10 秒门内或转入 `ace-toolchain`。AC-01。
- [x] T-04 取消与超时探针
  - 注：T-03 完成后的证据见 §9 的 T-03 记录。
  - `owner_stage=work`，依赖 T-01。先用可控等待的探针查清单调时钟、取消信号与等待接口可复用到哪一步，产出决策记录；再决定是否追加平台操作。验收口径按 AC-02。实现流协定与 `copy`。AC-02。
- [ ] T-05 交付各后端 TCP（A2R 与 A2PY 完成并于三端回环验证；AC 普通车道网络体待 §10 的 ws2_32 审计裁定，未闭合）
  - `owner_stage=work`，依赖 T-02。把现有 AC TCP 能力接入普通工程；补 A2R、A2PY 端口。AV 先交阶段证据。AC-06。
- [x] T-06 实现按传输计费的预算路径
  - `owner_stage=work`，依赖 T-02、T-05。显式授权的传输实例计数器接进四端实际平台端口；旧入口 1 MiB 不变。V-05 的 12 MiB 与低限额正反控。AC-04。
- [x] T-07 实现原子发布
  - `owner_stage=work`，依赖 T-02。新增发布操作与 `std.file` 包装；并发同目标 `fail-if-exists` 用例。AC-05。
- [x] T-08 闭合最小同源工程
  - `owner_stage=work`，依赖 T-03…T-07。一个普通多文件工程经同一正式包入口在三端完成缓冲 → 文件 → TCP → 关闭的往返，磁盘与回环数据由独立对端核对。AC-02…AC-05。
- [x] T-09 实现 HTTP 文件事务与兼容入口（报文解析、GET/续传/chunked/EOF 下载、raw/multipart 上传、C-01…C-04、协议级收据三端通过；examples 工程已编译钉住）
  - `owner_stage=work`，依赖 T-08。HTTP 报文、raw/multipart、续传、原子提交，`download`/`download_resume`/`upload`/同步 `transfer` 入口；`examples/stdlib/file-transfer/` 作为真实客户端工程。V-03、V-04，规模档进 `::performance::`。AC-06。
- [x] T-10 接替旧用例并定稿交付矩阵（C-01…C-04 源审计与映射、四组回放 48/50、SD-01…SD-04 差量已整理）
  - `owner_stage=work`，依赖 T-09。C-01 至 C-04 的映射，V-06 来源审计，回放 `bstr_1064`、`stdlib_sys_973`、`net_974` 与 `io_seam_1147`，把真实 `rustc`/Python 产品用例接入 `ace-toolchain`，整理 SD-01…SD-04 差量。AC-06。
- [x] T-11 独立复审（清单审计、遗漏扫描、健康检查、冻结组门禁与 1147 白名单重跑；结论 pass-with-named-open-items）
  - `owner_stage=review`，依赖 T-10。AC-07。
- [x] T-12 合并、沉淀与清理（合并提交 `7b0e43b2a6`；合并树白名单 95/97；specs 已沉淀；worktree/分支/组目录/计划材料已清）
  - `owner_stage=merge`，依赖 T-11。运行冻结候选门，落主、核对规范与交接、归档和清理材料。移除工作树前执行 `wt-guard.ps1`。AC-08。

## 9. 复审记录

### T-11 独立复审记录（2026-12-01；代码冻结 `01791c2d9c`）

**清单审计（逐条对代码与证据，不看已勾选的框）**

| 验收 | 结论 | 证据/缺口 |
| --- | --- | --- |
| AC-01 | 满足 | `buffer_1147`（AV/A2R/A2PY）：不透明句柄、受检区间、换代/释放/错实例/越界的具名失败与零修改、64 KiB NUL/0xFF/坏 UTF-8、端序与 varint |
| AC-02 | **部分** | 暂未就绪（-10）/I/O 错误/不支持三态可区分（`wait_1147` 5 例）；**超时与取消不可区分**，"发布前取消清 staging/发布后迟到取消按已提交"无实现载体——待 §10 A/B/C 裁定，登记 D-1147-03 |
| AC-03 | 满足 | T-02b：授权普通包生成并运行真实 PE、文件写/关/重开/读回逐字节一致；缺授权无 PE 无副作用；无关授权被拒（`io_seam_1147_file_roundtrip_ac_explicit_capabilities_roundtrip` 等 4 例） |
| AC-04 | 满足 | `xfer_1147` 7 例：12 MiB 三端通过、1 MiB 三端具名拒绝、旧入口仍 1 MiB；收据把协议头/体分开（D-1147-02 记读侧按请求量计费） |
| AC-05 | 满足 | `publish_1147` 7 例：overwrite / fail-if-exists / 跨目录拒绝 / 并发同目标至多一成功且失败方清 staging |
| AC-06 | **部分** | AV/A2R/A2PY 的下载、续传（含 If-Range）、raw/multipart 上传、chunked/EOF 分帧、C-01…C-04 与差异映射、A2PY 代表用例均满足；**AC 网络体**待 §10 ws2_32 裁定；Linux 具名 NOT_RUN |
| AC-07 | 本记录 |
| AC-08 | 待合并 |

**遗漏/延后/Workaround 扫描**

- V-03 的"受控缺转义"负例未做（SD-04 已具名，四项旧用例退役登记须等它补齐）。
- `206 + chunked` 不接受（缺 Content-Length 即 1601）；分帧下载的收据总量取解帧后长度。
- 兼容 C-02 不带 If-Range（旧合同同形）；强验证器只在 `resume_checked`。
- 上传响应声明 >64 KiB 直接 `-35`（不读丢弃）；无长度响应按 EOF 读到关闭。
- `dl_class` 以"收据里已解析到 HTTP 状态"判类 1——这是对"续传失败码为正值"的显式归类，代码注释已写明，不是隐式兜底。
- 下载失败时收据 `bytes=0`（事务已回滚，不报半截进度）。
- `std.http` 只接受 `http://` + ASCII host，无百分号解码/IPv6；重定向/TLS/代理/连接池不在本包。
- URL 走查与 host 构造遵守"派生 Str 只在父值存活期内有效"：单次走查写 List，最后 `decode_utf8` 造独立 host（早先的 -8 连接失败即此因）。

**健康检查**：本计划改动的文件无调试残留（临时 `debug_*`/diag 打印已删）；`cargo check` 无本文件新警告；仓不强制 rustfmt（未改动的 `same_1147.rs` 同样不通过检查），改动沿用周边风格。

**冻结组门禁**（prepared，10 组 5080 例）：ace-stdlib、stdlib、ace-semantics、ace-lowering **4 组 PASS**。其余 6 组的红/横幅**全部为基面既有或组级环境**，逐条对账：
- ace-source 2 红 = D-1154 记录的既有 2 红（`packages_reject_private_access…`、`age_package_legacy_list_default_types…`）。
- ace-av 3 红 = D-1147-01 的 2 条 console 车道（已证明与本计划无关）＋ D-1097-19 的 `p107_chart…`（干净 master 可复现）；组横幅 FAIL 是 `vctip.exe` 残留（D-1108-01 同款，策略不放行工作负载例外）。
- ace-native 23 红 = PLAN-1142 记录的基面存量（22 条 `sched_m2_1067` 的 `mn_pio_state_address` 链接红 + 1 条 `console_out_native_1041::out01…`）。
- ace-runtime 19 红 = spec §7 记录的 master 既有 19（rust-lld CRT 符号）。
- ace-abi 29 红 = D-1068-C-RUNTIME-PIN（`0a4f68…` vs 预期 `bd260a…`，PLAN-1068/985 已在 master 独立复现）。
- ace-a2x 组超时 exit 124，已执行的 421 例全 `ok`（无测试红，是组预算/环境）。
结论：**没有一条红可归因于本计划的代码改动**；与触面直接相关的组与 1147 白名单全绿。

**1147 白名单重跑（冻结提交，`--features test-toolchain`）**：`io_seam_1147`、`buffer_1147`、`wait_1147`、`io_1147`、`xfer_1147`、`publish_1147`、`same_1147`、`httpwire_1147`、`httpfile_1147`、`http_1147_c*` 共 **97 例：95 绿**，仅 D-1147-01 的两条 console 车道既存红。

**规格影响**：`supersedes_spec_components`/`new_spec_components`/`touched_goals` 已在 frontmatter；SD-01…SD-04 已按 T-10 差量沉淀（提交 `17e7438102`）。

2026-12-01，T-12 合并与清理：分支 `plan-1147-dev` 合入 master（合并提交 `7b0e43b2a6`；两处冲突：`av/tests/conformance.rs` 取两侧并集，`native/src/collections_lower.rs` 取 master 的 PLAN-1142 T-04 正文（文本载体）并保留本计划需要的 `pub(crate)` 可见性）。合并树重跑 1147 白名单 **97 例：95 绿**，仅 D-1147-01 的两条 console 既存红；规划的五项交付（缓冲/流、传输预算、原子发布、三端 HTTP 事务、兼容入口）在冻结提交与合并树上都复现同一结果。SD-01…SD-04 已沉淀（`17e7438102`）。计划材料 `D:/autostack/plan-artifacts/plan-1147/` 的要点已折叠进本文件 §9，目录随后整删；工作树移除前跑 `wt-guard.ps1`（clean）。

**复审结论**：`pass-with-named-open-items`——交付范围内无未披露的遗漏或 workaround；AC-02 与 AC-06 的部分性由两个具名待裁定项（取消/超时 A/B/C、AC 普通车道 ws2_32 审计）造成，已在 §10 与 KNOWN-DEBT（D-1147-01/02/03）登记，不阻塞本计划归档。**后续（2026-12-01）**：两项已由用户裁定——取消/超时选 B、AC 网络选 (a)，缺口转后继承接（D-1147-03/-04），见 §10 裁定 8；本复审表作为当时快照保留。

- `stage: new | PLAN-1147 | revision: 1 | outcome: blocked | next: 用户审阅并确认草案后，work / T-01`。已对照既有规范、源码、旧夹具及固定组；实施尚未开始，无独立实现复审或运行收据。

2026-12-01，stage=work，PLAN-1147 r1，T-01 探针完成，outcome=blocked（计划 §5 停止条件被实证触发），next=用户范围裁定。

`stage: work | plan_id: PLAN-1147 | plan_revision: 1 | outcome: blocked | worktree_path: D:/autostack/.wt/lang-1147/auto-lang | branch: plan-1147-dev | base_commit: 2aef5b188f | code_commit: 0d938f3216 | dependency_revisions: 无 | task_ids: T-01 探针已提交但未勾选（见下） | evidence: 本节 | blockers: §10 的五项裁定 | next_responsible_role: user`

### T-01 探针结果（2026-12-01）

探针文件 `experimental/ace/crates/av/tests/cases/io_seam_1147.rs`（1199 行，16 个测试，提交 `0d938f3216`），已挂到 `av/tests/conformance.rs`。同一正式包入口，各端实际通过的阶段：

| 阶段 | AV | AC 普通工程车道 | A2R（rustc） | A2PY |
|---|---|---|---|---|
| 文件 open/write/flush/close/reopen/read/close | PASS | 准入拒绝（R1） | PASS | PASS |
| 已存在文件上的排他创建 | 拒绝 | 未到达 | 拒绝 | 拒绝 |
| 1 MiB 上限，写 | 第 16 块后 `-9`，磁盘 1,048,576 字节 | 准入拒绝（R1） | 无上限，20/20 块，1,310,720 字节 | 无上限，20/20 块 |
| 1 MiB 上限，读 | 第 16 块后 `-9` | 准入拒绝（R1）；console 车道 15 块后 `-9` | 无上限 | 无上限 |
| replace 覆盖已有目标 | PASS（无条件覆盖） | lower 拒绝（R2） | PASS（无条件覆盖） | PASS（无条件覆盖） |
| TCP connect/write region/read region/close | PASS，exit 6 | 准入拒绝（R1）；console 车道 native.net-unsupported（R5） | rustc 拒绝（R3） | lower 拒绝（R4） |

原文：R1 `host.unauthorized: platform capability requirement is missing`；R2 `mir.type.variant-payload: type #6 uses a nested List as an element/payload kind`；R3 `error[E0425]: cannot find function 'a2x_net_tcp_connect' in this scope`（另 4 个同类）；R4 `a2x.unsupported-expr: platform operation net.tcp_connect has no python port`；R5 `native.net-unsupported: platform.net auto.platform.net.tcp_connect.v1 is outside the native support domain`。

逐例耗时（单线程，含准备与清理）：AV 与 AC 各例 0.08–3.36s；`tcp_packages_face_av…` 8.72s；A2PY 四例 1.27–8.47s；**A2R 四例 9.22–9.90s**，在 16 并发下为 9.45–10.20s，其中 `io_seam_1147_replace_a2r` 10.204s，**超过 10 秒门**。时间主要在 `PackageA2xTarget::cold_aggregates`（每例 6.4–7.7s）。探针构建 1m06s。

探针自身的限度：
- 公开 `std.file` 没有分段的 open/read_some/write_some，逐段往返用的是它内部绑定的 `std.sysplat_win.pf_*`。
- sys 包集合里没有 `std.net`，TCP 只能写原始 `net_tcp_*` 名字。
- packages 入口没有条件 `for`，探针用了标准库的 8 路展开尾递归。
- AC 的运行证据来自 console 车道对照，不是正式入口。
- 这 8 个 `_a2r`/`_a2py` 用例今天不被任何固定组选中（`ace-toolchain` 是显式白名单）。
- 取消/超时未探测，只有静态结论：Auto 里没有可观察的取消或超时 API，`-10` 同时表示 would-block 与 unsupported。

### 触发的停止条件

1. **全局预算。** 1 MiB 运行上限在 AV（`av-core/src/platform_io.rs:6519`、`:6567`）按请求长度预检，A2R/A2PY 没有任何上限。B-04 的 16 MiB 单笔限额与"超限必须具名失败"在现有平台层不成立：AV 上所有传输停在 1 MiB，A2R/A2PY 上永远不会失败。
2. **64 KiB 块无法从 `List<int>` 逐字节填充。** 用标准库递归写法（深度 8192）：AV `platform call exceeds call depth`（max_frames 1024），A2R 栈溢出（exit -1073741571），A2PY `RecursionError`。
3. **没有不覆盖的发布原语。** `file_replace_w16` 只有两个路径参数，三端都无条件覆盖，也能发布到不存在的路径。
4. **TCP 只在 AV 有实现。** A2R 缺 `a2x_net_tcp_*` 运行时，A2PY 缺端口，AC 的网络体只在调度器车道。
5. **AC 普通工程车道连文件操作都被准入拒绝。** `MnDriver::build_checked` 不传能力集，比计划 §4 预期的"WinSock 车道"低一层。
6. **语言层没有带生命周期的 owned 缓冲/视图。** region 是普通 `int` 句柄，越界与来源只在运行期检查。另：AV 上 `let` 绑定的 `Str` 局部变量作实参被判 use-after-move，同一源码在 A2R/A2PY 可运行。

`stage: goal | plan_id: PLAN-1147 | plan_revision: r1 | round: 1 | from: drafting | to: executing | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1147/auto-lang | commit: 2aef5b188f | next: work`

### r2 修订记录（2026-12-01，用户裁决）

- 裁定 1 预算：新增显式授权、按传输实例计费的 I/O 路径，旧入口保留 1 MiB。默认载荷上限 16 MiB、单次 ≤64 KiB、最多两个载荷块；平台层分别约束文件与网络 I/O，Auto 层按协议算有效载荷。附加计数器必须接进实际平台端口。
- 裁定 2 缓冲：首版用不透明缓冲句柄和受检区间，加批量写入入口。B-01 明确为运行期保证；语言级静态生命周期另行设计。
- 裁定 3 发布：新增发布操作，区分 `fail-if-exists` 与 `overwrite`，沿用 `replace` 签名，都从目标同目录的 staging 提交。加并发同目标用例。
- 裁定 4 后端：先把显式能力经 `MnDriver::build_checked` 传到 lowering 并验证执行期授权边界，再把 AC TCP 接入普通工程，补 A2R、A2PY 端口。保留三端验收和 A2PY 代表用例。
- 裁定 5 取消：保留 B-03，先补可控等待探针再决定是否追加平台操作。
- 验收保留 Windows AV/AC/A2R 三端与 A2PY 代表用例；10 秒门保留。

2026-12-01，stage=new，PLAN-1147 r2，outcome=pass，next=work / T-02。

`stage: new | PLAN-1147 | revision: 2 | outcome: pass | changed: AC-01…AC-08、T-01…T-12 重排，§10 五项裁决写入合同 | authorization: 用户 2026-12-01 裁决，保留三端验收与 A2PY 代表用例 |
`stage: goal | plan_id: PLAN-1147 | plan_revision: r2 | round: 2 | from: work | to: executing | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1147/auto-lang | commit: 0d938f3216 | next: work`

## 10. 待澄清事项

r2 无待裁定项。若接缝要求改变全局授权模型或 MIR/ABI 所有权合同，在该点单独评审后交回。

### 裁定 6（2026-12-01 T-02 停点）——用户裁定：选 (a)，限定在显式授权的 AC 普通包工程入口

- 给闭包/容器发射路径补齐受检 `PlatformCall`，复用现有平台 shim 和调用约定。`Arm::Language` 遇到闭包或容器指令同样进入闭包发射器，这解释了 (b) 只切 `Arm` 仍遇到同一拒绝；能力补在实际发射接缝，按所需平台调用链接 shim。
- 发射模式、平台调用集合和 shim 身份纳入对应的产物缓存键。原冻结入口继续走原发射路径。
- 裁定 4 的同一普通工程要求继续有效；console 车道留作诊断对照。
- **构建期授权**：按入口实际可达的平台操作核定所需能力，包括可达的闭包和间接调用；`std.sys` 的装配声明只用于解析和绑定。缺任一所需授权，在生成 PE 前具名拒绝。验收用同一工程跑授权成功、缺授权拒绝、无关授权三个对照。
- **执行期**：保留 1147 自己的传输约束，在新传输端口按会话和句柄检查操作、预算与发布条件，验证拒绝发生在文件副作用之前。"授读拒写"涉及新的全局能力模型，单独评审。T-02 的构建期收据只证明构建期边界，执行期收据等真实 PE 跑通后再收。
- **顺序**：先做到最小闭环，同一普通包生成并运行真实 Windows PE，文件写入、关闭、重开、读回逐字节一致；缺授权时无 PE、无文件副作用；原闭包和容器回归通过。随后接 TCP，并单独复核原子发布仍碰到的 `variant-payload` 阻塞。

执行细节（原停点记录，留作历史）：

授权通过后，普通包工程的路由是闭包 native 车道（HIR 域 Closures，`Arm::Numeric`），该车道三处都不支持平台调用：`closures_lower.rs:362-426` 的指令白名单（冻结集与 language 扩展集都无 `PlatformCall`）、`closures_driver.rs:429` 的冻结 `emit_unit_coff`、`closures_driver.rs:436-446` 的链接输入（无 `mn-platform-shim`）。这不是全局授权模型，也不是 MIR/ABI 所有权合同，但改动等于让冻结的闭包车道新增平台调用指令与链接输入。
- (a) 给闭包 native 车道加 `PlatformCall` 发射与平台 shim 链接。触及上述三处，影响所有经该车道的原生程序。
- (b) 让带平台导入的包工程改走已有平台调用的车道（language 发射）。未提交的试验里同样的拒绝仍在，需进一步定位。
- (c) 首包的 AC 文件腿只认 console 车道证据，AC-03 的"普通工程"放宽。与裁定 4 相悖，不建议。

2026-12-01，T-04 探针记录（提交 `df684271b0`，`wait_1147.rs`，5 例全过）：

| 探针 | 观察 |
|---|---|
| 时钟与睡眠（AV） | `mono_ms` 单调；`sleep_ms(60)` 返回 0，实测经过 ≥50ms 且 <3s。2.8s |
| 暂未就绪 vs 数据（AV） | 对端 900ms 未发数据时 `net_tcp_read_into` 返回 **-10**（WOULD-BLOCK），程序继续；后一次读得 5 字节。4.7s |
| 宿主取消（AV） | 取消发生在 20ms 睡眠循环中段，运行以 `Cancelled` 结束，取消点之后本应创建的 `after_cancel.bin` **不存在**（无文件副作用）。2.6s |
| I/O 错误 vs 暂未就绪（AV） | 缺失文件、已释放文件句柄、非法 socket 句柄均为负码且**都不是 -10**。2.6s |
| 时钟与睡眠（A2R 真实 rustc） | 同一源码 exit 0、`value:0`。9.4s，已入 `ace-toolchain` 白名单 |

决策记录（B-03 的可用面与缺口）：

- **可用**：单调时钟与带取消的睡眠（AV/A2R，AC console 车道同样具备）；文件与网络读写的"暂未就绪"用 -10；I/O 失败用 -2/-3/-4/-8 等具名码；宿主取消使运行以 `Cancelled` 终止，且取消点之后的副作用不出现。
- **缺口**：`-11 ERR_TIMEOUT` 目前只由进程等待/读取的期限返回，文件与网络没有调用方期限；网络读在静默窗口后返回 -10，无法区分"窗口到期"与"暂时没数据"；取消在 Auto 层**不可观察**（只表现为整次运行终止），A2R/A2PY/AC 车道没有取消输入。因此 B-03 的"超时、取消、I/O 错误可区分"若要成立，需要以下之一：
  - (A) 新增 `platform.cancel.poll.v1`（Auto 可轮询取消）并让被取消的操作返回与旧码不同的具名状态；四端各加一个端口。
  - (B) 新增带调用方期限的等待/读写（`net_tcp_read_into_deadline`、`file_read_some_deadline`），超时返回 -11；取消维持"运行终止"语义并在规范里写明发布前后取消的差别。
  - (C) 规范裁定取消只在宿主层可观察，Auto 层只需区分"暂未就绪/超时/I/O 错误"，取消由运行终态与发布事务（T-07）保证。
- 探针本身留下的边界：A2R 腿 9.4s 贴 10 秒门；取消探针只覆盖 AV（其他车道没有取消输入，作为缺口记录而不是跳过）。

T-04 实现（提交 `7d84f3ae7f`）：`stdlib/ace/sys/bytestream.at` 的 `copy_stream(read_h, write_h, region, chunk, limit)`。一个循环跨平台端口：读 0 为 EOF；负状态是该侧的具名码；`-10` 有界重试后报 `-24 STALLED`；短写保留偏移继续；零进展的写同样报 STALLED 不忙等；`chunk`/`limit` 越界为 `-4 BAD_ARG`；`limit` 0 表示读到 EOF。全局运行预算不动。

端口：A2R 新增 `a2x_mem_logical_len`（区域已分配长度，与 AV 台账 `logical_len` 同形）；A2PY 新增 `mem.logical_len` 端口（lowering 映射、运行时表与实现、目录）。

证据（`io_1147.rs`）：4 KiB 文件拷贝，宿主逐字节回读一致——AV 2.5s、A2R 真实 rustc 12.9s、A2PY 真实 Python 11.5s；`limit` 300 截断到 300 字节；70000 的 chunk 返回 BAD_ARG。两个真实工具链腿已入 `ace-toolchain` 白名单。

回归：`ace-native` lib 25/25、`infra-fixed` PASS。`ace-core` lib 有一条基面既有红 `packages_reject_private_access_const_assign_store_export_and_templates`（期望 `source.module-path`、实得 `source.module-missing`），已在 master `d48d169745` 上复现同样失败，与本改动无关。

仍未解决、待裁定：取消在 Auto 层不可观察（(A) 新增取消轮询端口 / (B) 带调用方期限的读写 / (C) 规范裁定取消只作运行终态）。T-07 的发布事务再补"发布前取消保目标、发布后迟到取消按已提交处理"。

2026-12-01，T-05 第一段记录（提交 `4ad0be1ecf`）：

- **A2R 完成。** 运行时补齐降级代码已经调用的四个 net stub：`a2x_net_tcp_connect`（有界 5s 连接后转非阻塞，静默读返回 -10）、`a2x_net_tcp_write_region` / `a2x_net_tcp_read_into`（PIO 槽位，短写保留调用方偏移，逻辑长度随读增长）、`a2x_net_tcp_close`（二次关闭为已释放）。原来钉"无运行时"的 packages 面用例改为真实回环：五字节写出、五字节读回、close 0、二次 close -6，`value:6`。14.4s，工具链腿。
- 探针源码对 -10 加了小睡重试；测试**总是**释放 echo 服务端的 accept，避免客户端失败时 join 永久阻塞——第一版正是这样挂到 nextest 慢超时的。
- 两处编译错误修正：`to_socket_addrs` 需要 trait 在作用域内；`pio_slot` 是 unsafe。

**T-05 第二段（提交 `c0ec7035f4`）：A2PY 文本参数端口 ABI 与四个 TCP 端口。**

- **ABI 定义**：文本参数在目录里声明为 `ty: "str"`、方向 View；实参以 lowering 产出的文本值（bytes / `A2xOwnedStr`）到达运行时，处理器用 `a2x_as_bytes` 严格解码。端口语义版本固定为 1（与目录一致），模式元组必须与目录逐项相同——第一版写成 2 就被 `PortContract` 拒绝，已修正。
- **四个端口**：`net.tcp_connect`（有界 5s 连接后非阻塞）、`net.tcp_write_region` / `net.tcp_read_into`（PIO 槽位；静默读 -10，读时逻辑长度增长）、`net.tcp_close`（二次关闭为已释放）。
- **证据**：原来钉"无 python 端口"的 packages 面用例改为真实回环，同一源码在真实 Python 上五字节写出/读回、close 0、二次 close -6，`value:6`，14.3s；echo 服务端同样有"必释放 accept"兜底。
- 回归：`a2x-python` lib 2/2；`io_1147` 四条拷贝腿全过（AV 两例、A2R 25.2s、A2PY 23.5s，并行下测得）；TCP 三例全过（AV 13.1s、A2PY 19.3s、A2R 20.7s，三个工具链腿并行测得，单独约 14s）。

T-05 剩余范围：

2. **AC 普通车道**仍没有网络体。授权路由链接的是 `emit_platform_shim_coff()`（`uses_net=false`）；带网络体的变体是 `emit_platform_shim_with_net(true)`。已核实的第二道墙是 **PE 导入审计**：`audit_pe_imports_with` 只允许 `kernel32.dll` 与 `bcrypt.dll` 两个 DLL，遇到 `ws2_32.dll` 直接 `pe.audit.forbidden-dll`（`platform_io.rs:2060-2135`）；调度器车道的审计同样是 kernel32-only（`SCHED_KERNEL32_IMPORTS`），**已查明（2026-12-01，选项 (b) 的调查结果）**：调度器车道的网络 PE **今天没有任何导入审计**——`sched-runtime/src/net.rs` 直接使用 WinSock（`WSAStartup`/`WSAPoll` 等），但 `crates/native/tests` 里没有任何用例把网络 PE 送进 `audit_sched_pe_imports`；而该审计只允许 kernel32/bcrypt，真送进去会 `pe.audit.forbidden-dll: ws2_32.dll`。因此不存在可复用的既有策略，(a) 是一项**新的**车道级安全契约（允许 `ws2_32.dll` 及其最小符号集），需要用户裁定；本计划不擅自放宽。T-05 的 AC 网络腿保持未闭合。
3. AV 已由 T-01/现有证据覆盖（packages 面回环 PASS）。

2026-12-01，T-06 记录（提交 `eec92dac69`）：新增 `transfer_begin(limit)`（0 = 默认 16 MiB；负值或嵌套为 -7）、`transfer_stat(0|1|2)`（limit / 文件字节 / 网络字节）、`transfer_end`。打开期间，文件与网络的读写端口把请求记到**该传输的限额**上（单次仍 ≤64 KiB，因此在途最多两个 64 KiB 载荷块），全局运行总量不被传输路径消耗；不打开传输时，所有端口保持原 1 MiB 行为。计费点落在真实派发处：AV 台账（文件/网络读写四处）、A2R 运行时槽位、A2PY 端口处理器（文件读写与网络收发）。AC 保留具名不支持的符号臂，等其车道接通。

证据（`xfer_1147`，7/7）：12 MiB 经一个传输写入且宿主看到完整 12 MiB——AV 2.6s、A2R 13.3s、A2PY 11.8s；1 MiB 限额在 AV/A2R/A2PY 都以 `-9` 拒绝并恰好停在 1,048,576 字节；不打开传输时同一程序仍在 1 MiB 拒绝（AV）。四个工具链腿已入 `ace-toolchain` 白名单。

未覆盖：Auto 层的协议级有效载荷计算（HTTP 头/体分开计）随 T-09 落地；AC 的传输端口随其网络车道。

2026-12-01，T-07 记录（提交 `e9ff124549`、`fd6001627d`）：新增 `file_publish_w16(src窗口, dst窗口, mode)`——0 = 覆盖（原子替换 + OS write-through），1 = fail-if-exists（原子不覆盖提交）。AV 台账拒绝跨目录的 staging（-7），提交因此是同文件系统的一次 rename；A2R 用 rename / hard-link-then-unlink 镜像，A2PY 用 `os.replace` / `os.link+unlink`；AC 保留具名不支持符号、7×i32 shim 签名与桩。`std.sysplat_win` 增加 `pf_publish` 包装。

证据（`publish_1147`，5/5，AV）：覆盖把既有目标替换为 staging 字节并消耗 staging；fail-if-exists 对既有目标返回 `-8`、目标逐字节不变、staging 保留给调用方清理；目标缺失时提交成功；跨目录 staging 返回 `-7` 且不产生目标；**并发对照用两个真实进程**同时向同一目标做 fail-if-exists——恰好一个提交成功、目标为胜者载荷逐字节一致、恰好一个 staging 存活（另一个被提交消耗）。并发用例用 `#[ignore]` 的 helper + `--exact` 子进程实现（AV 执行器不是 `Send`）。

**T-07 收尾（提交 `54baa66c0d`）**：A2R 的"返回 0 无效果"是**探针错误**而非运行时错误——A2R 程序把结果打印为 `value:N` 且进程恒 exit 0，之前按进程退出码判读把拒绝读成了成功。改为解析 stdout 后，A2R 的拒绝恰为 `value:1008`（-8），覆盖消耗 staging、fail-if-exists 保留 staging 且目标不变。A2PY 缺的是 `file.publish_w16` 的目录行（lowering 与运行时表已有），补齐后两条腿均通过：覆盖 `value:0` 且目标为 staging 字节，拒绝 `value:1008` 且目标完整、staging 存活。两条腿已入 `ace-toolchain` 白名单。临时诊断已从运行时移除。

未完成的小项：Auto 层 `std.file.publish` 公开包装（`file.at` 已导入 `pf_publish`），待随 T-09 一起补。

2026-12-01，T-08 记录（提交 `efbe956e42`）：普通两文件工程（`main.at` + 辅助模块 `wire.at`）经同一正式包入口与 std 系统集装配。流程：`std.buffer` 建载荷 → 写文件 → 重开读回并逐字节校验 → 连接回环对端、发送同一缓冲区域、把回显读入第二个缓冲并校验 → 关闭。宿主是独立对端：echo 服务端断言收到的 300 字节等于载荷，测试再独立读回程序留下的文件。

证据：AV 3.2s、A2R 14.2s、A2PY 18.4s 均 `value:0`，对端载荷与磁盘文件逐字节一致。两个工具链腿已入 `ace-toolchain` 白名单。

过程中修正的三处（均为探针/装配问题，非产品缺陷）：多文件必须走 `assemble_stdlib_sys_inputs`（1043 的 provider 源路径不装配 std 系统集）；`main` 需显式 `use wire.check`；`pump` 把 `check` 的成功返回值 `-1` 当结果返回，已改为成功返回 0。

2026-12-01，T-09 第一片（提交 `31707688e1`）：`std.httpwire` 提供共享的 HTTP/1.x 头部解析——CRLFCRLF 终止位置、`HTTP/1.x ddd` 状态（畸形为 -21）、Content-Length（只允许数字、至多 8 位、尾字节必须是空格或 CR，否则 -22）、以及大小写不敏感的 `Transfer-Encoding: chunked` 判定。源码面会移动 `Str` 实参，因此匹配器用显式 ASCII 字节常量而不是字符串模式。AC 侧未接入（其车道仍待裁定）。

证据（`httpwire_1147`，AV/A2R/A2PY 三端 `value:0`，2.6s / 14.7s / 12.3s）：206 + Content-Length 300、chunked 200 无长度、畸形状态行（-21）、缺终止符（-23）、`Content-Length: 3x`（-22）。

调试中修正的三处（均为实现/探针问题）：`byte_of` 取的是打包整数而非 `Str` 字节，改用 `byte_at`；模块内本地 `byte_at` 与导入同名冲突（改名 `wire_byte`）；测试字面量里写成了真换行而非 `
` 转义，以及 Content-Length 未拒绝尾随垃圾。

T-09 剩余：socket 接线（GET 下载到同目录 staging、按 Content-Length 计长、原子发布）；正偏移续传（Range/206/If-Range）；raw 与 multipart 上传；C-01…C-04 兼容入口与原用例映射；Auto 层协议级有效载荷计费（头/体分开）。

2026-12-01，T-09 第二片（提交 `953fdad519`）：`std.httpfile.download_to_staging(host, port, request, staging)` 发送调用方构造的 HTTP/1.1 请求，用 `std.httpwire` 解析头部，要求 200 + Content-Length，按长度把体流式写入同目录 staging（短体报 TRUNCATED 而非成功），随后由调用方 `pf_publish(staging, dst, mode)` 做一次原子提交。拆成两个入口是因为该源码面会移动 `Str` 实参——每个路径在调用点各用一个字面量。

证据（`httpfile_1147`，AV）：200/300 字节 GET 提交后目标逐字节一致、staging 被消耗；404 不产生目标、不留 staging；覆盖模式把既有目标替换为新体。

调试记录：探针请求必须用**数字字节**构造——Rust 字符串字面量里的 CRLF 转义会被源码规范成 LF，真实 HTTP 对端因此等不到终止符，直到墙钟预算触发。

T-09 剩余：本片的 A2R/A2PY 腿；正偏移续传（Range/206/If-Range）；raw 与 multipart 上传；C-01…C-04 兼容入口与原用例映射；Auto 层协议级有效载荷计费（头/体分开）。

2026-12-01，T-09 第三片（提交 `0242ab11f1`）：把 GET 下载腿扩到 A2R 与 A2PY——同一程序（`download_to_staging` + `pf_publish`）对同一宿主 HTTP 对端运行。200/300 字节：目标逐字节一致、staging 被提交消耗；404：`1500+404` 具名返回、不留目标与 staging。三端全过（AV 2.7s、A2R 15.6s、A2PY 13.3s，404 腿 A2R 14.3s），三条工具链腿已入 `ace-toolchain` 白名单。

T-09 剩余：正偏移续传（Range/206/If-Range）；raw 与 multipart 上传；C-01…C-04 兼容入口与原用例映射；Auto 层协议级有效载荷计费（头/体分开）。

2026-12-01，T-09 第四片（提交 `3772c4819b`）：正偏移续传。`std.httpwire` 新增 Content-Range 起点解析（跳过 `bytes` 单位词）；`std.httpfile` 新增 `copy_prefix`（把目标前缀复制进 staging）与 `resume_into_staging`（只接受 206、起点必须等于请求偏移、以追加模式写入 staging 并返回长度）。200 返回 `-28 NOT_PARTIAL`（调用方应重新整体下载），错起点返回 `-29 BAD_RANGE`，两者都不提交。

证据（AV，3/3）：300 字节文件从 100 续传，目标最终 300 字节逐字节一致、staging 被消耗；200 响应使目标保持原 100 字节（-28）；请求 100 而服务端给 50 起点时目标不变（-29）。另有 `httpwire_1147` 直接钉住 206 头的 Content-Range 起点/长度。

调试记录（均为探针/实现细节）：请求与响应头里的 CRLF 必须用数字字节（源码会规范化转义的 CRLF）；该面不支持 `else if`；Range 数字以 `-`/`/` 结尾，需要单独的区间小数解析；续传体必须以 APPEND 打开 staging，否则覆盖前缀。

未完成：A2R/A2PY 的续传腿；If-Range（当前请求不发 If-Range，弱 ETag 拒绝无从验证，如实记录为缺口）。

2026-12-01，T-09 第五片（提交 `b03026fdcf`）：续传腿扩到 A2R/A2PY（同一程序、同一 206 对端），并补 200-not-partial 的 A2R 反控。三端 12/12：206 拼接后目标逐字节完整、staging 被消耗；200 时目标保持原前缀（-28）；错起点（-29）不提交。`ace-toolchain` 白名单加三条续传腿。

2026-12-01，T-09 第六片（提交 `3b2d98b705`）：If-Range。`std.httpwire.if_range_state` 区分缺失/强/弱（`W/`）验证器；`std.httpfile.resume_checked` 在**打开 socket 之前**检查请求字节：无 If-Range 返回 `-31`、弱 ETag 返回 `-30`，因此弱验证器永远不可能被拼接提交。`resume_into_staging` 保留为不带验证器检查的原语（旧 C-02 入口用它）。共享的 `resume_core` 保证两条入口走同一事务。

证据：强 `If-Range: "v1"` + 206 → 提交（对端确认请求确实带该头）；弱 `W/"v1"` → `-30`（无对端也立即返回，证明未连接）；无验证器 → `-31`；强验证器但服务端 200（不匹配）→ `-28` 且旧目标不动；A2R/A2PY 强验证器 206 各一条。23/23 全过。

2026-12-01，T-09 第七片（提交 `cac0582f9d`）＋收据统一：流式 raw/multipart 上传。`std.httpfile.upload_file(host, port, path, head, part, tail, receipt)` 由库计算 `Content-Length = part + 文件 + tail`，按 ≤16 KiB 块流式发送，响应体上限 64 KiB；具名失败 -32…-36。收据统一为 8×u32：状态、载荷字节、总量、错误类、done、请求头/响应头/响应体字节；下载在解析头时写入事实、成功时写载荷字节。

新增 `std.sysplat_win.pf_size32`（高 32 位非零即 -1），因为该源码面没有可用的 i64→int 转换（`.to(i32)` 只在旧前端可达函数里成立；`.as` 与 `??`/`is` 表达式在 packages 面不可用）。

证据（AV 3 条 + A2R/A2PY 2 条，全过）：raw 上传请求末尾 300 字节与文件逐字节一致、收据 done=1/bytes=total=300/响应体=2；multipart 体的 `part + file + tail` 逐字节一致且带 `filename="payload.bin"`；500 → `-34`。程序内还断言 Auto 层载荷计数与平台 `transfer_stat(2)` 的关系：平台按**请求量**计读，故 net 可大于交付字节至多一个读窗口，绝不小于。

2026-12-01，T-09 第八片（提交 `b98834d82c`）：C-01…C-04 兼容入口落在新模块 `std.http`（`stdlib/ace/sys/http.at`，随 system 集装配并进冻结身份表）。`download`/`download_resume` 返回 bool；`upload`/`transfer_download` 返回错误类并填收据；`transfer_wait` 同步返回终态类。URL 只支持 `http://host[:port]/path`（ASCII）。续传保持旧合同：目标必须恰为 offset 字节，206 拼接、200 整体重下、其他状态失败。上传固定 `ACE1147BND` 边界与默认 `file` part（基名作 filename）。

调试记录（重要）：该面**派生的 Str 切片只在父值存活期内有效**——早先实现把 `substr` 结果跨多次分配持有，`net_tcp_connect` 因此拿到被覆盖的 host 字节（-8）；改为一次走查把 host 字节与请求写进 List，最后用 `decode_utf8` 造出独立 host；`?Str` 解包用 `var out` + `is` 语句（`return is …`/`is` 表达式在 packages 面不可用，A2R 还会生成类型不匹配）；`push` 的 unit 返回值不能 `let` 绑定。

证据（AV 8 条 + 工具链 3 条）：C-01 200 提交/404 false 且不留文件；C-02 206 提交、200 重下（对端两次连接，第二次无 Range）、offset 不符不发请求、416 失败；C-03 multipart 请求体逐字节一致且收据状态/字节/总量/done 正确；C-04 终态 0 且既有目标被逐字节替换、404 时保持旧目标且不收据假成功；Unicode 目标路径（`数据-1147.bin`）提交成功。A2R/A2PY 各跑 C-01，A2PY 另跑 C-03。

2026-12-01，T-09 第九片（提交 `42618b64d2`）：响应分帧补齐——`Transfer-Encoding: chunked`（十六进制长度行、块尾 CRLF、trailer 跳过）与无长度响应的 EOF 结束（每个请求都发 `Connection: close`，所以允许）。修一处记账错误：分帧路径把"已写字节数"当错误码判断（`1800 - 300` 误判），改为错误码与字节数分开。证据：chunked 300（3×100 块）与非分帧 300 都逐字节提交；C-04 对 chunked 报告 bytes=total=300；A2R chunked 腿入白名单。

2026-12-01，T-09 第十片（提交 `4f479d279b`，另含 416 修复 `427e58d459`）：`examples/stdlib/file-transfer/` 真实客户端工程（download/resume/upload 三程序 + README，含收据字段表）；新增编译钉住用例，防止示例腐烂。另加 Unicode 目标路径用例。416 用例暴露一个真实缺陷：续传成功返回的是"追加字节数"（正数），兼容层把 `1500+416` 也当成功——改为成功返回 0、收据里记字节数；416 现在失败且目标/staging 均不留。

T-10 记录（V-06 源审计 + 四组回放 + 交付矩阵），2026-12-01。

**旧用例源审计**（四条都在 legacy `auto.http` 脚本车道，经 `run_with_capture`，与 ACE packages 面不是同一前门）：

| 旧用例 | 位置 | 旧期望 | 新入口与证据 | 差异（如实登记） |
| --- | --- | --- | --- | --- |
| `test_http_download` | `crates/auto-lang/src/tests/plan349_tests.rs:84` | `http.download(url,path)` 成功打印 `true`、文件含响应体 | C-01 `std.http.download(url,path)->bool`；`http_1147_c01_*` 5 例（200/404/覆盖/Unicode 路径/工具链 C-01） | 新入口多 staging + 原子发布；旧车道仍按原样直写 |
| `test_http_download_resume` | 同文件 `:116` | 预置前 10 字节，`download_resume(url,path,10)` 返回 `true` 且拼成完整文件 | C-02；`http_1147_c02_*` 5 例（206/200 重下/offset 不符/416/工具链腿） | 新入口要求目标实长恰为 offset（旧版只给 offset）；200 由"拼接"改为"整体重下" |
| `test_multipart_file_functional` | 同文件 `:220` | 对端收到 `multipart/form-data` | C-03 `std.http.upload(url,path,receipt)->int`；`http_1147_c03_*` 2 例（AV/A2PY），对端逐字节核对 part+文件+tail 与 `filename` | 新入口返回类型化收据，不给旧 `Response` 方法族/构造链/Rust `u32` 门面 |
| `plan727_vm_transfer_download_wait_success` | `crates/auto-lang/src/tests/plan727_http_transfer_tests.rs:163` | `transfer_download(url,path,options_json)` 返回句柄、`transfer_wait` 返回 `kind:success` JSON、旧目标被替换 | C-04 `std.http.transfer_download(url,path,receipt)` + `transfer_wait(receipt)`；`http_1147_c04_*` 3 例（成功替换/404 保旧/chunked 总量） | **不是**非阻塞提交：同步终态 + 8×u32 收据，无 options JSON、无进度交付、无 future/句柄 Drop；这些义务继续登记，不用同步结果冒充 |

四条旧用例本身仍在其车道运行，本计划不改写它们；C-01…C-04 只声明"新入口行为等价 + 差异清单"。

**四组回放**（`--features test-toolchain`）：`bstr_1064`、`stdlib_sys_973`、`net_974`、`io_seam_1147` 共 50 例，48 绿；2 红均为 console 车道既存问题（`io_seam_1147_av_console_lane_tcp_region_roundtrip`、`io_seam_1147_ac_console_lane_controls`，D-1147-01；已用"把 HTTP 模块临时放回常驻 sys 集仍红"排除与本计划改动相关）。逐端 TCP/文件/缓冲穿缝（含 A2R/A2PY 真实工具链）全绿。

**回放发现并修复的真实回归**：HTTP 模块原先常驻 `stdlib_sys_files()`，而装配包的每个平台导入都会在执行前被授权——于是任何用系统集的程序（哪怕只读写文件）都继承了 `platform.net.*`，`io_seam_1147_file_roundtrip_av` 与 `bstr_1064_v_d09_file_read_bytes_cross_end` 因此报 `host.unauthorized: platform capability platform.net.read … not granted`（提交 `439d7c7bbb`）。改为 `stdlib_http_files()` + 按消费者源码选择性装配（httpwire：任一 HTTP 模块被点名；httpfile：httpfile/http；http：仅 http），两条回放与全部 HTTP 用例复绿。这正是"授读拒写"类能力范围问题，落在本计划自己的装配接缝上。

**SD-01…SD-04 差量（合并时沉淀）**：
- SD-01 新增 `docs/specs/stdlib/design/ace-byte-stream-io.md`：不透明缓冲句柄 + 受检区间与换代语义（T-03，错误码 -2/-3/-4/-6/-7/-12/-21/-22/-23）、`copy_stream` 的 -10/-24/-4（T-04）、按传输实例计费与旧 1 MiB 边界（T-06）、HTTP/1.x 头解析与 Content-Range（-21/-22/-23）、下载/续传/chunked/EOF/上传事务与具名错误（-24…-36）、8×u32 协议收据（头/体分开）。
- SD-02 修改 `docs/specs/ace-migration/m2-stdlib-io.md`：真实文件端口 + staging 原子发布（同目录检查、`fail-if-exists`/`overwrite`、跨进程竞态）、传输预算账本、逐端来源；删掉对应 pending。
- SD-03 修改 `docs/specs/ace-migration/m2-stdlib-network.md`：三端 TCP 端口（非阻塞 -10、重试纪律）、回环证据、HTTP 文件传输切片；保留缺口：AC 普通车道网络体待 §10 ws2_32 审计裁定、取消/超时不可区分待 A/B/C 裁定、重定向/TLS/代理/连接池不在本包。
- SD-04 修改 `docs/specs/stdlib/design/http-file-transfer.md`：四项旧合同逐条引用新证据与差异，保留未接替 API（旧 `Response` 方法族、builder、options JSON、异步句柄），允许后续按覆盖讨论退役。

T-09 收束说明：V-03 的"受控缺转义"（旧合同里对不完整转义路径的容错）未做具名用例；下载禁止重定向/TLS/代理/连接池仍按包边界保留（见计划 §2 范围）。规模档（12 MiB 上传/下载流）由 T-06 的传输预算用例承载，T-09 不重复。

### 裁定 7（2026-12-01 T-02b 停点）——用户裁定：选 (b)，限定在 1147 的显式授权路由，只裁剪布局输入

补充：先定位类型来源；只来自未使用声明则缩小描述符构造范围，准入/发射/接口校验/缓存身份用同一份布局结果；未调用 def 被实际装配则把裁剪推进到授权路由的单元选择并覆盖间接调用与初始化器；普通工程确实运行时用 `I64` 再单独裁定 (a)。完成条件：同一普通包生成并运行真实 PE，文件写/关/重开/读回逐字节一致；另补"仅声明未使用的 I64 不妨碍构建"和"实际使用未支持宽类型仍具名拒绝"两个对照；钉墙测试改回真正成功用例。

原停点记录：

按裁定 6(a) 补齐受检 `PlatformCall` 后，同一普通工程的授权构建依次越过：能力边界（`host.unauthorized` 消失）、MIR 准入、闭包指令白名单（不再报 `PlatformCall` 不支持）、容器域与程序级 stdlib 类型/签名（`I64` 作为声明出现），最后停在 `type outside closure layout contract`。闭包车道的 `descriptors`（`closures_layout`）还没有程序级 stdlib 签名的布局描述符。
- (a) 给闭包布局契约补这些描述符（大体是声明而未调用的 stdlib 函数签名），使授权路由能生成 PE。需要确认描述符语义与该车道 ABI 一致，属布局/类型域扩展。
- (b) 只装配入口工程实际可达的 def 与类型，避免把整张程序类型表纳入布局。触及 `units_from_checked_*` 与类型表裁剪，可能影响其他车道。
- (c) 授权路由改走已有平台调用的 language 车道（其布局契约已覆盖容器）。需要先证明同一工程在该车道能通过 `PlatformCall` 与 std 类型域。

T-02b 完成（提交 `8a07eebe91`）。类型定位：错误改为带下标与形态，首个失败项为 `type #1 i64`，来自 `std.sys` 的声明。按裁定分两步：①布局裁剪——`descriptors_reachable` 只从单元的槽位与自身签名出发、按字段/元素/payload/闭包参数递归保留，准入、发射、接口校验与缓存身份共用这一份结果；②单元选择裁剪——授权路由只装配并准入入口可达的单元（直接调用、闭包目标，以及任何带 globals/init 的单元；未匹配符号仍作普通导入）。冻结车道保持整张类型表与整套单元。

结果：同一普通包在 AC 普通车道生成并运行真实 Windows PE，文件写、关、重开、读回成功，宿主从 `rt_keep.bin` 独立读到 300 字节载荷（首字节 0，按 `i%251` 序列，尾字节 299%251）。对照全过：默认签名拒绝且无副作用；空/部分授权在首个文件操作前拒绝；**仅声明未使用的 `i64` 不妨碍构建**（成功用例的程序类型表就带 stdlib 的 i64 声明）；**实际使用的 `i64` 仍具名拒绝**（`type outside closure layout contract: type #3 i64`）。回归：`io_seam_1147` 12/12、`ace-native` lib 25/25、`stdlib_assembly_1043`+`stdlib_sys_973` 17/17。

如实标注：`io_seam_1147_tcp_packages_face_av_runs_ac_admits_no_capability` 11.46s，属 T-01 既有用例（非本次新增），仍需在 T-04/T-05 一并压到 10 秒内。PE 的 stderr 带 data/text runtime 自身的诊断输出（`LIT len=`/`TEXT-SCALARS`），与本改动无关，运行时行为以 exit 0 与磁盘字节为判据。持久 store 的缓存恢复路径（`restore`）仍按冻结准入，授权路由的持久化恢复未覆盖，登记为待办。

2026-12-01，T-02b 首段记录（提交 `54099650c3`）：`build_arm` 在调用方给了能力且模块确有平台导入时置授权路由；`admit_layouts_platform` / `emit_unit_coff_platform` 新增，授权路由承载放宽的容器域；`units_from_checked_with_platform` 与 `check_closures_interfaces` 传递平台标志；`CoffMeta::for_closures_unit_with_platform` 让缓存身份带上平台调用集合轴（`platform=1:<hash>`）；链接加入 `mn-platform-shim`（与 console/调度器车道同一对象）。冻结入口全部 `platform=false`，逐字节不变。用例 `io_seam_1147_file_roundtrip_ac_explicit_capabilities_stop_at_layout_contract` 钉住剩余布局墙（断言不含 `host.unauthorized` 与 `PlatformCall`），三个反控与 `stdlib_assembly_1043` 默认路径回归均通过（4/4，1.24–3.76s）。

另两项同点事实：授权粒度是整个 std sys 面（包装配把整套 sys973 操作声明为平台导入），无法只授 `main` 用到的能力；该车道没有运行期授权作用域，`platform.file` 同时覆盖读写删。执行期边界因此无 PE 可验。

2026-12-01，T-02 记录（提交 `33d4a5f486`、`a70471e4fd`）。新增 `MnDriver::build_checked_with_capabilities(…, capabilities: &[String])`，旧 `build_checked` 签名不变、传空授权。授权边界在 `build_arm` 内 `authorize_platform_imports`，未用到的授权不进 MIR。对照：默认签名仍是 T-01 原文拒绝；只授一个用不到的能力被拒；只授 `platform.file` 在首个文件操作前被拒、预置文件字节不变；全授权通过能力边界后停在 `closures native instruction PlatformCall … is not supported`。`driver::plan1147_authorize_*` 4 例 0.01s。默认路径回归：`stdlib_sys_973` native 10 例、`gap_closure` 4 例、`console_lane` 10 例、`stdlib_assembly_1043` 四端 1 例均通过。新增与改动用例 ≤10s。R2（`variant-payload`）仍成立。

T-01 诊断更正：`build_checked` 并非"不传能力集"，而是包工程的单元以空能力列表经 `units_from_checked` 降级，`validate_import` 必然拒绝。

占用门禁违规（子代理）：开头两次 `cargo nextest --no-run`（约 10:02–10:03）在 `lang-1172`、`ui-136` 构建期间启动，第一次取到计数 3 却未停下；此后先等空闲约 10 分钟，每次运行前计数为 0。

2026-12-01，T-03 记录（提交 `95586d709e`、`7b4b97017c`）。`stdlib/ace/sys/buffer.at` 提供不透明缓冲句柄与受检区间：容量、逻辑长度、游标与会话级代数在平台台账里，伪造或过期的 `int` 到不了字节；`reset` 与重新分配取新代数，区间携带 `(handle, epoch, off, len)`，每次访问先核来源、释放状态、代数与边界，旧区间具名失败（-12 越代、-6 已释放、-4 越界、-3 外来来源）且零修改；`write_bytes`/`read_bytes` 一次搬运任意字节（64 KiB 逐字节不可行：AV 帧限、A2R 栈、A2PY 递归）；值写入先校验整窗；收缩清零空出的尾部；u16/u32/u64 双端序与最小无符号 LEB128 拒绝截断、溢出、过长且不推进游标。AV 直接实现台账状态，A2R 映射 PIO 槽位表，A2PY 映射端口表；AC 保留具名不支持桩，等普通车道接通。

用例（`buffer_1147.rs`，同一 Auto 程序 22 项具名检查，独立金样）：AV 快腿 2.98s（17 项）、AV 批量腿 8.24s（7 项，含 64 KiB 含 NUL 与无效 UTF-8 的批量写入读回逐字节一致）；A2R 真实 `rustc` 热态 9.65s（lower 5.8 + rustc 2.1），A2PY 真实 Python 10.78s（lower 7.6 + 运行 1.3）。A2X store 根改为按 `(后端, 产物输入哈希)` 固定，重复运行命中内容寻址片段；`IO1147_COLD=1` 保留冷启动证据。8 个 T-01 用例与 2 个 buffer 腿已加入 `ace-toolchain` 显式白名单。

如实标注：A2PY 腿 10.78s 超过 10 秒门，属于用户裁定的"真实 rustc/Python 产品用例进 `ace-toolchain` 显式组、保留冷启动证据"范围，不在快速组；A2R 9.65s 贴线。T-01 的四个 A2R 用例未重测。定向回归：`ace-av-core` platform_io 5/5、`ace-native` lib 25/25、`a2x-*` 三个 crate lib 5/5。改动文件无新增编译警告（`core/source/platform_io.rs:638` 的 unused doc comment 是 PLAN-982 既有）。本轮等待占用 120s、80s、40s、0s 不等，每次运行前计数为 0。

### r1 交回的裁定（已由上述裁决回答，留作历史）

### 2026-12-01 T-01 交回的范围裁定（阻塞 T-02 及之后）

- **裁定 1：传输预算。** (a) 新增按传输计数的账本维度（四端各加 `transfer.limit(n)`/`transfer.used()`），不动全局 1 MiB；(b) 在具名能力下把文件运行上限提到 ≥16 MiB，这会突破 B-04"不提高其他平台调用的 1 MiB 默认值"；(c) A2R/A2PY 不设上限，只在 Auto 侧计数。建议 (a)。
- **裁定 2：缓冲与视图。** (a) 缓冲 = 不透明句柄 + Auto 侧游标结构，视图 = `(handle, off, len)`，生命周期降为运行期拒绝，B-01"视图不能活过 owner"相应放宽；(b) 真正的语言级视图类型，触及语法、语义、MIR、ABI。建议 (a)，并另加一个批量填充操作（如 `mem_fill` 或 `mem_write_block`）让 64 KiB 块可表达。
- **裁定 3：不覆盖发布。** (a) 新增 `file_publish_w16(src, dst, mode)` 与 `std.file.publish`，纯追加；(b) 给现有 replace 加第三个参数，改变已有操作签名。建议 (a)。
- **裁定 4：三端范围。** (a) 给 A2R/A2PY 补 TCP 端口，并给 `MnDriver::build_checked` 加能力入口、把网络体引入普通车道，这是 T-03 未列出的前置工作；(b) 首包 TCP 只做 AV，A2R/A2PY/AC 记具名 NOT_RUN，这会放宽 AC-03 的"三端真实下载"。建议先做 (a) 里的 `build_checked` 能力入口（它同时解锁 AC 文件腿），TCP 端口按端分片交付。
- **裁定 5：取消与超时。** 需要决定是否新增 Auto 可见的取消轮询操作，否则 B-03"超时、取消可区分"无法满足。未探测，待裁定后再做。
- **探针本身：** 四个 A2R 用例超 10 秒门，成本在 A2X store 装配而非探针程序；这些用例目前不被固定组选中。需要决定是拆减装配、标为显式工具链组，还是在裁定后随实现一起重写。

### 原草案待确认

- 请审阅首包范围，特别是四项旧行为迁移、首版 16 MiB 局部限额、显式 HTTP 首片和旧 `FileTransfer` 异步 ABI 保留。若认可这些范围，T-01 核定局部预算实现与端口签名；遇到超出 §5 的架构变动再带证据交回。

### 裁定 8（2026-12-01，用户裁定）——AC 网络选 (a)、取消/超时选 B；缺口由后继承接

- **AC 普通车道接 WinSock（选 (a)，D-1147-04）**：只给**实际使用且显式授权**网络调用的普通 AC 工程启用最小 `ws2_32` 导入审计；最小实名符号集由链接后的真实 PE 核定，按既有审计纪律拒绝额外 DLL、符号与序号导入。默认路由及仅文件授权路由继续用原策略。验收：同一普通工程构建真实 PE，先验 TCP 回环，再验 1147 的同源 HTTP 下载、续传、上传与提交失败负例；无网络授权、仅文件授权、额外导入符号分别做负控，未使用的声明不得扩大导入集。console 车道仍只作诊断对照（D-1147-01）。
- **读写带调用方期限，取消沿宿主运行终态（选 B，D-1147-03）**：用单调时钟的绝对截止点，重试共用同一期限；`-10` 表示暂未就绪，`-11` 表示到期，I/O 错误与不支持沿原具名码。原子发布前取消须保留旧目标、收口在途写入并清理 staging（清理失败报告可追踪路径）；发布成功后，迟到取消保留已提交结果。逾期重试不得刷新截止点。
- **小项沿原归属**：V-03 的"缺转义"负例保留具名；console 两条红（D-1147-01）由原 owner 处理；读侧继续按请求量计费，差额可随多次短读累积（D-1147-02），协议收据另记实际头/体字节。
- **交接**：1147 已合入并归档（合并 `7b0e43b2a6`）。AC-02 与 AC-06 以**部分交付**保持（§7 未勾选、具名），上述两项实现归 1147 后继：AC 网络体由普通 AC 平台 I/O 生产方按 D-1147-04 交付，期限/取消与发布事务由流式 I/O 与传输事务交付方按 D-1147-03 交付；归档时为两项核对关闭记录。

2026-12-01 后继立项：[PLAN-1180](../1180-m2-ac-network-and-transfer-completion.md) 承接 D-1147-04、D-1147-03 及 V-03 缺转义负例，跟踪 console 原属主的 D-1147-01 处置与 D-1147-02 现行计费回归，并回写实测证据。
