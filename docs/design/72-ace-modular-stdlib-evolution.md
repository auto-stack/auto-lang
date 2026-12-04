# Design 72: ACE 模块化标准库演进与全能积木体系（Modular Stdlib Evolution）

- **状态**: `proposed r1`
- **日期**: 2026-12-04
- **关联文档**:
  - [Design 00: 设计索引](00-intro.md)
  - [Design 56: ACE M2 FFI 与原生标准库](56-ace-m2-ffi-and-native-stdlib.md)
  - [ACE M2 交付路线 §43](strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)
  - [六路径后端覆盖模型](stdlib/backend-provider-coverage.md)
  - [Storage 与分配契约](memory/storage-and-allocation.md)
  - [AV/Rust Provider 覆盖契约](../specs/stdlib/design/av-rust-provider-coverage.md)
  - [ACE 字节流 I/O 契约](../specs/stdlib/design/ace-byte-stream-io.md)
  - [M2 Host / FFI 接口契约](../specs/ace-migration/m2-host.md)

---

## 0. 目标与定位

本文档定义 ACE 标准库在 M2 字节流与首批基础库交付之后的**中长期总架构与四波演进路线**。

核心目标：**让 ACE 标准库在能力覆盖上达到并超越 C、Go、Zig 与 Rust 标准库，同时保持高度模块化与“积木化”（Composable Building Blocks）**——用户按场景只装配所需积木，不为一颗螺丝钉拖入整套运行时；同一套纯 Auto 算法积木可无缝运行在裸机/嵌入式、AV（原生/C/Rust）、AC、A2R 与 A2PY 六条后端路径上。

---

## 1. 已验证基线（2026-12-04）

截至 2026-12-04，以下关键里程碑已完成并归档落主：

1. **字节流与网络底座**:
   - [PLAN-1184 URL 与流式 HTTP 客户端](../plans/archive/1184-m2-url-and-http-client.md)（`archived`，7/7）：纯 Auto URL、明文 HTTP/1.1 与共享有界流合同。
   - [PLAN-1185 文件系统、路径与临时资源](../plans/archive/1185-m2-filesystem-path-and-temp.md)（`archived`，7/7）：metadata、目录游标、walk/glob 与独占临时资源。
   - [PLAN-1186 公共流式摘要与校验](../plans/archive/1186-m2-streaming-digests-and-checksums.md)（`archived`，7/7）：SHA-256、IEEE CRC-32 与文件流/ZIP 消费证据。
2. **A2R 兼容与受控宿主**:
   - [PLAN-1194 包级 A2R 标准库装配与数据兼容](../plans/archive/1194-ace-a2r-package-stdlib-data-compat.md)（`archived`）：公开 `auto rust` / `auto build` 包级装配与 Map/JSON/File 兼容。
   - [PLAN-1195 A2R 受控运行服务与流式网络](../plans/archive/1195-ace-a2r-controlled-host-streaming-network.md)（`archived`）：A2R HTTPS/SSE、取消、受控进程、读行与监听切片。
3. **纯 Auto 通用算法积木**:
   - [PLAN-1196 流式压缩与归档写入](../plans/archive/1196-m2-streaming-compression-and-archive-write.md)（`archived`，7/7）：`std.gzip`、`std.gzipfile`、`std.zip` Stored 写入。
   - [PLAN-1202 日期时间、Duration 与 RFC 3339](../plans/archive/1202-m2-datetime-duration-and-rfc3339.md)（`archived`，7/7）：`std.datetime` 与 `std.time.now_rfc3339_utc()`。
   - [PLAN-1203 Unicode 文本核心](../plans/archive/1203-m2-unicode-text-core.md)（`archived`，7/7）：Unicode 16.0.0 分类、大小写折叠与 NFD/NFC 归一化（`std.unicode`）。
   - [PLAN-1204 流式 JSON 与 CSV](../plans/archive/1204-m2-streaming-json-and-csv.md)（`archived`，7/7）：增量流式 `std.jsonstream`（精确 `u64`/`i64`）与 `std.csvstream`。
   - [PLAN-1205 有界正则引擎](../plans/archive/1205-m2-bounded-regex-engine.md)（`archived`）：纯 Auto 有界 Thompson NFA 引擎 `std.regex`。
4. **Linux 跨平台实跑**:
   - [PLAN-1063 Linux 标准库延后验证](../plans/archive/1063-ace-stdlib-linux-deferred-validation.md)（`archived`）：Windows 交叉编译 + Linux VM（`192.168.29.131`）实跑验证闭环已建立。
5. **在途总账**:
   - [PLAN-1068 M2-B 多后端验收](../plans/1068-ace-m2b-three-backend-parity-and-aac-proof.md)（`executing`）：接收各包 Windows 三端组合证据。

---

## 2. 对标 C / Go / Zig / Rust 的六大结构性缺口

对照四门主流系统语言标准库与 ACE 当前目录（`stdlib/ace/asm/`、`stdlib/ace/sys/`、`stdlib/ace/std/`、`stdlib/ace/avrs/`），存在以下六项结构性缺口：

| 编号 | 缺口维度 | 对标参考 | ACE 现状与差距 |
|---|---|---|---|
| **G1** | **通用流式 HTTPS 与端到端脚本导出** | Go `net/http`、Rust `reqwest` | 1184 仅交明文 HTTP/1.1；1195 仅覆盖 A2R Coder 切片。通用 TLS + 流式 HTTPS 未接通到 AV/AC/A2R 统一出口，`03_image_scraper.at` 整支迁移未完成。 |
| **G2** | **FFI 帧边界、AV/C 与 Linux Provider 缺位** | Zig `@cImport`、Rust `extern "C"` | `stdlib/ace/avc/` 尚不存在；AV/Rust provider（`stdlib/ace/avrs/`，10 模块）主要覆盖 Windows，Linux 宿主的 `*.c.at` / `*.rs.at` provider 与 C/Rust FFI 帧/所有权边界未齐平。 |
| **G3** | **可插拔分配器与可组合字节流 I/O** | Zig `std.mem.Allocator` + `Reader`/`Writer`、Rust `std::io` | [Storage 契约](memory/storage-and-allocation.md) 已定义 `Storage<T>`（`Fixed`/`Heap`/`Arena`/`Pool`），但尚未落地为集合与 I/O 积木的显式装配接口；`Reader`/`Writer`/`BufReader`/`BufWriter` 缺乏跨压缩/摘要/HTTP 的零拷贝组合。 |
| **G4** | **泛型容器、排序与并发原语** | Rust `Vec`/`HashMap` + `std::sync`、Go `sync`/`context` | 缺乏参数化 `Storage<T>` 的通用泛型集合（`Vec`/`Map`/`Set`/`Ring`）、稳定排序与搜索、以及统一的 `Mutex`/`RwLock`/`Condvar`/`Channel`/结构化 `CancelScope`。 |
| **G5** | **CLI、配置、结构化日志与系统观测** | Go `flag`/`slog`、Rust `clap`/`tracing` | 缺乏标准命令行参数解析（`std.cli`）、环境变量/TOML/INI 配置读取、带级别与字段的结构化日志，以及可测试的伪时钟/环境变量隔离。 |
| **G6** | **加密原语、密码学安全随机与压缩解压** | Go `crypto/*`、Rust `rand`/`flate2` | 仅有 SHA-256 与 CRC-32（1186）和 gzip/zip 写入（1196）；缺乏 CSPRNG、HMAC、PBKDF2/HKDF、AEAD（ChaCha20-Poly1305/AES-GCM）以及 gzip/deflate/zip 解压读取。 |

---

## 3. 五层正交积木架构（L0–L4）

为兼顾“**全能**”与“**极简裁剪**”，ACE 标准库采用五层单向依赖正交积木架构：

```mermaid
flowchart TB
    L4["L4 场景预设组合层<br/>Embedded / CLI / Net-Service / Desktop-UI"]
    L3["L3 协议与行业积木层<br/>HTTP(S) / SSE / JSON-CSV-TOML / Regex / Zip-Gzip / CLI-Log"]
    L2["L2 通用数据与控制结构层<br/>Vec-Map-Set-Ring / Sort / Reader-Writer-Buf / Cancel-Sync / Crypto"]
    L1["L1 受控系统抽象层 (sys)<br/>File / Socket / TLS / Process / Time / Env / Random / Thread"]
    L0["L0 内存与宿主核心层 (asm)<br/>Storage&lt;T&gt; (Fixed/Heap/Arena/Pool) / Slice / Result / FFI Frame"]

    L4 --> L3
    L3 --> L2
    L2 --> L1
    L1 --> L0
    L3 -.纯算法直连零OS依赖.-> L0
```

### 各层职责与依赖红线

1. **L0 `asm`（零 OS、零堆强制）**:
   - 提供 `Storage<T>`（`Fixed`、`Heap`、`Arena`、`Pool`）、切片视图、确定性错误码、`FFI Frame`（C ABI 借用视图与所有权跨界契约）。
   - **红线**：严禁引入任何 OS 调用或强制全局堆分配；裸机/MCU 可仅链接 L0。
2. **L1 `sys`（薄宿主适配 + Provider 隔离）**:
   - 定义平台无关的受控端口契约（File、Socket、TLS、Process、Time、Env、CSPRNG、Thread/Sync）。
   - 具体实现通过多端 Provider（AV/native、AV/C `avc/`、AV/Rust `avrs/`、AC、A2R、A2PY）注入，L1 之上不得出现 `#ifdef` 或平台硬编码路径。
3. **L2 `std` 通用积木（可组合原语）**:
   - **可组合 I/O**：`Reader` / `Writer` / `Seek` / `BufReader` / `BufWriter` / `TeeReader` / `LimitReader`。
   - **参数化容器**：所有容器接受 `Storage<T>` 或默认分配策略，既可在 `Arena`/`Fixed` 上零堆运行，也可在通用服务端使用 `Heap`。
   - **并发与取消**：结构化 `CancelScope` / `Deadline`、原子与同步原语。
4. **L3 `std` 协议与算法积木（纯 Auto 优先）**:
   - **核心原则**：凡不涉及物理设备/内核调用的协议解析与编码（URL、HTTP/1.1 报文、JSON/CSV/TOML、Regex、Unicode、Gzip/Deflate/Zip、SHA/HMAC/AEAD），**一律以纯 Auto 实现在 L2/L0 之上**，一次编写，六端共用。
5. **L4 场景装配预设（Scene Assembly Profiles）**:
   - 通过包级装配（`pac.at` / profile）按需组合 L0–L3 积木：
     - `profile: bare-metal` -> L0 + `Fixed/Arena` + 纯算法积木（CRC/JSON/Regex）。
     - `profile: cli-tool` -> L0–L3（`sys.fs` + `sys.process` + `std.cli` + `std.log` + `std.jsonstream`）。
     - `profile: net-service` -> L0–L3（`Heap/Pool` + `std.http` + `std.tls` + `std.sync` + `std.crypto`）。
     - `profile: ffi-host` -> L0 `FFI Frame` + L1 `avc/` & `avrs/` Provider 桥接。

---

## 4. 四波演进路线（Wave 1 – Wave 4，共 11 项计划）

按依赖关系与工程收益划分为四个波次。**第一波（PLAN-1218～1220）与第二波（PLAN-1228～1230）已全部 `archived` 落主，第三波（PLAN-1231～1233）已 `drafting` 建档**，第四波随前置交付逐步取号落地：

| 波次 | 计划 / 方向 | 核心交付物 | 主要解锁目标 | 状态 |
|---|---|---|---|---|
| **Wave 1** | **[PLAN-1218 流式 HTTPS 与真实脚本迁移](../plans/archive/1218-m2-streaming-https-and-image-scraper.md)** | 通用 TLS 流接缝、流式 HTTPS 客户端、`03_image_scraper.at` 端到端迁移与多端验收 | 关闭 G1（补齐通用 HTTPS 缺口） | `archived`（7/7 已落主） |
| **Wave 1** | **[PLAN-1219 FFI 帧边界、AV/C 与 Linux Provider 对齐](../plans/archive/1219-m2-ffi-frames-avc-and-linux-providers.md)** | `FFI Frame` 契约、`stdlib/ace/avc/` 骨架、Linux 宿主 `avrs`/`avc` Provider 与 `192.168.29.131` 实跑 | 关闭 G2（补齐 AV/C 与 Linux 双端） | `archived`（7/7 已落主） |
| **Wave 1** | **[PLAN-1220 Storage 落地与可组合字节流 I/O](../plans/archive/1220-m2-storage-and-composable-io.md)** | `Storage<T>`（`Fixed`/`Heap`/`Arena`/`Pool`）落地、`Reader`/`Writer`/`BufReader`/`BufWriter`/`Tee`/`Limit` 组合链 | 关闭 G3（积木化内存与 I/O 底座） | `archived（7/7 已落主）` |
| **Wave 2** | **[PLAN-1228 泛型容器与 Storage 绑定](../plans/archive/1228-m2-storage-bound-collections-and-algorithms.md)** | `std.collections`（`RingBuf`/`Vec`/`HashMap`/`HashSet` 绑定 `Storage`）、`std.algo`（稳定排序与二分查找） | 关闭 G4（容器与算法积木） | `archived（7/7 已落主）` |
| **Wave 2** | **[PLAN-1229 密码学安全随机、HMAC、HKDF 与 AEAD](../plans/archive/1229-m2-csprng-hmac-hkdf-and-aead.md)** | `sys.rand`（`secure_bytes`）、`std.crypto`（`ct_eq`、HMAC-SHA256、HKDF-SHA256、ChaCha20-Poly1305） | 关闭 G6（安全基石） | `archived（7/7 已落主）` |
| **Wave 2** | **[PLAN-1230 结构化并发、同步原语与 CancelScope](../plans/archive/1230-m2-structured-concurrency-sync-and-cancelscope.md)** | `std.cancel`（`CancelScope` 树与 `Deadline`）、`std.sync`（`Mutex`/`RwLock`/`Condvar`/有界 `Channel`） | 关闭 G4（并发积木） | `archived（7/7 已落主）` |
| **Wave 3** | **[PLAN-1231 `std.cli`、结构化日志与环境/配置解析](../plans/archive/1231-m2-cli-structured-log-and-config-parsers.md)** | POSIX/GNU 参数解析 `std.cli`、`std.log`（logfmt/JSON + `BufWriter`）、`std.config`（`.env`/TOML-lite） | 关闭 G5（脚本与 CLI 生态） | `archived（7/7 已落主）` |
| **Wave 3** | **[PLAN-1232 Gzip/Deflate 流式解压与纯 Auto Zip 读取](../plans/archive/1232-m2-streaming-decompress-and-zip-reader.md)** | `std.gzip`（裸 DEFLATE + 分片 `GzipReader`）、`std.archive`（`BufReader`/`BufWriter` 解压链与纯 Auto ZIP 读取） | 关闭 G6（压缩闭环） | `archived（7/7 已落主）` |
| **Wave 3** | **[PLAN-1233 进程流式管道、信号处理与终端控制（TTY）](../plans/archive/1233-m2-process-pipes-signals-and-tty.md)** | `std.process` 流式管道 + `CancelScope`、`std.signal`（`SIGINT/SIGTERM` 锁存）、`std.tty` 与纯 Auto `std.ansi` | 完善 L1 `sys` | `archived（7/7 已落主）` |
| **Wave 4** | **[PLAN-1234 异步 I/O 反应器与结构化任务组（Reactor/TaskGroup）](../plans/archive/1234-m2-async-reactor-and-taskgroup.md)** | 基于 `CancelScope` 的 `std.taskgroup`、纯 Auto `std.reactor` 与按需 `std.netpoll`（Win32 `WSAPoll` / Linux `SYS_POLL`） | 高并发网络超越 Go/Rust 基础能力 | `archived（7/7 已落主）` |
| **Wave 4** | **[PLAN-1235 六端矩阵对齐、零开销裁剪审计与 API 文档生成](../plans/archive/1235-m2-six-backend-matrix-size-audit-and-api-docs.md)** | 全标准库 `bare-metal` 二进制体积门禁、六端覆盖率矩阵与 API 手册生成 | 完成全能积木体系收官 | `archived（7/7 已落主）` |

---

## 5. 验证门禁与反循环纪律

1. **六端覆盖与分层测试**：
   - L0/L2/L3 纯 Auto 积木必须在 `AV`（原生/C/Rust）、`AC`、`A2R` 至少三端跑通确定性测试；Linux 宿主扩展必须通过交叉编译 + Linux VM（`192.168.29.131`）实跑闭环，严禁仅在 Windows 模拟宣称通过。
2. **严禁反向耦合**：
   - L0/L2 测试套件不得依赖 L3 HTTP/JSON，确保低层积木可独立编译与最小体积链接。
3. **无绕过、无假绿**：
   - 所有跨端测试必须走公开包级装配与真实入口；不以放宽预算或跳过失败用例代替真实修复。
4. **计划簿记与证据**：
   - 各波次计划均遵循 [AGENTS.md](../../AGENTS.md) 规范，独立 worktree 执行，验收后将 durable knowledge 沉淀回 `docs/specs/stdlib/`，再行归档。
