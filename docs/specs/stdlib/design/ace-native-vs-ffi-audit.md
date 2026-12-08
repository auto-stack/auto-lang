# ACE / Native 标准库自研与 FFI 边界审计与演进分析

> **状态**：`active` · 现状审计与后 Wave 14 演进输入（2026-12-08，基于 Wave 14 收官后的实际代码盘点）
> **关联文档**：
> - [六端支持矩阵与裸机体积基线](ace-six-backend-matrix.md)
> - [标准库后端覆盖与单 AV 多 provider](../../../design/stdlib/backend-provider-coverage.md)
> - [Design 56：ACE M2 完整 FFI 与新版标准库](../../../design/56-ace-m2-ffi-and-native-stdlib.md)
> - [Design 75：ACE 标准库三期演进（Wave 8 – Wave 11 / 14）](../../../design/75-ace-stdlib-phase3-wave8-to-wave11.md)

---

## 1. 实现全景盘点（四层架构分类）

### 1.1 完全自研 · 纯 Auto 语言实现（零 OS、零 FFI）

- **装配标准库核心与扩展积木（`stdlib/ace/asm/`，84 个正式装配模块 + 2 个兼容嫁接 `builder.at`/`map_str.at`，总计约 1.05 MB 纯 Auto 源码）**：
  - 注册真源见 `experimental/ace/crates/core/src/source/packages/stdlib.rs` 的 `stdlib_assembled_files()`。
  - **L0 基础与裸机/MCU**：`math`、`mathx`、`char`、`conv`、`bits`、`bytes`（UTF-8/Hex/Base64）、`hash`、`fmt`（含 `format_f64`/`parse_f64`）、`prng`（UUID v4/v7）、`error`、`ffi_frame`、`memstorage`、`mcu`、`noalloc`、`crc`、`cobs`、`slip`、`hal_specs`、`netaddr`、`glob`、`diff`、`template`、`wcwidth`、`metrics`、`trace`。
  - **L2 数据结构、流与并发原语**：`list`、`text`、`map`、`collections`、`collections_ext`（Heap/BitSet/BTreeMap/LRU）、`iter`、`algo`、`streamio`、`digest_io`、`cancel`、`sync`、`reactor`、`taskgroup`、`ansi`、`testing`。
  - **L3 协议、编解码、压缩、密码学与数据格式**：`url`、`digest`、`gzip`、`archive`、`tar`、`zipwrite`、`lz4`、`zstd`、`datetime`、`tz`、`unicode`（16.0.0 静态表，约 99 KB）、`regex`（有界 Thompson NFA）、`jsonstream`、`jsonwriter`、`csvstream`、`yaml`、`xml`、`toml`、`mime`、`binenc`（Base32/CBOR/MsgPack）、`protobuf`、`bigint`、`decimal`、`stats`、`linalg`（含 FFT）、`cli`、`log`、`config`、`wsframe`、`httprouter`、`hpack`、`http2`、`mqtt`、`modbus`、`pgwire`、`crypto`（HMAC/HKDF/ChaCha20-Poly1305）、`cryptox`（SHA-512/BLAKE3/AES-GCM）、`kdf`（BLAKE2b/PBKDF2/Argon2id）、`ecc`（X25519/Ed25519）、`x509`、`jwt`、`totp`、`db`（内存 SQL 子集）、`specs`。
- **单文件 / AGE 域纯 Auto 模块**：
  - `stdlib/ace/std/{json.at, json_auto.at, csv.at, url.at, redis.at, net.at, list.at, math.at, text.at}` 与 `stdlib/ace/age/math.at`（其中 `redis.at`、`net.at` 的 RESP2/HTTP 协议栈完全由 Auto 实现，仅下沉 TCP 字节读写到 `platform.net/1`）。
- **系统库上层协议与适配逻辑（`stdlib/ace/sys/`）**：
  - `path`、`storage`、`zip`、`filedigest`、`gzipfile`、`buffer`、`bytestream`、`httpwire`、`httpfile`、`httpclient.at`（1557 行纯 Auto HTTP/1.1 流式客户端）、`httpserver.at`、`http.at`、`syscommon.at`（UTF-8/UTF-16 转换与 Win32 命令行解析均在 Auto 源码内完成，不委托宿主库）。

### 1.2 完全自研 · 零 libc/CRT 原生运行时（Cranelift 直出机器码 + `#![no_std]` Rust 静态库，仅直调 OS ABI / 裸 syscall）

这一层虽用 Rust/Cranelift 编写，但**不链接 `libc`/`ucrtbase`/`msvcrt` 或任何第三方外部库**，属于编译器自带的底层原生运行时，而非外部 FFI 封装：

- **Cranelift 直出平台 shim**：
  - **Windows**：`experimental/ace/crates/native/src/platform_io.rs` + `platform_io_sys973.rs` 直接发射 Win64 COFF，仅链接 `kernel32.lib` + `bcrypt.lib`（`BCryptGenRandom`），授权网络程序才按需链接 `ws2_32.lib`（见 `link_driver.rs`）。
  - **Linux**：`experimental/ace/crates/native/src/platform_io_linux.rs` 直接发射 ELF + 裸 `mn_syscall*` stub，零 libc。
- **自研 `#![no_std]` 静态运行时**：
  - `experimental/ace/crates/text-runtime`：自写 `memcpy`/`memset`/`memcmp`、浮点格式化、Unicode 大小写映射、拥有权字符串内存管理。
  - `experimental/ace/crates/collections-runtime`：Arena、容器表、纯 `#![no_std]` JSON 值引擎（`src/json.rs`，与解释器逐字节一致且带内存/深度/节点预算）、纤维/调度器、以及 `pio_1147.rs`/`pio_net.rs`/`pio_sysx.rs`（Win32 直调 `kernel32`/`ws2_32`）和 `pio_linux.rs`/`pio_linux_net.rs`/`pio_linux_sysx.rs`（Linux 全部走裸 `syscall`，零 libc）。
  - `experimental/ace/crates/sched-runtime`、`data-runtime`、`typed-entry-runtime`：零第三方依赖，仅接触 `kernel32` / Linux 裸 `syscall`。
- **Linux 零 libc 边界暴露的两处系统能力缺口**：
  1. `pio_linux_net.rs::mn_pio_net_dns_resolve` 仅硬编码识别 `localhost` 和 IP 字面量，真实域名返回 `OS_FAILED`；
  2. `pio_linux_sysx.rs::mn_pio_dl_*` 全部返回 `UNSUPPORTED`（静态无 libc ELF 缺少动态链接器 `ld.so` / `dlopen`）。

### 1.3 借助 C/FFI 或 Rust/FFI 实现的模块清单

| 模块 / 能力 | 机制 | 实际调用的外部库 / 运行时 | 代码位置 | 备注 |
|---|---|---|---|---|
| **TLS 1.2/1.3 流式客户端 & 服务端** (`NetTlsConnect` / `NetTlsSrvOpen` / `avc/tls`) | **Rust/FFI (`cdylib` C-ABI)** | `rustls = 0.23.46` (`ring`) + `rustls-native-certs = 0.8.4` | `experimental/ace/crates/tls-stream-provider/src/lib.rs`（含 `ace_tls_abi_version`）；`AV`/`AC`/`A2R` 与 `stdlib/ace/avc/tls.c.at` 均通过清单校验的同级目录 / `AUTO_STDLIB_NATIVE_DIR` / 四级发现动态加载 | **主线 AC/Win32、AV/native 与 AV/C 共同使用**；`PLAN-1300`/`1301` 已消除零配置同级分发下的手工环境变量依赖；Linux AC 侧 (`pio_linux_net.rs`) 尚未接入 |
| **AV/Rust 一次性 TLS 交换** (`avrs/tls`) | **Rust/FFI (`auto-ffi dep`)** | `rustls = 0.23.46` (`ring`) + `rustls-native-certs = 0.8.4` | `stdlib/ace/avrs/tls.rs.at` | 含 HTTP CONNECT 代理支持 |
| **关系型数据库 `std.sqlite`** | **C/FFI (`ace_std_sqlite` `cdylib` + `use.c p967_sqlite` 兼容 + A2PY `sqlite3`)** | 内容锁定的真实 SQLite amalgamation (`sqlite3.c`/`sqlite3.h`；`ace-sqlite-provider` 通过 `rusqlite bundled` 静态吸收) | `stdlib/ace/sys/{sysplat_sqlite,sqlite}.at`（`AV`/`AC`/`A2R`/`A2PY` 四端，经 `ace-stdlib-native` 零配置加载）；`stdlib/ace/avc/sqlite_c.c.at` 与 `stdlib/ace/avrs/sqlite.rs.at`（均已收口至真实 `ace_std_sqlite.dll`）；`stdlib/ace/std/sqlite.at` 保留 `p967_sqlite` 回归 | `PLAN-1300` + `PLAN-1301`（P1）已完成四端与 `AV/C`、`AV/Rust` 全线收口，彻底移除 141 行假内存表原型 |
| **AV/Rust JSON（已收口）** (`avrs/json`) | **纯 Rust 自研（零外库）** | **无外部 crate**（`PLAN-1298` 已移除 `serde_json`，改用自研 RFC 8259 解析器） | `stdlib/ace/avrs/json.rs.at` | 2026-12-08 `PLAN-1298` 收口完成；`f0_json.rs` 仍保留用于验证 `auto-ffi dep` 外库机制 |
| **AV/C L1 系统库（已实用化升级）**（其余 19 个模块） | **C/FFI (`stdlib/ace/avc/*.c.at`)** | **无第三方 C 库**，仅调用 CRT/`libc` + Win32/Winsock2/BCrypt 或 POSIX/`pthread`/`dlfcn` | `stdlib/ace/avc/{atomic,dl,dns,env,fs,fsx,http,info,io,ipc,net,netpoll,process,rand,signal,thread,time,tty,udp}.c.at` | 仅服务 `AV/C` 后端；`PLAN-1302`（P2）已将核心 `fs`/`io`/`net`/`process`/`env` 升级为句柄化与批量 I/O 实用 API |
| **AV/Rust L1 系统库（已实用化升级）**（其余 22 个模块） | **Rust/FFI (`stdlib/ace/avrs/*.rs.at`)** | **无第三方 crate**，仅调用 Rust `std::*`（`dl.rs.at` 在 Windows 上调 `LoadLibraryA`） | `stdlib/ace/avrs/{atomic,console,dl,dns,entropy,env,file,fsx,http,info,ipc,math,net,netpoll,process,rand,signal,str,thread,time,tty,udp}.rs.at` | 仅服务 `AV/Rust` 后端；`PLAN-1302`（P2）已将核心 `file`/`net`/`process`/`env` 对称升级为句柄化与批量 I/O 实用 API |

---

## 2. FFI 必要性深度评估（Native 实现难度 × 外部库成熟度）

### 2.1 TLS（`rustls` + `ring` + `rustls-native-certs`）—— 高度必要，必须保留 FFI
- **Native 实现难度（极高，安全高危区）**：尽管 `stdlib/ace/asm/` 已自研 `crypto`/`cryptox`/`ecc`/`x509` 等积木，但生产级 TLS 1.2/1.3 仍存在四重硬门槛：
  1. 常量时间（constant-time）与抗计时/缓存侧信道保证，以及 AES-NI/CLMUL 等硬件指令加速；
  2. 完整公网 PKI 校验（RSA-PSS/PKCS#1 v1.5、ECDSA P-256/P-384、SAN/Name Constraints/EKU/路径验证）与跨 OS 根证书库集成（`x509.at` 当前仅覆盖 Ed25519 自签验签）；
  3. 协议状态机（握手降级防护、密钥轮换、会话票据、ALPN）及持续安全响应成本。
- **外部库成熟度（极高）**：`rustls` + `ring`（或 BoringSSL/OpenSSL/OS 原生 SChannel）经过长期审计与大规模生产验证。当前通过动态加载 `cdylib` 隔离外部依赖，既不破坏裸机 `<= 512 KiB` 与零额外 DLL 门禁，又具备生产可用性。
- **结论**：**完全必要，坚定保留 FFI Provider**；后续应补齐 Linux AC 侧 TLS 加载，并可评估 OS 原生 TLS 作为免分发 ~3 MiB `cdylib` 的可选 Provider。

### 2.2 SQLite（`p967_sqlite.c` + 真实 `sqlite3.c`）—— 高度必要，必须保留 C/FFI
- **Native 实现难度（极高）**：纯 Auto 的 `std.db`（37 KB）适合零 OS 沙箱、测试替身和内存 SQL 子集，但真正的嵌入式关系型数据库涉及 WAL/Journal 断电崩溃恢复、页缓存与 B-Tree 并发锁、基于代价的查询优化器（CBO）及 `.sqlite` 单文件二进制格式兼容性。
- **外部库成熟度（行业天花板）**：SQLite 提供单文件 C amalgamation（`sqlite3.c`/`sqlite3.h`）、零外部依赖、极高覆盖率测试与极稳定的 C ABI。
- **结论**：**完全必要**；改进重点是将 `p967_sqlite.c` 从单全局连接 `g_db` 升级为多连接句柄 + 参数化绑定 + 多列游标，并统一收口 `avc/sqlite_c.c.at` 的 141 行内存原型。

### 2.3 JSON（`avrs/json.rs.at` → `serde_json`）—— 非必要
- **Native 实现难度（低～中，且已完备）**：仓内已有纯 Auto `std.jsonstream` + `std.jsonwriter`、`stdlib/ace/std/json.at` + `json_auto.at`，以及 `#![no_std]` 原生运行时的 `collections-runtime/src/json.rs`。
- **外部库成熟度与性价比**：`serde_json` 虽然成熟，但跨 FFI 边界引入额外的句柄/字节拷贝与 Rust `std` 依赖链，对常规场景得不偿失。
- **结论**：**主线标准库无需 FFI**；可改用自研实现，`avrs/json.rs.at` 仅适合降格为 `auto-ffi dep` 外库构建链路的回归样例。

### 2.4 `avc` / `avrs` L1 骨架与 OS ABI 边界
- **纯计算子模块**（`avrs/str`、`avrs/math`、`avrs/rand`、`avc/rand`、`avc/net` IPv4 解析）：**非必要**，纯 Auto 已有更完整的零依赖实现。
- **L1 OS 封装**：对 `AC/Native` 无需走 `avc`/`avrs`；对 `AV/C`、`AV/Rust` 属于后端薄桥接，本身合理。
- **AC/Native 侧客观需要直调系统 C ABI 的 3 个边界**：
  1. **Linux `std.dl`**：静态无 libc ELF 无法低成本自研完整 ELF 动态链接器，若支持 Linux `dlopen` 必须委托系统 `libc`/`libdl`；
  2. **Linux 完整 NSS DNS**：纯 Auto/`no_std` 可实现轻量 RFC 1035 stub resolver（`/etc/hosts` + `/etc/resolv.conf`），但完整遵循 `/etc/nsswitch.conf` 仍依赖 `libc` 的 `getaddrinfo`；
  3. **macOS (Darwin)**：Apple 不保证裸 syscall 号稳定且强制链接 `libSystem.B.dylib`，未来原生落地时走 `libSystem` C ABI 是硬约束。

---

## 3. 反向视角：纯 Auto 模块的可选 FFI 演进边界

| 模块 | 当前纯 Auto 现状 | 建议定位与演进方向 |
|---|---|---|
| `std.zstd` | `stdlib/ace/asm/zstd.at`（4.4 KB）仅实现 Raw（type 0）与 RLE（type 1）块，不含 FSE/Huffman 压缩块（type 2） | **保留纯 Auto 零依赖基线**（满足 MCU/裸机/协议帧验证），同时通过可选 FFI Provider 机制支持接入标准 `libzstd` 实现完整互通与高压缩比 |
| `std.crypto` / `std.cryptox` / `std.kdf` / `std.ecc` | 完整纯 Auto 算法，通用标量/16-limb 运算 | **定位为可移植零依赖参考实现**；公网高安全/高吞吐场景可评估经审计的硬件加速 FFI Provider（`ring`/`aws-lc`/`libsodium`） |
| `std.gzip` / `std.zipwrite` | 解码支持 Fixed/Dynamic Huffman，编码仅写 Stored 未压缩块 | 基础 DEFLATE 压缩属于**中等难度，适合继续纯 Auto 自研**以保零依赖闭环；仅极致吞吐服务端再考虑可选 `zlib-ng` FFI |

---

## 4. 下一阶段演进方向（后 Wave 14 候选，待设计与立项）

> **2026-12-08 用户裁定（已转入专题设计 [标准库原生 FFI 依赖分发与本地加载架构](../../../design/stdlib/stdlib-native-ffi-distribution.md)）**：
> 优先采取“每模块固定单一最优默认实现、暂缓 `pac.at` 灵活切换”策略；并将**环节 1（供给：先做 Offline 安装包预置，未来扩展 `auto-man` Online 云端拉取）**与**环节 2（消费：统一本地发现/校验/加载）**彻底解耦。

1. **JSON 统一收口自研（`PLAN-1298` 已归档完成）**：`stdlib/ace/avrs/json.rs.at` 已改写为零外部依赖纯 Rust RFC 8259 解析器，标准库全面剥离 `serde_json`；`f0_json.rs` 保留在 `ace-abi` 作为 `auto-ffi dep` 外库构建回归样例。
2. **环节 2 统一本地发现加载 + 环节 1 Offline 闭环（`PLAN-1300` 已归档完成）**：已落地 `experimental/ace/crates/stdlib-native`（四级只读发现 + `stdlib-native.manifest.json` / `manifest.json` SHA-256 校验 + Offline 包构建/离线导入/`stage_for_app_output`）与 `experimental/ace/crates/sqlite-provider`（`ace_std_sqlite` 多句柄参数化 C-ABI），并接入 `av-core`、`collections-runtime/src/pio_net.rs`、`a2x-rust/src/rt.rs`，消除独立产物的手工环境变量依赖。
3. **二期扩展（Online `auto-man` 与可选 FFI 切换）**：在环节 2 稳固后，通过 `auto-man` 补齐云端多平台交叉制品拉取与内容寻址缓存，再评估 `std.zstd` 接入 `libzstd` 及 `pac.at` 模块级可选切换。
