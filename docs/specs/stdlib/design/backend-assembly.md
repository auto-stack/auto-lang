# 标准库后台装配与覆盖

> **Status**: current-state inventory（PLAN-696）
> **范围**: `stdlib/auto/` 的公共 `.at` API、目标文件、VM native、a2r Rust runtime、生成服务与 AutoUI 消费路径。
> **关联**: [stdlib 项目卡](../project.md)、[HTTP Server Spec](http-server.md)、[网络标准库 Spec](../../auto-lang/runtime/design/networking-stdlib.md)

## 装配规则（PLAN-738 实际 provider 索引）

PLAN-943：实际扫描消费 [操作语义合同](semantic-operation-contract.md) 的版本化数据；
inventory schema 3 报告所有声明、失败层、原生别名/最终绑定及兼容差额，
合同错误阻止生成装配身份。candidate、bound 与语义认证保持分级；此变更不接入 ACE 调用。

- **VM** = 名称/ID + 真实 shim 绑定双面成立才 Supported；ID 别名限明确
  同 callee，两不同 callee 争 ID 报错。
- **Rust** = producer 文件（含 `pub use` 转发链解析到定义文件，producer
  身份=定义处）+ 独立逻辑签名。producer 面按运行形态分家：Standalone
  =crates/a2r-std crate、Embedded=crates/auto-lang/src/a2r_std.rs 内嵌
  镜像（如 3 参 post 认证面只在内嵌镜像存在——Standalone 诚实拒绝，
  不冒称 Both）。
- **C** = c.* 声明模块（`stdlib/c/*.c.at`，README 记载的 `use c.stdio`
  合同）+ libc；stdlib auto.* ext 面（File.open 等）在 C 目标无发射
  ——构建期 `STDASSEMBLY.TARGET_UNSUPPORTED` 诊断指引直连 c.* provider，
  不产坏 C。

## 能力覆盖

| 能力 | 公共 API 与目标文件 | VM / native 路径 | Rust / 其他后端 | 消费端与当前边界 |
|---|---|---|---|---|
| `io` | `io.at`、`io.vm.at`、`io.c.at`；没有 `io.rs.at` | `io.vm.at` 与 `vm/ffi/stdlib.rs` 中的标准库 shim | `io.c.at` 是 C 目标实现；没有对称的 a2r `io` 模块 | 不能从 C/VM 文件推断 Rust 后端存在 |
| `net` | `net.at`、`net.vm.at`；没有 `net.rs.at` | `vm/ffi/stdlib.rs` 注册 `auto.net.*` TCP native | `crates/a2r-std/src/` 没有对称的 `net` 模块 | 供 VM `.at` 调用；没有通用跨目标网络层 |
| `async` / task | `async.at`、`async.vm.at` | VM 目标声明 spawn、yield、sleep、channel、recv 等调用 | `crates/a2r-std/src/task.rs` 是 Tokio actor mailbox 与 drain | 名称或用途相近不表示调度和生命周期相同 |
| `http` | `http.at`、`http_stream.at`、`http.vm.at`；没有 `http.rs.at` | `vm/ffi/http_transport.rs` 以 Axum/Hyper 承载 `#[api]` 服务的 HTTP/1.1 传输（PLAN-699），`vm/ffi/http_server.rs::dispatch_api_request` 在 VM owner 线程做路由/绑定/中间件/handler（owned 桥）；`vm/ffi/stdlib.rs` 注册 HTTP shim；`vm/ffi/http_stream.rs`（PLAN-707）承载外部流统一资源表/生产者/取消，`vm/ffi/async_http.rs` 承载 managed 取消执行体（JOB_ABORTS） | 独立Web `auto_web::api_gen` 从 `back/api.at` 生成 Axum 服务；`a2r-std/src/http.rs` 与 `auto_lang::a2r_std::http` 客户端面已收敛到**共享 async 内核**（PLAN-724：reqwest async + 有界准入 + typed 结果 + 真取消，见 [http-client-runtime](../../a2r-std/design/http-client-runtime.md)）；**文件传输面已收敛（PLAN-727）**——`http::transfer` 共享核心（VM `vm/ffi/http_transfer.rs` 桥 + a2r/原生同词汇，独立传输配额，契约见 [http-file-transfer](http-file-transfer.md)） | VM 与生成 Axum 都依赖 Axum 但为**两套独立服务实现**（各自的路由/handler 装配，不共享代码）；[HTTP Server Spec](http-server.md) 与 [http-stream-lifecycle](http-stream-lifecycle.md) 记录当前支持范围。**客户端面已收敛（724）**：两 Rust facade 单内核、`auto_lang::a2r_std` 限定名消费有真 TCP 腿；**仍不同的后台面**：VM 流的 park/resume 与 Rust await/通知等待协议独立；生成服务的任意外部流 handler、装配 manifest 未收敛（另案分期）——**服务端**文件上传路由/Range 响应仍另案（客户端文件传输已交付，727） |
| `json` | `json.at`、`json.vm.at`、`json.rs.at`；没有 `json.c.at` | `json.vm.at` 映射 VM JSON native | `.rs.at` 转译实现与 `crates/a2r-std/src/json.rs` 宿主实现 | 只覆盖各自已实现的符号，不推断完整 parity |
| `sse` | `sse.at` 公开 `parse_sse(chunk)`；没有 `sse.vm.at`、`sse.rs.at`、`sse.c.at` | `shim_sse_parse` 调用 `auto-lang/src/sse/parser.rs::parse_sse_chunk`（legacy helper 原样保留）；live 流路径用 `auto-lang/src/sse/decoder.rs` 增量解码器（PLAN-707：跨 chunk UTF-8/CRLF·CR/预算， WHATWG 子集）；VM `#[api]` server 经 `dispatch_api_request` 独立驱动 generator | `api_gen.rs` 为生成 Axum handler 装配 SSE；a2r HTTP stream 是客户端流读取 | 017-chat 的 publisher SSE 依赖宿主事件总线；VM `auto.bus.subscribe()` 自 PLAN-698 起为真实执行面（进程内广播总线+转发线程，见 [http-server §8.1](http-server.md)），但 VM 总线与生成 Axum 的 publisher 事件互不相通，不构成跨后台对齐 |

VM HTTP/SSE 的请求绑定、所有权、取消和错误行为详见 [HTTP Server Spec](http-server.md)。这些覆盖表是文件与调用路径事实，不是所有目标等价的承诺。

## `api.at` 服务与调用拓扑

| 拓扑 | 路径 | 行为界线 |
|---|---|---|
| VM server | `auto run --server vm` 或 AutoVM 内的 `http.server().listen()` | `#[api]` handler 由 VM HTTP server 调用；HTTP/1.1 传输为 Axum/Hyper（专属网络线程 + owned 桥，PLAN-699），VM owner 保持单线程 `LocalSet`。 |
| 生成 Rust server | `auto-man` 消费 `src/back/api.at` 并生成 Axum 服务 | 独立于 VM server；`015-notes`、`017-chat`、`023-realworld` 是已验证示例。 |
| VM merge | 默认前后端 VM 合并 | 前端 handler 直接调用 `#[api]` 函数，得到函数返回值；此调用没有 HTTP status/header。 |
| VM split | `--no-merge` / `AUTO_VM_MERGE=0` | 符合条件的 `#[api]` 调用改写为 HTTP 请求，经选定的 server 执行。 |
| back-proxy | `crates/auto-lang/src/back_proxy.rs` 为 app 装载独立 AutoVM session，再由宿主 HTTP/SSE 路由分发 | 这是独立 session/进程代理路径，不等同于 VM merge、`serve_async` 或生成 Axum。 |

## PLAN-696/699 锁定的 VM HTTP 行为

- HTTP/1.1 分帧、keep-alive 连接复用与 chunked 请求体解码由 Axum/Hyper 承担（PLAN-699 专属网络线程 + hyper-util auto Builder `http1_only`）；请求头缓冲 64 KiB + ≤100 头（超限 431）、慢头 10s 读超时（关闭）、body 10 MiB（413）+ 收满总期限 10s（408）。multipart 复用同一完整 body 与上限检查。
- `AutoVM` 是 `!Send`；VM owner 循环独占 VM（单线程 `LocalSet`），网络层与 owner 之间只传 owned `Send` 的 `ApiRequest`/`ApiReply`（有界队列 + oneshot）。禁止把 VM 引用编码成整数跨线程转运、禁止 `spawn_blocking` 调 VM。
- SSE generator 以有界指令批次执行并让出 LocalSet；帧通道容量 1 背压，断连/关闭经 `FrameStream` 收流并在 owner 线程回收 iterator/task/订阅。服务有优雅关闭（§7.3 引 [http-server](http-server.md)）。
- VM 与生成 Axum 的 CRUD、SSE 事件和认证样本有独立 live 验证；VM `auto.bus.subscribe()` publisher 面（PLAN-698）在 017-chat 有全环实测，但 VM 总线与生成侧事件互不相通。`https`、TLS、HTTP/2/3、通用 WebSocket（现有为简化 echo）与统一 Axum server 仍不属于当前支持面。


## PLAN-729 锁定的文件响应单源

- 文件宿主执行单源：受限打开/准入/有界 pump/收口只在
  `auto_lang::http_file_service`（**不含 axum 类型**——版本无关 `FileReply` 投影）；
  VM 默认 HTTP（本仓 axum 0.8）与 auto-man 生成服务（生成 workspace axum 0.7）
  各自组装 Response，协议决策单源在 `a2r_std::http::server_file`。
- IPC（Tauri）/进程内 back-proxy 对文件端点明确拒绝（Unsupported/501 + 改走 HTTP
  URL 指引）；legacy stdnet 500 诊断。支持矩阵见
  [http-server-files §6](http-server-files.md)。

## 服务端上传（PLAN-730）

- `#[api]` POST/PUT 端点声明 `UploadRequest` 参数 + `UploadReceipt`/`~UploadReceipt`
  返回时，VM 默认 HTTP 与生成 Rust/Axum 服务以**同一宿主执行**（a2r-std facade →
  `auto_lang::http_upload_service` executor hook）提供流式接收/提交；Builder/stdnet
  路径不获得该能力（无注入面，绑定诊断）；Tauri IPC/back-proxy 明确拒绝
  （Unsupported/501 + HTTP URL 指引）。契约见 [http-server-uploads](http-server-uploads.md)。

## HTTP 返回资源身份与生成支持面（PLAN-776）

- **身份边界**：VM HTTP 返回边界按值凭据（四族 + TAG_FUTURE 逐值载荷，
  生产点授予、声明无关）——查表猜测/声明门/位模式驱动全部退役；sync/
  async 终值单入口同形（含 i64 全宽/record 值域）；失败终态有界 500；
  契约见 [http-return-resources](http-return-resources.md)。
- **非 HTTP 消费兼容**：iterator natives 全族凭据感知（for-in/派生链）；
  client egress 凭据化（上游保真）。
- **生成真 TCP oracle**：现行支持面四面已验证——plan729 File 矩阵 +
  plan730 Upload 矩阵 + plan776 生成 JSON record（scaffold CRUD create）
  + plan776 生成 bus SSE（events broadcast：订阅连接真 TCP 收帧）。
  真实体 JSON 委托当前被 a2r `use api:` 跨模块转译阻塞（742 族，
  证据矩阵在 776 verification）。
- **纠正陈旧描述**：redirect/musk ctor 构造点不再经 HTTP_RESPONSES 表
  （表仅剩 client 死兼容面）；「async 终值降级 null」条目退役。

## API 契约消费者（PLAN-734）

- VM HTTP、生成 Rust/Axum、back-proxy、merged、Tauri IPC 五形态消费同一
  `api/contract.rs` 类型身份分类（ResponseKind/ParamKind/ParamSource）——
  不各用 contains 字符串猜类型。文件（729）/上传（730）/SSE 保持专属协议
  边界：HTTP 专属种类在 Tauri 命令生成前被矩阵拒绝；merged 缺实现可定位
  失败（不再 warn+null）。back-proxy fn_meta 拼串分类取 primary 半段 +
  参数面补充。契约见 [api-transport-contract](api-transport-contract.md)。

## 适配契约注册表（PLAN-738 T-10/R5-R7）

发射侧适配（状态侧信道包装/数值 cast/三参元数分派/async 流 facade/
bool→int if 壳/宽度归一）必须命中**独立声明的契约表**（ADAPTER_RULES），
发射结构/producer 实形/公共投影一致才 signature_checked；类型名 pattern
与公共 AST 复制不构成证明。纯适配面符号无裸名拼写（具名导入拒绝并指明
限定拼写）。方法符号的 receiver/is_static 证据来自公共声明事实；序列面
Vec<T>→[]T 按名身份；Null 哨兵返回族（parse/get/get_at 的 JsonValue? 面）
与 producer 的 &Value 表示是登记的适配。

签名证据显式含 mode：async producer 与调用点 `.wait` 双向核对为证据，
错配=漂移；`impl AsRef<str>` 视图适配与不透明资源类型（FileResponse/
Upload*/Response/HTTPStream）按名身份，适配变体写入证明单独记录。

`json.encode[T]` 的 Rust producer 允许 `fn encode<T: serde::Serialize>(value: &T) -> String`
作为类型恒等适配：契约必须明确声明唯一公共泛型 `T`，producer 只接受同名 `T`
的共享引用并返回 `String`，且唯一约束为 `serde::Serialize`。此规则仅适用于
`json.encode`；其他 type/const 泛型或 where-clause 仍需各自独立的 adapter contract，
不能由类型名相似推断身份。

## 已证漂移面（如实上报，不擅改公开 ABI）

json.is_valid/is_null：公共声明 int，Rust producer bool——跨拼写一致拒绝
（VM 面 int 在案）；json.len 宽度归一经 cast 壳契约证明。

json.as_bool（PLAN-1325）：公共声明保持 int 0/1，Rust producer 保持 bool。
仅接受经验证的 0/1 适配发射：`if a2r_std::json::as_bool(&value) { 1_i64 } else { 0_i64 }`，
作为 `AdapterShape::BoolToIntIf` 契约登记（公共参数 JsonValue，公共返回 int，两种运行时），
与 `JsonValue.has_key` 同一先例。Web Rust 发射器对模块限定 `json.as_bool(v)` 与接收者
`v.as_bool()` 两种拼写、以及返回 bool 的 inline API 都输出该投影，在显式 bool 上下文追加
`!= 0` 比较，并提交 `SignatureChecked` 发射证明。直接返回裸 bool 的未适配发射仍以
`SIGNATURE_DRIFT` 拒绝，参数、返回或包装形状不符以 `SIGNATURE_UNVERIFIED` 拒绝；
其他 JSON 符号及字符串视图变体沿原支持边界，拒绝漂移原则不变。

## PLAN-890 owner映射

表中历史`vm/ffi/http_transport`及server路由/绑定/dispatch/scope领域实现现位于独立Web仓；
Core保留语言native、声明快照、值转换、请求/资源hooks及local宿主端口。
HTTP Rust/TypeScript生成归Web，IPC/Tauri和非HTTPadapter留原owner；四个共享生成机制仅auto-generation-core单源。
VM Axum0.8/生成Rust Axum0.7对象不跨端口传递。显式安装及worker launch规则见[http-host-port](../../language-sdk/http-host-port.md)，
领域规范只在[Web](../../../../../auto-web/docs/specs/project.md)；原协议和受限支持表不因迁仓扩大。

## PLAN-978 增量：预编译消费与恢复（SD-04/SD-ID-ADMISSION 工作稿）

预编译 provider 消费模式（候选 SDK `run`：selection 准入→runtime 兼容→dispatch，
运行不要求 rustc/cargo/bindgen 或开发树；缺预编译产物=具名拒绝，不以 emit 冒 run）
与失败恢复（坏收据行具名拒绝保旧、restore=purge 可再生 M978B 层+CURRENT 复验+重建）
的合同沉淀于 [ace-migration/m2-build.md](../../ace-migration/m2-build.md)。同一 AV
执行器下 native/C/Rust 三来源与 A2PY 的覆盖/运行证据、PE imports 声明族检查同彼处。
本节为工作稿，独立 review 定稿。

## PLAN-987 退役闭合（SD-03，2026-12-07）

- `crates/auto-vm` 退役后，同源重编的 `ac_text_runtime.lib` 与 `ace_collections_runtime.lib`（`runtime-dev`）及 `ace-m2-build` `TargetKind::A2c`（`S-25` 替代旧 `CTrans` 装配）继续保持无旧引擎依赖通过。详见 [m2-retirement.md](../../ace-migration/m2-retirement.md)。
