# ACE 标准库六端支持矩阵与裸机体积基线（PLAN-1235）

> **状态**：已验证基线（PLAN-1235，`master` 同步校验；PLAN-1248 补齐 A2R 157/157 `PLATFORM_SOURCE_OPS` 与 `use.c` C provider 接线；PLAN-1255 补齐 A2PY 157/157 `PLATFORM_SOURCE_OPS` 并纳入 §2 L1 全量支持；PLAN-1256 完成 54/54 纯 Auto 模块 A2C (`cl`) 与 A2TS (`node`) 实跑闭环并纳入 §1；PLAN-1257 新增 `std.sysplat_mac` / `std.sysplat_mac_proc` Darwin 平台腿并将 `AV/C` 扩展至 12 模块；PLAN-1276 新增 Wave 9-A `std.yaml`/`std.xml`/`std.toml`/`std.mime`；PLAN-1278 新增 Wave 9-B `std.bigint`/`std.decimal`/`std.stats`/`std.linalg`；PLAN-1279 新增 Wave 9-C `std.protobuf`/`std.hpack`/`std.http2`/`std.lz4`/`std.zstd`/`std.jwt`/`std.totp`；PLAN-1280 新增 Wave 10-A `std.mcu`/`std.noalloc` 与 `< 64 KiB` MCU 微体积门禁；**PLAN-1281 新增 Wave 10-B `std.crc`/`std.cobs`/`std.slip`/`std.mqtt`/`std.modbus`/`std.hal_specs`；PLAN-1283 新增 Wave 11-A `std.glob`/`std.diff`/`std.template`/`std.wcwidth`；PLAN-1284 新增 Wave 11-B `std.metrics`/`std.trace`；PLAN-1285 新增 Wave 11-C `std.pgwire`（+ `avc/sqlite_c`），共 129 模块**）；由 `stdlib_matrix_audit_1235` 程序化核对 `stdlib.rs` 全量注册模块 100% 覆盖与裸机 PE `<= 512 KiB` 零 OS 门禁。

## 1. L0 / L2 / L3 纯 Auto 装配模块（`stdlib_assembled_files`，零 OS 依赖）

PLAN-1323 按当前 `PLATFORM_SOURCE_OPS` 逐项核对 A2PY 平台端口、参数签名和运行时代码。依赖外部会话视图表的八个 `platform.view` 操作保留具名拒绝。纯运行时代码不携带平台端口实现。

| 模块 | 层级 | AV/native | AV/C | AV/Rust | AC/Win32 | AC/Linux | A2R | A2PY | A2C | A2TS | 说明 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `std.list` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 冻结 `List<int>`/`List<Str>` 算法辅助 |
| `std.math` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 基础整数数学 |
| `std.text` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 字符串切片/查找/匹配 |
| `std.char` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 字符分类与转换 |
| `std.conv` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 十进制/进制文本转换 |
| `std.hash` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 基础非加密哈希 |
| `std.bytes` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | UTF-8 编解码与字节表 |
| `std.map` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 字符串/整数映射 |
| `std.url` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | RFC 3986 URL 解析与编码 |
| `std.digest` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | SHA-256 / IEEE CRC-32 |
| `std.gzip` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | RFC 1951/1952 流式压缩与解压 |
| `std.datetime` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `Duration` / UTC `DateTime` / RFC 3339 |
| `std.unicode` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Unicode 16.0.0 分类/折叠/NFC/NFD |
| `std.jsonstream` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 流式 JSON 分词与精确整数解析 |
| `std.csvstream` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 流式 RFC 4180 CSV 解析 |
| `std.regex` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 有界 Thompson NFA 正则引擎 |
| `std.ffi_frame` | L0 | supported | supported | supported | supported | supported | supported | supported | supported | supported | FFI 帧描述符、C-string 检查与错误归一 |
| `std.memstorage` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `Fixed`/`Arena`/`Pool`/`Heap` 策略存储 |
| `std.streamio` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `Reader`/`Writer`/`Seek`/`Buf`/`Tee`/`Limit` |
| `std.digest_io` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `TeeReader` + CRC-32/SHA-256 组合流 |
| `std.collections` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `RingBuf`/`ByteVec`/`IntVec`/`HashMap`/`HashSet` |
| `std.algo` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 稳定归并排序与二分查找 |
| `std.crypto` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `ct_eq` / HMAC / HKDF / ChaCha20-Poly1305 |
| `std.cancel` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `CancelScope` 树与分裂单调 `Deadline` |
| `std.sync` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `Mutex`/`RwLock`/`Condvar`/有界 `Channel` |
| `std.cli` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | POSIX/GNU CLI 解析与子命令分发 |
| `std.log` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 分级结构化日志（logfmt/JSON + `BufWriter`） |
| `std.config` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `.env` 与 TOML-lite 内存解析 |
| `std.archive` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 流式解压链与纯 Auto ZIP 读取 |
| `std.ansi` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 零 OS ANSI 转义序列与剥离 |
| `std.reactor` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 事件反应器状态机与 TimerWheel |
| `std.taskgroup` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 结构化 `TaskGroup`（联动 `CancelScope`） |
| `std.collections_ext` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `BinaryHeap`/`BitSet`/`BTreeMap`/`LruCache`/`StrMap` |
| `std.iter` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 序列管道、`top_k`、集合运算、字符串排序与 KMP |
| `std.bits` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 16/32 位位运算、大小端、ULEB128/ZigZag 与饱和算术 |
| `std.mathx` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 舍入、初等超越函数、`hypot` 与整数 `gcd`/`isqrt`/`ipow` |
| `std.fmt` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `format_f64`/`parse_f64`、进制/填充与位置模板 |
| `std.prng` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 零 OS 确定性 PRNG 与 RFC 9562 UUID v4/v7 |
| `std.error` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 统一错误类别、因果链包装与链路格式化 |
| `std.testing` | L2 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 结构化断言 diff、JSON 报告、基准统计与模糊生成 |
| `std.netaddr` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | IPv4/IPv6/CIDR/SocketAddr 纯 Auto 解析与分类 |
| `std.wsframe` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | RFC 6455 WebSocket SHA-1 握手与帧编解码 |
| `std.httprouter` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `:param`/`*wildcard` 路由、Query 与 Cookie 编解码 |
| `std.tz` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 固定偏移、POSIX TZ 夏令时、IANA 别名与 `strftime`/`strptime` |
| `std.cryptox` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | SHA-512/384、HMAC-SHA512、BLAKE3 与 AES-128/256-GCM |
| `std.kdf` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | BLAKE2b-512、PBKDF2-SHA256/512 与 Argon2id |
| `std.ecc` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | X25519 ECDH 与 Ed25519 签名/验签 |
| `std.x509` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | PEM、ASN.1 DER 与 X.509 v3 解析及 Ed25519 验签 |
| `std.tar` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | POSIX USTAR 读写、路径遍历拒绝与 `.tar.gz` 流（PLAN-1246） |
| `std.zipwrite` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | ZIP Stored + Deflated（LZ77/Fixed Huffman）写入（PLAN-1246） |
| `std.binenc` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Base32、Base64URL、CBOR 与 MessagePack 编解码（PLAN-1246） |
| `std.jsonwriter` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 流式严格状态机 JSON Writer（PLAN-1246） |
| `std.db` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 数据库契约、线编码与纯 Auto 内存 SQL 子集/事务（PLAN-1246） |
| `std.specs` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 七大标准 Spec 契约与纯 Auto 适配器（PLAN-1247） |
| `std.yaml` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | YAML 1.2 核心子集解析与发射（PLAN-1276） |
| `std.xml` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 流式 XML 1.0 事件解析、命名空间与实体转义（PLAN-1276） |
| `std.toml` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 完整 TOML v1.0 读写与表/数组表（PLAN-1276） |
| `std.mime` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | MIME 类型解析、扩展名映射与 `multipart/form-data`（PLAN-1276） |
| `std.bigint` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 任意精度有符号整数、四则/divmod/模幂/GCD（PLAN-1278） |
| `std.decimal` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 精确十进制小数、银行家舍入（HALF_UP/HALF_EVEN/DOWN）（PLAN-1278） |
| `std.stats` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 基础统计、分位数、协方差、皮尔逊相关与线性回归（PLAN-1278） |
| `std.linalg` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 复数、向量/矩阵乘法/转置/行列式/高斯求解与基-2 FFT（PLAN-1278） |
| `std.protobuf` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Protobuf 线编码（varint/zigzag/length-delimited/packed/跳过未知字段）（PLAN-1279） |
| `std.hpack` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | HTTP/2 HPACK 静态/动态表与头部压缩/解压（PLAN-1279） |
| `std.http2` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | HTTP/2 帧解析/构造、多路复用流状态机与窗口流量控制（PLAN-1279） |
| `std.lz4` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | LZ4 块格式与帧（xxHash32 校验）纯 Auto 压缩/解压（PLAN-1279） |
| `std.zstd` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Zstd 帧头/RAW/RLE/LZ-Huff 块纯 Auto 编解码器（PLAN-1279） |
| `std.jwt` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | JWT（HS256 / Ed25519 EdDSA）签发、验证与声明检查（PLAN-1279） |
| `std.totp` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | RFC 4226 HOTP / RFC 6238 TOTP（HMAC-SHA1/SHA256）与 otpauth URI（PLAN-1279） |
| `std.mcu` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 纯标量零堆 MCU 原语（位图槽/RingIdx/打包/饱和/CRC-8，`< 64 KiB` PE）（PLAN-1280） |
| `std.noalloc` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 零扩容固定容量集合（`FixedVec`/`FixedRing`/`FixedStr`/`StaticPool`）（PLAN-1280） |
| `std.crc` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | CRC-8/SMBUS/MAXIM、CRC-16/CCITT-FALSE/MODBUS、CRC-32C/IEEE（PLAN-1281） |
| `std.cobs` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | COBS 编码/解码与 `0x00` 帧封装（PLAN-1281） |
| `std.slip` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | RFC 1055 SLIP 帧编码/解码（PLAN-1281） |
| `std.mqtt` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | MQTT 3.1.1 变长编码、CONNECT/CONNACK/PUBLISH/SUBSCRIBE 帧编解码（PLAN-1281） |
| `std.modbus` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Modbus RTU（CRC-16）与 Modbus TCP MBAP 帧编解码（PLAN-1281） |
| `std.hal_specs` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | `Gpio`/`Uart`/`Spi`/`I2c`/`Pwm`/`Timer` 硬件外设契约与虚拟适配器（PLAN-1281） |
| `std.glob` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | 通配符匹配（`*`/`?`/`**`/`[a-z]`/`[!a-z]`）与路径过滤（PLAN-1283） |
| `std.diff` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | LCS 行级 diff 操作序列与 unified `@@` patch 生成（PLAN-1283） |
| `std.template` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | HTML 转义、`{{var}}`/`{{{raw}}}` 与 `{{#if}}`/`{{#unless}}`/`{{#each}}` 模板引擎（PLAN-1283） |
| `std.wcwidth` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Unicode 终端显示宽度计算、按列截断与右填充对齐（PLAN-1283） |
| `std.metrics` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | Counter/Gauge/Histogram 注册表与 Prometheus exposition 文本导出（PLAN-1284） |
| `std.trace` | L0 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | W3C `traceparent` 编解码、Span 树与结构化日志关联（PLAN-1284） |
| `std.pgwire` | L3 | supported | pure-auto | pure-auto | supported | supported | supported | supported | supported | supported | PostgreSQL v3 协议编码/解析与 SCRAM-SHA-256 认证（PLAN-1285） |

## 2. L1 系统与宿主服务模块（`stdlib_sys_files` + 按需 opt-in 集合）

| 模块 | 装配集合 | AV/native | AV/C | AV/Rust | AC/Win32 | AC/Linux | A2R | A2PY | 能力门 |
|---|---|---|---|---|---|---|---|---|---|
| `std.syscommon` | `sys` | supported | — | — | supported | supported | supported | supported | 内存/UTF-8 工具 |
| `std.sysplat_win` | `sys` | supported | — | — | supported | — | supported | supported | Win32 宿主胶水 |
| `std.sysplat_lnx` | `sys` | supported | — | — | — | supported | — | — | Linux 宿主胶水 |
| `std.sysplat_mac` | `sys` | — | — | — | — | — | — | — | macOS (Darwin) 宿主胶水（Windows 编/装已验，原生运行归 macOS） |
| `std.sysplat_win_proc` | `sys` | supported | — | — | supported | — | supported | supported | Win32 流式管道胶水 |
| `std.sysplat_lnx_proc` | `sys` | supported | — | — | — | supported | — | — | Linux 流式管道胶水 |
| `std.sysplat_mac_proc` | `sys` | — | — | — | — | — | — | — | macOS (Darwin) 流式管道与信号胶水（Windows 编/装已验，原生运行归 macOS） |
| `std.path` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.file.path` |
| `std.file` | `sys` | supported | `avc/fs` | `avrs` | supported | supported | supported | supported | `platform.file` |
| `std.io` | `sys` | supported | `avc/io` | — | supported | supported | supported | supported | `platform.io.*` |
| `std.env` | `sys` | supported | `avc/env` | `avrs` | supported | supported | supported | supported | `platform.env` |
| `std.process` | `sys` | supported | `avc/process` | `avrs` | supported | supported | supported | supported | `platform.process` |
| `std.time` | `sys` | supported | `avc/time` | `avrs` | supported | supported | supported | supported | `platform.clock` |
| `std.rand` | `sys` | supported | `avc/rand` | `avrs/entropy` | supported | supported | supported | supported | `platform.entropy` |
| `std.storage` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.file` |
| `std.zip` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.file` |
| `std.fs` | `sys` | supported | `avc/fs` | `avrs` | supported | supported | supported | supported | `platform.file` |
| `std.filedigest` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.file` |
| `std.gzipfile` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.file` |
| `std.buffer` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.mem` |
| `std.bytestream` | `sys` | supported | — | — | supported | supported | supported | supported | `platform.io.*` |
| `std.tty` | `sys` | supported | `avc/tty` | `avrs/tty` | supported | supported | supported | supported | `platform.io.*` |
| `std.httpwire` | `http` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.*` |
| `std.httpfile` | `http` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.*` |
| `std.httpclient` | `http` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.*` |
| `std.httpserver` | `http` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.*` |
| `std.http` | `http` (opt-in) | supported | `avc/http` | `avrs/http` | supported | supported | supported | supported | `platform.net.*` |
| `std.sysplat_sig` | `signal` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.signal` |
| `std.signal` | `signal` (opt-in) | supported | `avc/signal` | `avrs/signal` | supported | supported | supported | supported | `platform.signal` |
| `std.sysplat_netpoll` | `netpoll` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.read` |
| `std.netpoll` | `netpoll` (opt-in) | supported | `avc/netpoll` | `avrs/netpoll` | supported | supported | supported | supported | `platform.net.read` |
| `std.sysplat_thread` | `thread` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.thread` |
| `std.sysplat_atomic` | `thread` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.atomic` |
| `std.atomic` | `thread` (opt-in) | supported | `avc/atomic` | `avrs/atomic` | supported | supported | supported | supported | `platform.atomic` |
| `std.thread` | `thread` (opt-in) | supported | `avc/thread` | `avrs/thread` | supported | supported | supported | supported | `platform.thread` |
| `std.sysplat_netx` | `netx` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.net.*` |
| `std.udp` | `netx` (opt-in) | supported | `avc/udp` | `avrs/udp` | supported | supported | supported | supported | `platform.net.*` |
| `std.ipc` | `netx` (opt-in) | supported | `avc/ipc` | `avrs/ipc` | supported | supported | supported | supported | `platform.net.*` |
| `std.dns` | `netx` (opt-in) | supported | `avc/dns` | `avrs/dns` | supported | supported | supported | supported | `platform.net.*` |
| `std.sysplat_fsx` | `sysx` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.file.advanced` |
| `std.sysplat_info` | `sysx` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.sys.info` |
| `std.fsx` | `sysx` (opt-in) | supported | `avc/fsx` | `avrs/fsx` | supported | supported | supported | supported | `platform.file.advanced` |
| `std.info` | `sysx` (opt-in) | supported | `avc/info` | `avrs/info` | supported | supported | supported | supported | `platform.sys.info` |
| `std.sysplat_dl` | `dl` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.dl` |
| `std.dl` | `dl` (opt-in) | supported | `avc/dl` | `avrs/dl` | supported | supported | supported | supported | `platform.dl` |
| `std.sysplat_sqlite` | `sqlite` (opt-in) | supported | — | — | supported | supported | supported | supported | `platform.sqlite` |
| `std.sqlite` | `sqlite` (opt-in) | supported | `avc/sqlite_c` | `avrs/sqlite` | supported | supported | supported | supported | `platform.sqlite` |

## 3. L1 AV/C 与 AV/Rust 原生 Provider 骨架（`stdlib/ace/avc/` & `stdlib/ace/avrs/`）

| 文件 | 覆盖面 | 验证路径 |
|---|---|---|
| `stdlib/ace/avc/env.c.at` | `env_has`/`env_get_len`/`env_get_byte`（非法名 `-7`/未设 `-203`） | `avc_1219` + `project_ffi_1247` + Linux VM |
| `stdlib/ace/avc/fs.c.at` | 字节文件读写/存在性/长度/删除/错误码 | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/io.c.at` | `mkdir`/`rmdir`/`is_dir`（NUL `-7`/超长 `-9`） | `avc_1219` + `project_ffi_1247` + Linux VM |
| `stdlib/ace/avc/net.c.at` | IPv4 解析/八位组读取/TCP 闭口探测 | `avc_1219` + `project_ffi_1247` + Linux VM |
| `stdlib/ace/avc/process.c.at` | `pid`/`cwd_len`/`env_has`/`env_len`/退出码归一 | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/rand.c.at` | 非凭据确定性 PRNG（`u31`/`range`） | `avc_1219` + `project_ffi_1247` + Linux VM |
| `stdlib/ace/avc/time.c.at` | 单调毫秒时钟（低/高 32 位与睡眠） | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/thread.c.at` | 线程 CPU 核心数、让出与休眠（`-22`） | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/udp.c.at` | `127.0.0.1` UDP 回环探测（Winsock2 / POSIX） | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/ipc.c.at` | 匿名管道写读回环（`CreatePipe` / `pipe`） | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/dns.c.at` | `getaddrinfo` `AF_INET` 本地解析校验 | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/dl.c.at` | `GetModuleHandleA(NULL)` / `dlopen(NULL)` 自句柄探测 | `avc_1219` + Linux VM (`192.168.29.131`) |
| `stdlib/ace/avc/{fsx,info,tty,signal,atomic}.c.at` | `lstat_kind`/`set_readonly`/`hard_link`/`cpu_count`/`page_size`/`isatty`/`cols`/`SIGINT`/`Interlocked*` + `process` `popen` 管道 | `wave13a_avc_l1_1289` |
| `stdlib/ace/avrs/{str,math,file,env,time,process,entropy}.rs.at` | AV/Rust 核心/系统/进程/熵原语（Windows + Linux musl） | `avrs_stdlib_1114` + `project_ffi_1247` + Linux VM |
| `stdlib/ace/avrs/{thread,atomic,udp,ipc,dns,dl,fsx,info,signal,tty}.rs.at` | AV/Rust 并发/原子/UDP/IPC/DNS/DL/FSX/Info/Signal/TTY 原语（保留 `tls`） | `wave13b_avrs_l1_1290` |
| `stdlib/ace/avc/{netpoll,http}.c.at` & `stdlib/ace/avrs/{netpoll,http}.rs.at` | `netpoll` loopback readiness (`WSAPoll`/TCP) + `http` loopback HTTP/1.1 200（`AV/C` 20 + `AV/Rust` 24 L1 齐平） | `wave13c_avc_avrs_net_http_1291` |
| `stdlib/ace/avc/{sqlite_c,tls}.c.at` & `stdlib/ace/avrs/sqlite.rs.at` | `PLAN-1301` P1：`avc/sqlite_c` 替换为真实 `ace_std_sqlite.dll`、新增 `avc/tls`（21 模块）与零依赖 `avrs/sqlite`（25 模块） | `avc_1219` + `avrs_l1_1290` + `stdlib_autodown_ffi_1293` |

## 4. L4 场景装配 Profile 与裸机体积基线（`stdlib_matrix_audit_1235` 实测）

- **L4 四类 Profile 隔离**（`V-02` 锁定）：
  1. `bare-metal`：仅装配 `stdlib_assembled_files` 子集，零 `sys.*`，零 `ws2_32`/`advapi32`/`bcrypt`。
  2. `cli-tool`：按需装配 `sys.fs`/`sys.process` + `std.cli`/`std.log`，不拉取 `http*`/`signal`/`netpoll`。
  3. `net-service`：按需装配 `std.httpclient`/`std.netpoll`，不拉取 `signal`。
  4. `ffi-host`：仅装配 `std.ffi_frame` 与所需算法积木，零 `http*`/`netpoll`。
- **裸机 AC PE 实测体积**（门禁 `<= 524,288 B` / `512 KiB`，`MnDriver::build_collections_checked` 经 `closures::prune_units` 裁剪不可达 MIR 单元，`V-01` 实测回填）：
  - `bm_collections_algo`（`memstorage + collections + algo`）：`77,824` B（`76.0 KiB`，零 `sys.*`，零 `ws2_32/advapi32/bcrypt`）
  - `bm_digest_crypto`（`bytes + digest + crypto`）：`121,856` B（`119.0 KiB`，零 `sys.*`，零 `ws2_32/advapi32/bcrypt`）
  - `bm_reactor_taskgroup`（`cancel + reactor + taskgroup`）：`86,016` B（`84.0 KiB`，零 `sys.*`，零 `ws2_32/advapi32/bcrypt`）
  - `v01_collections_ext`（`bytes + conv + text + collections_ext`）：`422,400` B（`412.5 KiB`，零 `sys.*`，零 `ws2_32/advapi32/bcrypt`）
  - `v02_iter`（`bytes + text + collections_ext + iter`）：`224,256` B（`219.0 KiB`，零 `sys.*`，零 `ws2_32/advapi32/bcrypt`）
- **CAP 声明式弹性装配 Profile（PLAN-1282，对接 Design 46）**：
  - `assemble_stdlib_for_cap_profile(profile, app_files, entry, ctx)` 支持五大 Profile：`mcu-static@1`（仅 `mcu.noalloc`/`mcu.hal`，`< 64 KiB` PE 门禁）、`bare-metal@1`（纯 Auto `<= 512 KiB`，零 `sys.*`）、`wasm-sandbox@1`（零 OS 沙箱）、`cli-tool@1`（基础 `sys.*`，禁止 `io.http`/`io.netpoll`/`io.signal`/`os.dl`）与 `server@1`（完整 L1 + opt-in 集合），跨域调用 fail-closed 返回 `cap.profile-forbidden`。

## 5. Wave 14 标准库 AutoDown 全量测试矩阵与统一门禁（`cargo t ace-stdlib-full`）

- **统一门禁入口**（`scripts/test-groups.toml`）：`cargo t ace-stdlib-full` 串联 `ace-stdlib-conformance`、`ace-av`（`stdlib_autodown_` + `stdlib_matrix_audit_1235`）与 `ace-abi`（`avc_1219` + `wave13` + `stdlib_autodown_ffi_1293`）。
- **纯 Auto 六端深度语料（PLAN-1292，Wave 14-A）**：`crates/auto-lang/test/cases/stdlib/pure/*.case.ad`（13 个用例）真实 `use std.<mod>.*` 覆盖并实跑全部 `84/84` `stdlib_assembled_files`（`av`/`ac`/`a2r`/`a2py`/`a2c`/`a2ts`），Runner 自动校验传递依赖裁剪与 `PE <= 512 KiB` + 零 OS DLL。
- **L1 系统能力多端 + 负控（PLAN-1293，Wave 14-B）**：`crates/auto-lang/test/cases/stdlib/sys/*.case.ad` 覆盖全部 `19/19` L1 系统模块；`sys/core_a2x.case.ad` 与 `sys/file_fs_a2x.case.ad` 实跑 `av`+`ac`+`a2r`+`a2py` 四端（含文件缺失反例）；`sys/negative_grants.case.ad` 验证 3 条无授权 `host.unauthorized` fail-closed 拦截。
- **可执行 FFI AutoDown（PLAN-1293，Wave 14-B；PLAN-1298 / PLAN-1301 / PLAN-1302 更新）**：`crates/auto-lang/test/cases/stdlib/ffi/ffi.suite.ad`（`avc_l1_full.case.ad` + `avrs_l1_full.case.ad`）由 `stdlib_autodown_ffi_1293` 直接加载并实跑 `AV/C`（21/21 模块，含真实 `sqlite_c` + `tls` 与 `PLAN-1302` 句柄/批量 I/O）与 `AV/Rust`（24 零依赖模块实跑〔含 `json` + `sqlite` + `PLAN-1302` 句柄/批量 I/O〕+ `tls` 共 25/25 模块校验，含 NUL/空串/超长/未设环境变量反例）。

> **延伸审计**：各模块自研实现与 C/Rust FFI 外部库依赖边界、必要性评估及下一阶段可选 FFI 演进议题见 [ACE/Native 标准库自研与 FFI 边界审计](ace-native-vs-ffi-audit.md)（2026-12-08）。
