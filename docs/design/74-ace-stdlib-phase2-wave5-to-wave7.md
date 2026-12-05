# Design 74: ACE 标准库二期演进——基础补强、并发网络硬实力与六端全绿闭环（Wave 5 – Wave 7）

- **状态**: `completed`（Wave 5 `PLAN-1236..1238`、Wave 6 `PLAN-1241..1243`、Wave 7 `PLAN-1245..1247` 与 `PLAN-1248`/`PLAN-1250` 已全部 `archived` 落主，全 97 模块闭环）
- **日期**: 2026-12-05
- **前置基线**: [Design 72: ACE 模块化标准库演进（Wave 1 – Wave 4，11/11 `archived`）](72-ace-modular-stdlib-evolution.md)
- **关联文档**:
  - [Design 00: 设计索引](00-intro.md)
  - [Design 56: ACE M2 FFI 与原生标准库](56-ace-m2-ffi-and-native-stdlib.md)
  - [ACE M2 交付路线 §44](strategy/ace-m2-delivery-roadmap.md#44-二期标准库演进wave-5--wave-7design-742026-12-05)
  - [六端支持矩阵与裸机体积基线](../specs/stdlib/design/ace-six-backend-matrix.md)
  - [AV/C Provider 覆盖矩阵](../specs/stdlib/design/av-c-provider-coverage.md)
  - [AV/Rust Provider 覆盖矩阵](../specs/stdlib/design/av-rust-provider-coverage.md)
  - [ACE 标准库领域迁移差额](../specs/stdlib/design/ace-domain-migration-readiness.md)

---

## 0. 目标与定位

在 [Design 72](72-ace-modular-stdlib-evolution.md) 完成 Wave 1–4（共 11 项计划、61 个冻结模块、裸机 AC PE 体积 `76–119 KiB`、零 OS 导入与 L4 四场景隔离门禁）的基础上，本文档规划 **ACE 标准库二期演进（Wave 5 – Wave 7，共 9 个方向）**。

对照 **C (C11/C23 + POSIX)、Go、Zig、Rust** 四门系统语言标准库及本仓实测矩阵，二期重点补齐五大类结构性缺口，同时继续严守 **L0–L4 正交积木分层** 与 **零不必要依赖裁剪**：

---

## 1. 五大类遗漏与结构性差距

| 维度 | 当前 ACE 现状（61 模块） | 对标参考 | 二期补齐目标 |
|---|---|---|---|
| **D1. L0 数值、位运算、格式化与确定性随机** | `math.at` 仅含 `abs/min/max/square/cube` 及 5 个无 NaN 近似；`conv.at` 无 `parse_f64`/`from_f64`；位/字节序操作散落在 `digest`/`crypto`/`gzip`；`rand.at` 强依赖 OS 熵源 | C `<math.h>`、Go `math/bits`/`encoding/binary`/`fmt`/`strconv`/`math/rand/v2`、Zig `std.math`/`std.fmt` | 新增纯 Auto 零 OS 模块 `std.bits`、`std.mathx`、`std.fmt`、`std.prng`（含 RFC 9562 UUID v4/v7） |
| **D2. L0/L2 统一错误链与测试/基准框架** | 各模块散落负整数常量，无错误链/上下文包装；缺标准 `std.testing` 断言 diff、结构化报告、基准统计与模糊输入生成 | Go `errors`/`testing`、Zig `std.testing`、Rust `core::error` | 新增纯 Auto `std.error` 与 `std.testing`（suite/diff/JSON/bench stats/fuzz gen） |
| **D3. L2 有序容器、哈希映射与迭代器范式** | `collections.at` 仅有 `RingBuf`/`ByteVec`/`IntVec`/`int` 哈希表，`map_str.at` 为 `O(n)` 线性扫描；缺 `BTreeMap`、`BinaryHeap`、`BitSet`、`LruCache` 与迭代器组合子 | Rust `alloc`/`iter`、Go `slices`/`maps`/`container/heap`、Zig `std.PriorityQueue` | 新增 `std.collections_ext`（`BinaryHeap`/`BitSet`/`BTreeMap`/`LruCache`/`StrMap`）与 `std.iter` |
| **D4. L1 OS 多线程、网络全家桶与高级系统原语** | `platform_io.rs`（119 符号）缺少 OS 线程/原子/Futex、UDP、Unix Socket/Named Pipe、IPv6/DNS、TLS 服务端/mTLS/ALPN、WebSocket、HTTP 路由、symlink/`flock`/`mmap`/watcher、`sys.info`/`sys.dl` | POSIX、Go `os`/`net`/`sync/atomic`、Rust `std::thread`/`net`、Zig `std.DynLib` | Wave 6 分三步补齐 `sys.thread`+`std.atomic`、网络全家桶、`sys.fs` 高级/`sys.dl`/`std.tz` |
| **D5. L3 高级安全、归档序列化与六端全绿** | 缺 SHA-512/BLAKE3/AES-GCM/PBKDF2/Ed25519/X25519/PEM-DER、`std.tar`/ZIP Deflate 写入/CBOR/MsgPack、`std.db` 契约；`AV/C` 仅 3 模块、`A2R`/`A2PY` 存在 `—` 项、项目级 `use.c`/`use.rs` 仍受限 | Go `crypto/*`/`archive/tar`/`database/sql`、Rust `serde`/`rustls` | Wave 7 补齐高级密码学、归档/二进制编码与 `AV/C`/`AV/Rust`/`A2R`/`A2PY` 六端对齐 |

---

## 2. 三波演进路线（Wave 5 – Wave 7，共 9 项）

**Wave 5（`PLAN-1236`–`PLAN-1238`）已全部 `archived` 收官**（模块总数由 61 增至 69）；Wave 6 与 Wave 7 依次取号推进：

| 波次 | 计划 / 方向 | 核心交付物 | 主要解锁目标 | 状态 |
|---|---|---|---|---|
| **Wave 5** | **[PLAN-1236 `std.bits`、`std.mathx`、`std.fmt` 与 `std.prng`/UUID](../plans/archive/1236-m2-bits-mathx-fmt-prng-and-uuid.md)** | 16/32 位运算/字节序/LEB128/饱和算术、完整初等数学、浮点格式化/解析、零 OS PRNG 与 RFC 9562 UUID v4/v7 | 关闭 D1（L0 数值与格式化基石） | `archived（7/7 已落主）` |
| **Wave 5** | **[PLAN-1237 `std.error` 结构化错误链与 `std.testing` 测试/基准框架](../plans/archive/1237-m2-structured-error-and-test-bench-framework.md)** | `std.error` 错误链与域归类、`std.testing` 断言 diff / JSON 报告 / 基准统计 / 确定性模糊生成器 | 关闭 D2（工程测试与错误治理） | `archived（7/7 已落主）` |
| **Wave 5** | **[PLAN-1238 有序容器、优先队列、位图、LRU、哈希串表与 `std.iter`](../plans/archive/1238-m2-ordered-collections-heap-bitset-and-iter.md)** | `std.collections_ext`（`BinaryHeap`/`BitSet`/`BTreeMap`/`LruCache`/`StrMap`）与 `std.iter`（序列管道/Top-K/KMP/字符串排序） | 关闭 D3（容器与算法完整体） | `archived（7/7 已交付）` |
| **Wave 6** | **[PLAN-1241 `sys.thread` 与 `std.atomic`（OS 多线程、硬件原子与 Futex）](../plans/archive/1241-m2-os-threads-atomics-and-futex.md)** | `platform.thread.*` / `SRWLOCK+CV` / `futex` 宿主原语、硬件 CAS/fetch_add、`os_mutex_*` 与受控 OS worker 线程 | 关闭 D4（多核并行底座） | `archived（7/7 已落主）` |
| **Wave 6** | **[PLAN-1242 `sys.net` 全家桶（UDP、本机 IPC、IPv6/DNS、TLS 服务端、WebSocket/HTTP 路由）](../plans/archive/1242-m2-net-udp-ipc-ipv6-tls-server-and-ws.md)** | `std.netaddr`/`std.wsframe`/`std.httprouter`（纯 Auto）+ `std.udp`/`std.ipc`/`std.dns`/TLS 服务端/mTLS/ALPN | 关闭 D4（全功能网络栈） | `archived（7/7 已落主）` |
| **Wave 6** | **[PLAN-1243 `sys.fs` 高级原语、`sys.info`、`sys.dl` 与 `std.tz`](../plans/archive/1243-m2-fs-advanced-info-dl-and-timezone.md)** | `std.tz`（纯 Auto 时区与 DST）+ `std.fsx`（链接/`flock`/`mmap`/监听）+ `env_list_keys`/`sys.info`/`sys.dl` | 关闭 D4（OS 系统能力完备） | `archived（7/7 已落主）` |
| **Wave 7** | **[PLAN-1245 高级密码学、KDF、Curve25519 与 X.509](../plans/archive/1245-m2-advanced-crypto-kdf-ecc-and-x509.md)** | SHA-512 / BLAKE3、AES-GCM、PBKDF2/Argon2id、Ed25519 / X25519、PEM / ASN.1 DER / X.509 解析 | 关闭 D5（现代安全生态） | `archived（7/7 已完成，10/10 三端全绿）` |
| **Wave 7** | **[PLAN-1246 现代归档、二进制编码、JSON Writer 与 `std.db`](../plans/archive/1246-m2-tar-zipwrite-binenc-jsonwriter-and-db.md)** | `std.tar`（`.tar`/`.tar.gz`）、ZIP Deflate 写入、Base32/Base64URL、CBOR/MsgPack、统一 JSON Writer 与 `std.db` | 关闭 D5（数据与归档闭环） | `archived（7/7 已完成，5/5 三端全绿）` |
| **Wave 7** | **[PLAN-1247 六端全绿闭环、项目级 `use.c`/`use.rs` 与泛型 Spec 契约](../plans/archive/1247-m2-six-backend-closure-project-ffi-and-generic-specs.md)** | `AV/C` 与 `AV/Rust` 补齐 L1 `sys.*`、`A2R`/`A2PY` 六端矩阵全绿、开放项目级 `use.c`/`use.rs` 与容器/IO 泛型 Spec 化 | 六端全绿 + 超越四门对标语言 | `archived（7/7 已完成，六端全绿）` |
| **Wave 7-C Slice 1** | **[PLAN-1248 A2R L1 157/157 平台运行时与 `use.c` C Provider 接线](../plans/archive/1248-ace-a2r-l1-stdlib-and-c-provider.md)** | `a2x_runtime` 补齐全部 48 个缺失 `a2x_*` 平台原语（`157/157` 覆盖）、A2R `use.c` 准备闭包验证与链接/DLL 打包 | 关闭 `D-1169-02`（A2R 侧）与 A2R L1 矩阵全绿 | `archived（6/6 已交付）` |
| **Wave 7-C Slice 2** | **[PLAN-1250 A2R/A2PY 富 `ResourceSig` 外语桥与 A2PY `use.c` C Provider 接线](../plans/archive/1250-ace-a2x-rich-foreign-bridge-and-a2py-c-provider.md)** | A2R/A2PY 精确参数序、多 `ViewText`、0 参、`Handle`、受检 `I64/U64/Handle` 返回与 A2PY 动态多 provider DLL 装载 | 彻底关闭 `D-1169-02`（A2R+A2PY 双车道） | `archived（6/6 已交付）` |

---

## 3. 工程纪律

1. **正交隔离**：L0/L2 纯 Auto 新模块一律落在 `stdlib/ace/asm/`，零 `sys.*` 导入；原有 `math.at`/`collections.at` 保持字节冻结，避免破坏 972/1228 既有合约。
2. **四位一体接线**：每个新增 `asm` 模块必须同步注册 `stdlib.rs`、`ace-six-backend-matrix.md`、`gen_ace_stdlib_api_docs.py --check` 与 `docs/specs/stdlib/design/` 规范。
3. **跨端与体积门禁**：Wave 5 每个模块均需在 `AV`、原生 `AC PE`（`<= 512 KiB`、零额外 DLL）与 `A2R`（`rustc --edition 2021`）三端实跑通过，单测耗时 `<= 10.0s`。
