//! PLAN-945 冻结公共标准库包 `std` 的源身份与具名未支持面。包名 `std`
//! 保留给本仓 `stdlib/ace/std/` 的冻结切片：非逐字节同源的 `std` 输入在
//! 绑定前拒绝（防用户包遮蔽冒充公共绑定）；`std.math` 上未导出的 i64
//! 公共族 abs/min/max 以 `ace.stdlib-unwired` 具名拒绝（先于调用，无窄化
//! 适配），区别于普通 `source.module-symbol` 拼写错误。
use super::binding::PackageModuleInput;

pub const STDLIB_PACKAGE: &str = "std";
pub const STDLIB_VERSION: &str = "1.0.0";
pub const STDLIB_UNWIRED: &str = "ace.stdlib-unwired";
pub const STDLIB_RESERVED: &str = "ace.stdlib-reserved";

const MATH_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/math.at");
const TEXT_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/text.at");
const LIST_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/list.at");
const AGE_MATH_SOURCE: &str = include_str!("../../../../../stdlib/ace/age/math.at");
const AGE_MATH3D_SOURCE: &str = include_str!("../../../../../stdlib/ace/age/math3d.at");
const JSON_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/json.at");
const JSON_AUTO_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/json_auto.at");
const CSV_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/csv.at");
const DECIMAL_AUTO_SOURCE: &str = include_str!("../../../../../stdlib/ace/std/decimal_auto.at");
pub(super) const AGE_MATH_MODULE: &str = "std::age_math";
pub(super) const AGE_MATH3D_MODULE: &str = "std::age_math3d";

pub(crate) fn auto_json_source() -> &'static str {
    static COMBINED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    COMBINED
        .get_or_init(|| format!("{JSON_SOURCE}\n{JSON_AUTO_SOURCE}"))
        .as_str()
}

pub(crate) fn auto_csv_source() -> &'static str {
    CSV_SOURCE
}

/// PLAN-1466: Ordinary Auto (`Faces::Auto`) first-class arbitrary-precision `Decimal` (`BigDecimal`).
pub(crate) fn auto_decimal_source() -> &'static str {
    DECIMAL_AUTO_SOURCE
}

/// PLAN-1124：普通 Auto 单文件面 `std::json` 的公开名 —— 记录、spec 与函数。
/// 程序引用了其中之一且未自行声明该名时才嫁接本模块。
pub(crate) const AUTO_JSON_NAMES: &[&str] = &[
    "JsonValue",
    "JsonEncodable",
    "parse",
    "parse_strict",
    "is_valid",
    "minify",
    "prettify",
    "encode",
    "encode_pretty",
];

/// PLAN-1124：普通 Auto 单文件面 `std::csv` 的公开名。
pub(crate) const AUTO_CSV_NAMES: &[&str] = &[
    "csv_parse",
    "csv_parse_with_delimiter",
    "csv_encode",
    "csv_encode_with_delimiter",
    "csv_parse_rows",
    "csv_encode_rows",
];

/// PLAN-1466：普通 Auto 单文件面 `Decimal`（任意精度 BigDecimal）的公开名。
pub(crate) const AUTO_DECIMAL_NAMES: &[&str] = &[
    "Decimal",
    "DEC_ROUND_HALF_UP",
    "DEC_ROUND_HALF_EVEN",
    "DEC_ROUND_DOWN",
    "DEC_ROUND_UP",
    "DEC_ROUND_FLOOR",
    "DEC_ROUND_CEILING",
];

/// 两模块的公开函数：程序自行声明的同名函数保持为程序自己的，嫁接体
/// 不再附加该入口。
pub(crate) const STDLIB_PUBLIC_ENTRY_POINTS: &[&str] = &[
    "parse",
    "parse_strict",
    "is_valid",
    "minify",
    "prettify",
    "encode",
    "encode_pretty",
    "csv_parse",
    "csv_parse_with_delimiter",
    "csv_encode",
    "csv_encode_with_delimiter",
    "csv_parse_rows",
    "csv_encode_rows",
    "DEC_ROUND_HALF_UP",
    "DEC_ROUND_HALF_EVEN",
    "DEC_ROUND_DOWN",
    "DEC_ROUND_UP",
    "DEC_ROUND_FLOOR",
    "DEC_ROUND_CEILING",
];

/// PLAN-131 T-21：AGE 数学库源文本（组件面事件车道按需嫁接同一份源）。
pub(crate) fn age_math_source() -> &'static str {
    AGE_MATH_SOURCE
}

pub(super) fn age_math_input() -> PackageModuleInput {
    PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "age_math".into(),
        source: AGE_MATH_SOURCE.into(),
        provider: None,
    }
}

/// The AGE package lane can opt into the existing source-owned JSON codec by import.
pub(crate) fn age_json_input() -> PackageModuleInput {
    PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "json".into(),
        source: JSON_SOURCE.into(),
        provider: None,
    }
}

pub(super) fn is_age_math_input(input: &PackageModuleInput) -> bool {
    input.package == STDLIB_PACKAGE
        && input.id == "age_math"
        && input.version == STDLIB_VERSION
        && input.source == AGE_MATH_SOURCE
        && input.provider.is_none()
}

pub(super) fn age_math3d_input() -> PackageModuleInput {
    PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "age_math3d".into(),
        source: AGE_MATH3D_SOURCE.into(),
        provider: None,
    }
}

pub(super) fn is_age_math3d_input(input: &PackageModuleInput) -> bool {
    input.package == STDLIB_PACKAGE
        && input.id == "age_math3d"
        && input.version == STDLIB_VERSION
        && input.source == AGE_MATH3D_SOURCE
        && input.provider.is_none()
}

pub(crate) fn is_frozen_age_json_module(input: &PackageModuleInput) -> bool {
    input.package == STDLIB_PACKAGE && input.id == "json" && input.version == STDLIB_VERSION
        && input.source == JSON_SOURCE && input.provider.is_none()
}

/// Ordinary Auto (`Faces::Auto`) source-owned JSON module composing `json.at` primitives and `json_auto.at`.
pub fn auto_json_input() -> PackageModuleInput {
    PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "json".into(),
        source: auto_json_source().into(),
        provider: None,
    }
}

/// Ordinary Auto (`Faces::Auto`) source-owned RFC-4180 CSV module (`stdlib/ace/std/csv.at`).
pub fn auto_csv_input() -> PackageModuleInput {
    PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "csv".into(),
        source: auto_csv_source().into(),
        provider: None,
    }
}

pub(crate) fn is_frozen_auto_std_module(input: &PackageModuleInput) -> bool {
    input.package == STDLIB_PACKAGE
        && input.version == STDLIB_VERSION
        && input.provider.is_none()
        && (matches!(input.id.as_str(), "json" if input.source == auto_json_source())
            || matches!(input.id.as_str(), "csv" if input.source == CSV_SOURCE))
}

/// 冻结 stdlib 输入（math/text 两模块，plain packages 面的原契约——
/// PLAN-946 加入 `std.list` 后本函数**不变**，math/text 消费者逐字节稳定）。
/// 身份 = 仓库文件内容本身。
pub fn stdlib_inputs() -> Vec<PackageModuleInput> {
    vec![
        PackageModuleInput {
            package: STDLIB_PACKAGE.into(),
            version: STDLIB_VERSION.into(),
            id: "math".into(),
            source: MATH_SOURCE.into(),
            provider: None,
        },
        PackageModuleInput {
            package: STDLIB_PACKAGE.into(),
            version: STDLIB_VERSION.into(),
            id: "text".into(),
            source: TEXT_SOURCE.into(),
            provider: None,
        },
    ]
}

/// PLAN-946：aggregates packages 线的冻结 stdlib 输入（仅 `std.list`——
/// List 参数公共函数的承载面；math/text 属 TextRecord 域，留在 plain 线，
/// 混域图在 aggregates 线具名拒）。身份同 = 仓库文件内容。
pub fn stdlib_aggregates_inputs() -> Vec<PackageModuleInput> {
    vec![PackageModuleInput {
        package: STDLIB_PACKAGE.into(),
        version: STDLIB_VERSION.into(),
        id: "list".into(),
        source: LIST_SOURCE.into(),
        provider: None,
    }]
}

/// `std` 包身份保留：模块 id、版本与源文本必须与冻结切片一致。
pub fn is_frozen_std_module(id: &str, version: &str, source: &str) -> bool {
    version == STDLIB_VERSION
        && (matches!(id, "math" if source == MATH_SOURCE)
            || matches!(id, "text" if source == TEXT_SOURCE)
            || matches!(id, "list" if source == LIST_SOURCE))
}

/// `std.math` 上具名未支持的 i64 公共族（abs/min/max）；其余未命中仍走
/// 普通 `source.module-symbol`。
pub fn unwired_reason(unit_key: &str, name: &str) -> Option<String> {
    if unit_key != "std::math" || !matches!(name, "abs" | "min" | "max") {
        return None;
    }
    Some(format!(
        "math.{name} is the frozen i64 public API; the ACE i32 profile has no narrowing adapter (PLAN-945)"
    ))
}

// ---------------------------------------------------------------------------
// PLAN-972（T-02）：装配标准库集（assembled std set）——packages-aggregates-ct
// 装配线的 `std` 冻结身份。与上方 plain/aggregates 线的冻结切片并存：
// 同包名、同模块 id 可以有两条各自冻结的仓内身份（lane 分离，绑定面互不
// 混装）；仓外来源两条线都不认。身份 = 仓库文件内容本身（include_str!）。
// ---------------------------------------------------------------------------

// PLAN-973（T-02）：系统库装配模块（file/path/env/process/time/rand/storage
// + syscommon + 双 OS 平台模块）。同 972 集：纯 Auto、无 provider 候选；
// #in 在公共模块内按装配目标选择平台模块。
const SYS_SYSCOMMON: &str = include_str!("../../../../../stdlib/ace/sys/syscommon.at");
const SYS_SYSPLAT_WIN: &str = include_str!("../../../../../stdlib/ace/sys/sysplat_win.at");
const SYS_SYSPLAT_LNX: &str = include_str!("../../../../../stdlib/ace/sys/sysplat_lnx.at");
const SYS_SYSPLAT_MAC: &str = include_str!("../../../../../stdlib/ace/sys/sysplat_mac.at");
const SYS_PATH: &str = include_str!("../../../../../stdlib/ace/sys/path.at");
const SYS_FILE: &str = include_str!("../../../../../stdlib/ace/sys/file.at");
const SYS_IO: &str = include_str!("../../../../../stdlib/ace/sys/io.at");
const SYS_ENV: &str = include_str!("../../../../../stdlib/ace/sys/env.at");
const SYS_PROCESS: &str = include_str!("../../../../../stdlib/ace/sys/process.at");
/// PLAN-982 (Q-982-2 裁定 B，第一步): the vetted ARGV provider — the narrow
/// `std::process` face (args only; no spawn family, no sysplat pull). Lives
/// OUTSIDE the sys enumeration (`stdlib_sys_files`) so it never rides other
/// sys assemblies; the sys-lane door picks it explicitly. Same frozen
/// identity discipline: the accepted source is this repo file, byte-exact.
const SYS_PROCESS_ARGV: &str = include_str!("../../../../../stdlib/ace/sys-argv/process.at");
const SYS_TIME: &str = include_str!("../../../../../stdlib/ace/sys/time.at");
const SYS_RAND: &str = include_str!("../../../../../stdlib/ace/sys/rand.at");
const SYS_STORAGE: &str = include_str!("../../../../../stdlib/ace/sys/storage.at");
const SYS_ZIP: &str = include_str!("../../../../../stdlib/ace/sys/zip.at");
/// PLAN-1185 T-01: typed metadata, directory cursor, bounded walk/glob, and exclusive temp resources.
const SYS_FS: &str = include_str!("../../../../../stdlib/ace/sys/fs.at");
/// PLAN-1186 T-04: bounded streaming file SHA-256 and IEEE CRC-32 over std.digest.
const SYS_FILEDIGEST: &str = include_str!("../../../../../stdlib/ace/sys/filedigest.at");
/// PLAN-1196 T-02: atomic gzip file compression and bounded decompression over std.gzip.
const SYS_GZIPFILE: &str = include_str!("../../../../../stdlib/ace/sys/gzipfile.at");
/// PLAN-1147 T-03: the byte-buffer module (opaque ledger handles,
/// generation-checked ranges, cursor / endianness / varint, bulk byte
/// lists). Same frozen identity: the accepted source is this repo file.
const SYS_BUFFER: &str = include_str!("../../../../../stdlib/ace/sys/buffer.at");
/// PLAN-1147 T-04: the streaming I/O contract (copy over the platform ports).
/// PLAN-1147 T-09: HTTP/1.x wire parsing over a buffer region.
const SYS_HTTPWIRE: &str = include_str!("../../../../../stdlib/ace/sys/httpwire.at");
/// PLAN-1147 T-09: the GET file transaction over std.httpwire.
const SYS_HTTPFILE: &str = include_str!("../../../../../stdlib/ace/sys/httpfile.at");
/// PLAN-1147 T-09: the legacy-shaped compatibility entries (C-01..C-04).
const SYS_HTTP: &str = include_str!("../../../../../stdlib/ace/sys/http.at");
/// PLAN-1184 T-03: pure-Auto streaming HTTP/1.1 client over std.httpwire.
const SYS_HTTPCLIENT: &str = include_str!("../../../../../stdlib/ace/sys/httpclient.at");
/// PLAN-1195 T-05: minimal HTTP/1.1 server (selectively assembled only on std.httpserver).
const SYS_HTTPSERVER: &str = include_str!("../../../../../stdlib/ace/sys/httpserver.at");
const SYS_BYTESTREAM: &str = include_str!("../../../../../stdlib/ace/sys/bytestream.at");
/// PLAN-1233: Windows/Linux piped-process spawn helpers (outside 64-import sysplat_*).
const SYS_SYSPLAT_WIN_PROC: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_win_proc.at");
const SYS_SYSPLAT_LNX_PROC: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_lnx_proc.at");
const SYS_SYSPLAT_MAC_PROC: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_mac_proc.at");
/// PLAN-1233: TTY inspection & raw-mode control.
const SYS_TTY: &str = include_str!("../../../../../stdlib/ace/sys/tty.at");
/// PLAN-1233: opt-in signal platform shim (CAP_SIGNAL = "platform.signal").
const SYS_SYSPLAT_SIG: &str = include_str!("../../../../../stdlib/ace/sys/sysplat_sig.at");
/// PLAN-1233: opt-in signal module (assembled only when std.signal is named).
const SYS_SIGNAL: &str = include_str!("../../../../../stdlib/ace/sys/signal.at");
/// PLAN-1234: opt-in netpoll platform shim & wrapper (CAP_NET_RECV = "platform.net.recv").
const SYS_SYSPLAT_NETPOLL: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_netpoll.at");
const SYS_NETPOLL: &str = include_str!("../../../../../stdlib/ace/sys/netpoll.at");
/// PLAN-1241: opt-in OS thread, hardware atomic & futex modules (CAP_THREAD / CAP_ATOMIC).
const SYS_SYSPLAT_THREAD: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_thread.at");
const SYS_SYSPLAT_ATOMIC: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_atomic.at");
const SYS_ATOMIC: &str = include_str!("../../../../../stdlib/ace/sys/atomic.at");
const SYS_THREAD: &str = include_str!("../../../../../stdlib/ace/sys/thread.at");
/// PLAN-1242: opt-in UDP, IPC, DNS, socket option & TLS server modules (`platform.net.*`).
const SYS_SYSPLAT_NETX: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_netx.at");
const SYS_UDP: &str = include_str!("../../../../../stdlib/ace/sys/udp.at");
const SYS_IPC: &str = include_str!("../../../../../stdlib/ace/sys/ipc.at");
const SYS_DNS: &str = include_str!("../../../../../stdlib/ace/sys/dns.at");
/// PLAN-1243: opt-in advanced FS & sys.info modules (`platform.file.advanced`, `platform.sys.info`).
const SYS_SYSPLAT_FSX: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_fsx.at");
const SYS_SYSPLAT_INFO: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_info.at");
const SYS_FSX: &str = include_str!("../../../../../stdlib/ace/sys/fsx.at");
const SYS_INFO: &str = include_str!("../../../../../stdlib/ace/sys/info.at");
/// PLAN-1243: opt-in dynamic library module (`platform.dl`).
const SYS_SYSPLAT_DL: &str = include_str!("../../../../../stdlib/ace/sys/sysplat_dl.at");
const SYS_DL: &str = include_str!("../../../../../stdlib/ace/sys/dl.at");
/// PLAN-1301: opt-in SQLite 3 database module (`platform.sqlite`).
const SYS_SYSPLAT_SQLITE: &str =
    include_str!("../../../../../stdlib/ace/sys/sysplat_sqlite.at");
const SYS_SQLITE: &str = include_str!("../../../../../stdlib/ace/sys/sqlite.at");

const ASM_LIST_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/list.at");
const ASM_MATH_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/math.at");
const ASM_TEXT_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/text.at");
const ASM_CHAR_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/char.at");
const ASM_CONV_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/conv.at");
const ASM_HASH_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/hash.at");
const ASM_BYTES_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/bytes.at");
const ASM_MAP_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/map.at");
/// PLAN-1184 T-02: RFC 3986 typed URL parser, resolver, and percent-codec.
const ASM_URL_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/url.at");
/// PLAN-1186 T-02/T-03: shared pure-Auto SHA-256 and IEEE CRC-32.
const ASM_DIGEST_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/digest.at");
/// PLAN-1196 T-02: shared pure-Auto RFC 1952/1951 streaming gzip encoder & bounded decoder.
const ASM_GZIP_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/gzip.at");
/// PLAN-1202 T-02: shared pure-Auto Gregorian calendar, Duration, UTC DateTime, and RFC 3339.
const ASM_DATETIME_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/datetime.at");
/// PLAN-1203 T-02: pinned Unicode 16.0.0 classification, case folding, and NFD/NFC normalization.
const ASM_UNICODE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/unicode.at");
/// PLAN-1204 T-01: incremental streaming JSON tokenizer and exact u64/i64 validator.
const ASM_JSONSTREAM_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/jsonstream.at");
/// PLAN-1204 T-02: incremental streaming RFC 4180 CSV parser.
const ASM_CSVSTREAM_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/csvstream.at");
/// PLAN-1205 T-01: pure-Auto bounded Thompson NFA regex engine over std.unicode.
const ASM_REGEX_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/regex.at");
/// PLAN-1219 T-02: pure-Auto L0 FFI Frame descriptors, bounded C-string path check, and error normalization.
const ASM_FFI_FRAME_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/ffi_frame.at");
/// PLAN-1220 T-02: pure-Auto L0 Storage strategies (Fixed, Arena, Pool, Heap) & unified dispatch.
const ASM_MEMSTORAGE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/memstorage.at");
/// PLAN-1220 T-03: pure-Auto L2 composable byte-stream I/O (Reader, Writer, Seek, Buf, Limit, Tee, copy).
const ASM_STREAMIO_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/streamio.at");
/// PLAN-1220 T-04: pure-Auto L2/L3 digest I/O composition (TeeReader + CRC-32/SHA-256 + BufWriter).
const ASM_DIGEST_IO_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/digest_io.at");
/// PLAN-1228 T-02: pure-Auto L2 storage-bound collections (RingBuf, ByteVec, IntVec, HashMap, HashSet).
const ASM_COLLECTIONS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/collections.at");
/// PLAN-1228 T-03: pure-Auto L2 algorithms (stable merge sort, binary search, lower/upper bound, iter).
const ASM_ALGO_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/algo.at");
/// PLAN-1229 T-03: pure-Auto L3 cryptography (ct_eq, HMAC-SHA256, HKDF-SHA256, ChaCha20-Poly1305 AEAD).
const ASM_CRYPTO_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/crypto.at");
/// PLAN-1230 T-02: pure-Auto L2 structured CancelScope tree & split monotonic Deadline.
const ASM_CANCEL_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/cancel.at");
/// PLAN-1230 T-03: pure-Auto L2 Mutex, writer-preference RwLock, Condvar, and bounded Channel.
const ASM_SYNC_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/sync.at");
/// PLAN-1231 T-02: pure-Auto L3 POSIX/GNU CLI parser & subcommand dispatcher.
const ASM_CLI_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/cli.at");
/// PLAN-1231 T-03: pure-Auto L3 leveled structured logger (logfmt/JSON + BufWriter).
const ASM_LOG_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/log.at");
/// PLAN-1231 T-04: pure-Auto L3 in-memory .env & TOML-lite config parser.
const ASM_CONFIG_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/config.at");
/// PLAN-1232 T-03: pure-Auto L3 streaming decompression & pure-Auto ZIP reader.
const ASM_ARCHIVE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/archive.at");
/// PLAN-1233 T-04: pure-Auto zero-OS ANSI escape sequences & stripping.
const ASM_ANSI_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/ansi.at");
/// PLAN-1234 T-03: pure-Auto zero-OS event reactor & timer wheel.
const ASM_REACTOR_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/reactor.at");
/// PLAN-1234 T-03: pure-Auto zero-OS structured TaskGroup over CancelScope.
const ASM_TASKGROUP_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/taskgroup.at");
/// PLAN-1238 T-02: pure-Auto L2 BinaryHeap, BitSet, BTreeMap, LruCache, and FNV-1a StrMap.
const ASM_COLLECTIONS_EXT_PUBLIC: &str =
    include_str!("../../../../../stdlib/ace/asm/collections_ext.at");
/// PLAN-1238 T-02: pure-Auto L2 sequence pipeline, top-k, sorted set algebra, and KMP/Str sort.
const ASM_ITER_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/iter.at");
/// PLAN-1236 T-02: pure-Auto zero-OS 16/32-bit bitwise, endian, checked/saturating & ULEB128/ZigZag codecs.
const ASM_BITS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/bits.at");
/// PLAN-1236 T-02: pure-Auto zero-OS extended math (rounding, transcendentals, gcd/lcm/isqrt/ipow).
const ASM_MATHX_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/mathx.at");
/// PLAN-1236 T-02: pure-Auto zero-OS formatting, parse_f64/format_f64 & positional templates.
const ASM_FMT_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/fmt.at");
/// PLAN-1236 T-02: pure-Auto zero-OS deterministic PRNG & RFC 9562 UUID v4/v7 codec.
const ASM_PRNG_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/prng.at");
/// PLAN-1237 T-02: pure-Auto zero-OS structured error domains & causal chain store.
const ASM_ERROR_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/error.at");
/// PLAN-1237 T-02: pure-Auto zero-OS test suite, structured diff assertions, bench stats & fuzz gen.
const ASM_TESTING_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/testing.at");
/// PLAN-1242 T-02: pure-Auto zero-OS IPv4/IPv6, SocketAddr & CIDR.
const ASM_NETADDR_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/netaddr.at");
/// PLAN-1242 T-02: pure-Auto zero-OS RFC 6455 WebSocket handshake & framing.
const ASM_WSFRAME_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/wsframe.at");
/// PLAN-1242 T-02: pure-Auto zero-OS HTTP router, query parser & SSE framing.
const ASM_HTTPROUTER_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/httprouter.at");
/// PLAN-1243 T-02: pure-Auto zero-OS timezone, POSIX TZ DST, IANA aliases & strftime/strptime.
const ASM_TZ_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/tz.at");
/// PLAN-1245: pure-Auto zero-OS SHA-512/384, BLAKE3, AES-GCM.
const ASM_CRYPTOX_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/cryptox.at");
/// PLAN-1245: pure-Auto zero-OS BLAKE2b, PBKDF2, Argon2id.
const ASM_KDF_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/kdf.at");
/// PLAN-1245: pure-Auto zero-OS X25519 & Ed25519.
const ASM_ECC_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/ecc.at");
/// PLAN-1245: pure-Auto zero-OS PEM, ASN.1 DER & X.509 v3.
const ASM_X509_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/x509.at");
/// PLAN-1246: pure-Auto zero-OS POSIX USTAR & .tar.gz.
const ASM_TAR_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/tar.at");
/// PLAN-1246: pure-Auto zero-OS ZIP writer (Stored + Deflated).
const ASM_ZIPWRITE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/zipwrite.at");
/// PLAN-1246: pure-Auto zero-OS Base32, Base64URL, CBOR & MessagePack.
const ASM_BINENC_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/binenc.at");
/// PLAN-1246: pure-Auto zero-OS streaming JSON writer.
const ASM_JSONWRITER_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/jsonwriter.at");
/// PLAN-1246: pure-Auto zero-OS database contract & in-memory SQL engine.
const ASM_DB_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/db.at");
/// PLAN-1247: pure-Auto zero-OS standard spec adapters & contract helpers.
const ASM_SPECS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/specs.at");
/// PLAN-1276: pure-Auto zero-OS YAML 1.2 core subset parser/emitter.
const ASM_YAML_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/yaml.at");
/// PLAN-1276: pure-Auto zero-OS streaming XML 1.0 + namespace parser/escaper.
const ASM_XML_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/xml.at");
/// PLAN-1276: pure-Auto zero-OS TOML v1.0 parser/emitter.
const ASM_TOML_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/toml.at");
/// PLAN-1276: pure-Auto zero-OS MIME & multipart/form-data codec.
const ASM_MIME_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/mime.at");
const ASM_BIGINT_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/bigint.at");
const ASM_DECIMAL_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/decimal.at");
const ASM_STATS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/stats.at");
const ASM_LINALG_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/linalg.at");
const ASM_PROTOBUF_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/protobuf.at");
const ASM_HPACK_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/hpack.at");
const ASM_HTTP2_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/http2.at");
const ASM_LZ4_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/lz4.at");
const ASM_ZSTD_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/zstd.at");
const ASM_JWT_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/jwt.at");
const ASM_TOTP_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/totp.at");
const ASM_MCU_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/mcu.at");
const ASM_NOALLOC_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/noalloc.at");
const ASM_CRC_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/crc.at");
const ASM_COBS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/cobs.at");
const ASM_SLIP_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/slip.at");
const ASM_MQTT_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/mqtt.at");
const ASM_MODBUS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/modbus.at");
const ASM_HAL_SPECS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/hal_specs.at");
const ASM_GLOB_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/glob.at");
const ASM_DIFF_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/diff.at");
const ASM_TEMPLATE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/template.at");
const ASM_WCWIDTH_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/wcwidth.at");
const ASM_METRICS_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/metrics.at");
const ASM_TRACE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/trace.at");
const ASM_PGWIRE_PUBLIC: &str = include_str!("../../../../../stdlib/ace/asm/pgwire.at");

/// 装配标准库集的平铺文件闭包（discover/assemble 消费；按名排序由调用方
/// 的 assemble 逻辑负责）。纯 Auto 模块无来源候选（provider 选择面允许
/// 无候选——`std` 模块不接受仓外实现层）。
pub fn stdlib_assembled_files() -> Vec<(String, String)> {
    vec![
        ("list.at".to_string(), ASM_LIST_PUBLIC.to_string()),
        ("math.at".to_string(), ASM_MATH_PUBLIC.to_string()),
        ("text.at".to_string(), ASM_TEXT_PUBLIC.to_string()),
        ("char.at".to_string(), ASM_CHAR_PUBLIC.to_string()),
        ("conv.at".to_string(), ASM_CONV_PUBLIC.to_string()),
        ("hash.at".to_string(), ASM_HASH_PUBLIC.to_string()),
        ("bytes.at".to_string(), ASM_BYTES_PUBLIC.to_string()),
        ("map.at".to_string(), ASM_MAP_PUBLIC.to_string()),
        ("url.at".to_string(), ASM_URL_PUBLIC.to_string()),
        ("digest.at".to_string(), ASM_DIGEST_PUBLIC.to_string()),
        ("gzip.at".to_string(), ASM_GZIP_PUBLIC.to_string()),
        ("datetime.at".to_string(), ASM_DATETIME_PUBLIC.to_string()),
        ("unicode.at".to_string(), ASM_UNICODE_PUBLIC.to_string()),
        ("jsonstream.at".to_string(), ASM_JSONSTREAM_PUBLIC.to_string()),
        ("csvstream.at".to_string(), ASM_CSVSTREAM_PUBLIC.to_string()),
        ("regex.at".to_string(), ASM_REGEX_PUBLIC.to_string()),
        ("ffi_frame.at".to_string(), ASM_FFI_FRAME_PUBLIC.to_string()),
        ("memstorage.at".to_string(), ASM_MEMSTORAGE_PUBLIC.to_string()),
        ("streamio.at".to_string(), ASM_STREAMIO_PUBLIC.to_string()),
        ("digest_io.at".to_string(), ASM_DIGEST_IO_PUBLIC.to_string()),
        ("collections.at".to_string(), ASM_COLLECTIONS_PUBLIC.to_string()),
        ("algo.at".to_string(), ASM_ALGO_PUBLIC.to_string()),
        ("crypto.at".to_string(), ASM_CRYPTO_PUBLIC.to_string()),
        ("cancel.at".to_string(), ASM_CANCEL_PUBLIC.to_string()),
        ("sync.at".to_string(), ASM_SYNC_PUBLIC.to_string()),
        ("cli.at".to_string(), ASM_CLI_PUBLIC.to_string()),
        ("log.at".to_string(), ASM_LOG_PUBLIC.to_string()),
        ("config.at".to_string(), ASM_CONFIG_PUBLIC.to_string()),
        ("archive.at".to_string(), ASM_ARCHIVE_PUBLIC.to_string()),
        ("ansi.at".to_string(), ASM_ANSI_PUBLIC.to_string()),
        ("reactor.at".to_string(), ASM_REACTOR_PUBLIC.to_string()),
        ("taskgroup.at".to_string(), ASM_TASKGROUP_PUBLIC.to_string()),
        ("collections_ext.at".to_string(), ASM_COLLECTIONS_EXT_PUBLIC.to_string()),
        ("iter.at".to_string(), ASM_ITER_PUBLIC.to_string()),
        ("bits.at".to_string(), ASM_BITS_PUBLIC.to_string()),
        ("mathx.at".to_string(), ASM_MATHX_PUBLIC.to_string()),
        ("fmt.at".to_string(), ASM_FMT_PUBLIC.to_string()),
        ("prng.at".to_string(), ASM_PRNG_PUBLIC.to_string()),
        ("error.at".to_string(), ASM_ERROR_PUBLIC.to_string()),
        ("testing.at".to_string(), ASM_TESTING_PUBLIC.to_string()),
        ("netaddr.at".to_string(), ASM_NETADDR_PUBLIC.to_string()),
        ("wsframe.at".to_string(), ASM_WSFRAME_PUBLIC.to_string()),
        ("httprouter.at".to_string(), ASM_HTTPROUTER_PUBLIC.to_string()),
        ("tz.at".to_string(), ASM_TZ_PUBLIC.to_string()),
        ("cryptox.at".to_string(), ASM_CRYPTOX_PUBLIC.to_string()),
        ("kdf.at".to_string(), ASM_KDF_PUBLIC.to_string()),
        ("ecc.at".to_string(), ASM_ECC_PUBLIC.to_string()),
        ("x509.at".to_string(), ASM_X509_PUBLIC.to_string()),
        ("tar.at".to_string(), ASM_TAR_PUBLIC.to_string()),
        ("zipwrite.at".to_string(), ASM_ZIPWRITE_PUBLIC.to_string()),
        ("binenc.at".to_string(), ASM_BINENC_PUBLIC.to_string()),
        ("jsonwriter.at".to_string(), ASM_JSONWRITER_PUBLIC.to_string()),
        ("db.at".to_string(), ASM_DB_PUBLIC.to_string()),
        ("specs.at".to_string(), ASM_SPECS_PUBLIC.to_string()),
        ("yaml.at".to_string(), ASM_YAML_PUBLIC.to_string()),
        ("xml.at".to_string(), ASM_XML_PUBLIC.to_string()),
        ("toml.at".to_string(), ASM_TOML_PUBLIC.to_string()),
        ("mime.at".to_string(), ASM_MIME_PUBLIC.to_string()),
        ("bigint.at".to_string(), ASM_BIGINT_PUBLIC.to_string()),
        ("decimal.at".to_string(), ASM_DECIMAL_PUBLIC.to_string()),
        ("stats.at".to_string(), ASM_STATS_PUBLIC.to_string()),
        ("linalg.at".to_string(), ASM_LINALG_PUBLIC.to_string()),
        ("protobuf.at".to_string(), ASM_PROTOBUF_PUBLIC.to_string()),
        ("hpack.at".to_string(), ASM_HPACK_PUBLIC.to_string()),
        ("http2.at".to_string(), ASM_HTTP2_PUBLIC.to_string()),
        ("lz4.at".to_string(), ASM_LZ4_PUBLIC.to_string()),
        ("zstd.at".to_string(), ASM_ZSTD_PUBLIC.to_string()),
        ("jwt.at".to_string(), ASM_JWT_PUBLIC.to_string()),
        ("totp.at".to_string(), ASM_TOTP_PUBLIC.to_string()),
        ("mcu.at".to_string(), ASM_MCU_PUBLIC.to_string()),
        ("noalloc.at".to_string(), ASM_NOALLOC_PUBLIC.to_string()),
        ("crc.at".to_string(), ASM_CRC_PUBLIC.to_string()),
        ("cobs.at".to_string(), ASM_COBS_PUBLIC.to_string()),
        ("slip.at".to_string(), ASM_SLIP_PUBLIC.to_string()),
        ("mqtt.at".to_string(), ASM_MQTT_PUBLIC.to_string()),
        ("modbus.at".to_string(), ASM_MODBUS_PUBLIC.to_string()),
        ("hal_specs.at".to_string(), ASM_HAL_SPECS_PUBLIC.to_string()),
        ("glob.at".to_string(), ASM_GLOB_PUBLIC.to_string()),
        ("diff.at".to_string(), ASM_DIFF_PUBLIC.to_string()),
        ("template.at".to_string(), ASM_TEMPLATE_PUBLIC.to_string()),
        ("wcwidth.at".to_string(), ASM_WCWIDTH_PUBLIC.to_string()),
        ("metrics.at".to_string(), ASM_METRICS_PUBLIC.to_string()),
        ("trace.at".to_string(), ASM_TRACE_PUBLIC.to_string()),
        ("pgwire.at".to_string(), ASM_PGWIRE_PUBLIC.to_string()),
    ]
}

/// PLAN-973（T-02）：系统库装配集（file/path/env/process/time/rand/storage
/// + syscommon + 双 OS 平台模块）——与 972 纯算法集**分离**的第二个冻结
/// 装配集：系统库的消费者（std 系统入口）显式并入本集；普通 972 集消费
/// 者不受系统模块的平台声明/依赖影响。同 972 纪律：纯 Auto、无 provider
/// 候选、#in 在公共模块内按装配目标选择平台模块；身份 = 仓库文件内容。
pub fn stdlib_sys_files() -> Vec<(String, String)> {
    vec![
        ("syscommon.at".to_string(), SYS_SYSCOMMON.to_string()),
        ("sysplat_win.at".to_string(), SYS_SYSPLAT_WIN.to_string()),
        ("sysplat_lnx.at".to_string(), SYS_SYSPLAT_LNX.to_string()),
        ("sysplat_mac.at".to_string(), SYS_SYSPLAT_MAC.to_string()),
        ("path.at".to_string(), SYS_PATH.to_string()),
        ("file.at".to_string(), SYS_FILE.to_string()),
        ("io.at".to_string(), SYS_IO.to_string()),
        ("env.at".to_string(), SYS_ENV.to_string()),
        ("process.at".to_string(), SYS_PROCESS.to_string()),
        ("time.at".to_string(), SYS_TIME.to_string()),
        ("rand.at".to_string(), SYS_RAND.to_string()),
        ("storage.at".to_string(), SYS_STORAGE.to_string()),
        ("zip.at".to_string(), SYS_ZIP.to_string()),
        ("fs.at".to_string(), SYS_FS.to_string()),
        ("filedigest.at".to_string(), SYS_FILEDIGEST.to_string()),
        ("gzipfile.at".to_string(), SYS_GZIPFILE.to_string()),
        ("buffer.at".to_string(), SYS_BUFFER.to_string()),
        ("bytestream.at".to_string(), SYS_BYTESTREAM.to_string()),
        ("sysplat_win_proc.at".to_string(), SYS_SYSPLAT_WIN_PROC.to_string()),
        ("sysplat_lnx_proc.at".to_string(), SYS_SYSPLAT_LNX_PROC.to_string()),
        ("sysplat_mac_proc.at".to_string(), SYS_SYSPLAT_MAC_PROC.to_string()),
        ("tty.at".to_string(), SYS_TTY.to_string()),
    ]
}

/// The network-facing sys modules (PLAN-1147 T-09) are assembled only for
/// consumers that name them: every platform call in an assembled package is
/// authorized up front, so a file-only sys program must not inherit
/// `platform.net.*` host imports from modules it never uses.
pub fn stdlib_http_files() -> Vec<(String, String)> {
    vec![
        ("httpwire.at".to_string(), SYS_HTTPWIRE.to_string()),
        ("httpfile.at".to_string(), SYS_HTTPFILE.to_string()),
        ("httpclient.at".to_string(), SYS_HTTPCLIENT.to_string()),
        ("httpserver.at".to_string(), SYS_HTTPSERVER.to_string()),
        ("http.at".to_string(), SYS_HTTP.to_string()),
    ]
}

/// Signal modules (PLAN-1233) are assembled only for consumers that name
/// `std.signal` so other `std.sys` programs do not inherit `platform.signal`.
pub fn stdlib_signal_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_sig.at".to_string(), SYS_SYSPLAT_SIG.to_string()),
        ("signal.at".to_string(), SYS_SIGNAL.to_string()),
    ]
}

/// Netpoll modules (PLAN-1234) are assembled only for consumers that name
/// `std.netpoll` so non-network `std.sys` programs never inherit `platform.net.recv`.
pub fn stdlib_netpoll_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_netpoll.at".to_string(), SYS_SYSPLAT_NETPOLL.to_string()),
        ("netpoll.at".to_string(), SYS_NETPOLL.to_string()),
    ]
}

/// Thread & atomic modules (PLAN-1241) are assembled only for consumers that name
/// `std.thread` or `std.atomic` so ordinary/bare-metal programs never inherit
/// `platform.thread` or `platform.atomic`.
pub fn stdlib_thread_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_thread.at".to_string(), SYS_SYSPLAT_THREAD.to_string()),
        ("sysplat_atomic.at".to_string(), SYS_SYSPLAT_ATOMIC.to_string()),
        ("atomic.at".to_string(), SYS_ATOMIC.to_string()),
        ("thread.at".to_string(), SYS_THREAD.to_string()),
    ]
}

/// Extended network modules (PLAN-1242) are assembled only for consumers that name
/// `std.udp`, `std.ipc`, `std.dns`, or `std.sysplat_netx` so ordinary/bare-metal
/// programs never inherit `platform.net.*` or `MAX_PLATFORM_IMPORTS` pressure.
pub fn stdlib_netx_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_netx.at".to_string(), SYS_SYSPLAT_NETX.to_string()),
        ("udp.at".to_string(), SYS_UDP.to_string()),
        ("ipc.at".to_string(), SYS_IPC.to_string()),
        ("dns.at".to_string(), SYS_DNS.to_string()),
    ]
}

/// Advanced filesystem & host info modules (PLAN-1243) are assembled only when
/// `std.fsx`, `std.info`, or `std.sysplat_sysx` is named.
pub fn stdlib_sysx_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_fsx.at".to_string(), SYS_SYSPLAT_FSX.to_string()),
        ("sysplat_info.at".to_string(), SYS_SYSPLAT_INFO.to_string()),
        ("fsx.at".to_string(), SYS_FSX.to_string()),
        ("info.at".to_string(), SYS_INFO.to_string()),
    ]
}

/// Dynamic library modules (PLAN-1243) are assembled only when `std.dl` or
/// `std.sysplat_dl` is named so `platform.dl` never leaks into other consumers.
pub fn stdlib_dl_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_dl.at".to_string(), SYS_SYSPLAT_DL.to_string()),
        ("dl.at".to_string(), SYS_DL.to_string()),
    ]
}

/// SQLite 3 database modules (PLAN-1301) are assembled only when `std.sqlite`
/// or `std.sysplat_sqlite` is named so `platform.sqlite` never leaks into other consumers.
pub fn stdlib_sqlite_files() -> Vec<(String, String)> {
    vec![
        ("sysplat_sqlite.at".to_string(), SYS_SYSPLAT_SQLITE.to_string()),
        ("sqlite.at".to_string(), SYS_SQLITE.to_string()),
    ]
}

/// 系统库装配集的 `std` 身份保留（与 972 集同一防遮蔽纪律）。
/// PLAN-982 (Q-982-2 裁定 B): `process` 有两个冻结仓内面——公共全集
/// (`sys/process.at`) 与 argv 窄面（`sys-argv/process.at`，sys 脚本车道
/// 显式选用）；两者都是仓库文件逐字节身份。
pub fn is_frozen_std_sys_module(id: &str, version: &str, source: &str) -> bool {
    version == STDLIB_VERSION
        && (matches!(id, "syscommon" if source == SYS_SYSCOMMON)
            || matches!(id, "sysplat_win" if source == SYS_SYSPLAT_WIN)
            || matches!(id, "sysplat_lnx" if source == SYS_SYSPLAT_LNX)
            || matches!(id, "sysplat_mac" if source == SYS_SYSPLAT_MAC)
            || matches!(id, "path" if source == SYS_PATH)
            || matches!(id, "file" if source == SYS_FILE)
            || matches!(id, "io" if source == SYS_IO)
            || matches!(id, "env" if source == SYS_ENV)
            || matches!(id, "process" if source == SYS_PROCESS || source == SYS_PROCESS_ARGV)
            || matches!(id, "time" if source == SYS_TIME)
            || matches!(id, "rand" if source == SYS_RAND)
            || matches!(id, "storage" if source == SYS_STORAGE)
            || matches!(id, "zip" if source == SYS_ZIP)
            || matches!(id, "fs" if source == SYS_FS)
            || matches!(id, "filedigest" if source == SYS_FILEDIGEST)
            || matches!(id, "gzipfile" if source == SYS_GZIPFILE)
            || matches!(id, "buffer" if source == SYS_BUFFER)
            || matches!(id, "bytestream" if source == SYS_BYTESTREAM)
            || matches!(id, "sysplat_win_proc" if source == SYS_SYSPLAT_WIN_PROC)
            || matches!(id, "sysplat_lnx_proc" if source == SYS_SYSPLAT_LNX_PROC)
            || matches!(id, "sysplat_mac_proc" if source == SYS_SYSPLAT_MAC_PROC)
            || matches!(id, "tty" if source == SYS_TTY)
            || matches!(id, "sysplat_sig" if source == SYS_SYSPLAT_SIG)
            || matches!(id, "signal" if source == SYS_SIGNAL)
            || matches!(id, "sysplat_netpoll" if source == SYS_SYSPLAT_NETPOLL)
            || matches!(id, "netpoll" if source == SYS_NETPOLL)
            || matches!(id, "sysplat_thread" if source == SYS_SYSPLAT_THREAD)
            || matches!(id, "sysplat_atomic" if source == SYS_SYSPLAT_ATOMIC)
            || matches!(id, "atomic" if source == SYS_ATOMIC)
            || matches!(id, "thread" if source == SYS_THREAD)
            || matches!(id, "sysplat_netx" if source == SYS_SYSPLAT_NETX)
            || matches!(id, "udp" if source == SYS_UDP)
            || matches!(id, "ipc" if source == SYS_IPC)
            || matches!(id, "dns" if source == SYS_DNS)
            || matches!(id, "sysplat_fsx" if source == SYS_SYSPLAT_FSX)
            || matches!(id, "sysplat_info" if source == SYS_SYSPLAT_INFO)
            || matches!(id, "fsx" if source == SYS_FSX)
            || matches!(id, "info" if source == SYS_INFO)
            || matches!(id, "sysplat_dl" if source == SYS_SYSPLAT_DL)
            || matches!(id, "dl" if source == SYS_DL)
            || matches!(id, "sysplat_sqlite" if source == SYS_SYSPLAT_SQLITE)
            || matches!(id, "sqlite" if source == SYS_SQLITE)
            || matches!(id, "httpwire" if source == SYS_HTTPWIRE)
            || matches!(id, "httpfile" if source == SYS_HTTPFILE)
            || matches!(id, "httpclient" if source == SYS_HTTPCLIENT)
            || matches!(id, "httpserver" if source == SYS_HTTPSERVER)
            || matches!(id, "http" if source == SYS_HTTP))
}

/// PLAN-982 (Q-982-2 裁定 B): the narrow argv provider's frozen source (the
/// sys-lane door assembles it under the `process` module id).
pub fn stdlib_sys_argv_process_source() -> &'static str {
    SYS_PROCESS_ARGV
}

/// PLAN-972（T-02）：装配线 `std` 身份保留。模块 id/版本/公共源（以及实现
/// 层 kind+源，若有）必须与本仓装配标准库集逐字节一致；任何仓外/漂移输入
/// 在绑定前拒绝（与 plain 冻结切片同一防遮蔽纪律）。
pub fn is_frozen_std_assembled_module(
    id: &str,
    version: &str,
    source: &str,
    layer: Option<(&super::provider_sources::ProviderKind, &str)>,
) -> bool {
    if version != STDLIB_VERSION {
        return false;
    }
    // 现集全部为纯 Auto 模块：不接受任何实现层（候选文件存在于仓内集时
    // 在此按 kind+源核对；当前无候选）。
    if layer.is_some() {
        return false;
    }
    matches!(id, "list" if source == ASM_LIST_PUBLIC)
        || matches!(id, "math" if source == ASM_MATH_PUBLIC)
        || matches!(id, "text" if source == ASM_TEXT_PUBLIC)
        || matches!(id, "char" if source == ASM_CHAR_PUBLIC)
        || matches!(id, "conv" if source == ASM_CONV_PUBLIC)
        || matches!(id, "hash" if source == ASM_HASH_PUBLIC)
        || matches!(id, "bytes" if source == ASM_BYTES_PUBLIC)
        || matches!(id, "map" if source == ASM_MAP_PUBLIC)
        || matches!(id, "url" if source == ASM_URL_PUBLIC)
        || matches!(id, "digest" if source == ASM_DIGEST_PUBLIC)
        || matches!(id, "gzip" if source == ASM_GZIP_PUBLIC)
        || matches!(id, "datetime" if source == ASM_DATETIME_PUBLIC)
        || matches!(id, "unicode" if source == ASM_UNICODE_PUBLIC)
        || matches!(id, "jsonstream" if source == ASM_JSONSTREAM_PUBLIC)
        || matches!(id, "csvstream" if source == ASM_CSVSTREAM_PUBLIC)
        || matches!(id, "regex" if source == ASM_REGEX_PUBLIC)
        || matches!(id, "ffi_frame" if source == ASM_FFI_FRAME_PUBLIC)
        || matches!(id, "memstorage" if source == ASM_MEMSTORAGE_PUBLIC)
        || matches!(id, "streamio" if source == ASM_STREAMIO_PUBLIC)
        || matches!(id, "digest_io" if source == ASM_DIGEST_IO_PUBLIC)
        || matches!(id, "collections" if source == ASM_COLLECTIONS_PUBLIC)
        || matches!(id, "algo" if source == ASM_ALGO_PUBLIC)
        || matches!(id, "crypto" if source == ASM_CRYPTO_PUBLIC)
        || matches!(id, "cancel" if source == ASM_CANCEL_PUBLIC)
        || matches!(id, "sync" if source == ASM_SYNC_PUBLIC)
        || matches!(id, "cli" if source == ASM_CLI_PUBLIC)
        || matches!(id, "log" if source == ASM_LOG_PUBLIC)
        || matches!(id, "config" if source == ASM_CONFIG_PUBLIC)
        || matches!(id, "archive" if source == ASM_ARCHIVE_PUBLIC)
        || matches!(id, "ansi" if source == ASM_ANSI_PUBLIC)
        || matches!(id, "reactor" if source == ASM_REACTOR_PUBLIC)
        || matches!(id, "taskgroup" if source == ASM_TASKGROUP_PUBLIC)
        || matches!(id, "collections_ext" if source == ASM_COLLECTIONS_EXT_PUBLIC)
        || matches!(id, "iter" if source == ASM_ITER_PUBLIC)
        || matches!(id, "bits" if source == ASM_BITS_PUBLIC)
        || matches!(id, "mathx" if source == ASM_MATHX_PUBLIC)
        || matches!(id, "fmt" if source == ASM_FMT_PUBLIC)
        || matches!(id, "prng" if source == ASM_PRNG_PUBLIC)
        || matches!(id, "error" if source == ASM_ERROR_PUBLIC)
        || matches!(id, "testing" if source == ASM_TESTING_PUBLIC)
        || matches!(id, "netaddr" if source == ASM_NETADDR_PUBLIC)
        || matches!(id, "wsframe" if source == ASM_WSFRAME_PUBLIC)
        || matches!(id, "httprouter" if source == ASM_HTTPROUTER_PUBLIC)
        || matches!(id, "tz" if source == ASM_TZ_PUBLIC)
        || matches!(id, "cryptox" if source == ASM_CRYPTOX_PUBLIC)
        || matches!(id, "kdf" if source == ASM_KDF_PUBLIC)
        || matches!(id, "ecc" if source == ASM_ECC_PUBLIC)
        || matches!(id, "x509" if source == ASM_X509_PUBLIC)
        || matches!(id, "tar" if source == ASM_TAR_PUBLIC)
        || matches!(id, "zipwrite" if source == ASM_ZIPWRITE_PUBLIC)
        || matches!(id, "binenc" if source == ASM_BINENC_PUBLIC)
        || matches!(id, "jsonwriter" if source == ASM_JSONWRITER_PUBLIC)
        || matches!(id, "db" if source == ASM_DB_PUBLIC)
        || matches!(id, "specs" if source == ASM_SPECS_PUBLIC)
        || matches!(id, "yaml" if source == ASM_YAML_PUBLIC)
        || matches!(id, "xml" if source == ASM_XML_PUBLIC)
        || matches!(id, "toml" if source == ASM_TOML_PUBLIC)
        || matches!(id, "mime" if source == ASM_MIME_PUBLIC)
        || matches!(id, "bigint" if source == ASM_BIGINT_PUBLIC)
        || matches!(id, "decimal" if source == ASM_DECIMAL_PUBLIC)
        || matches!(id, "stats" if source == ASM_STATS_PUBLIC)
        || matches!(id, "linalg" if source == ASM_LINALG_PUBLIC)
        || matches!(id, "protobuf" if source == ASM_PROTOBUF_PUBLIC)
        || matches!(id, "hpack" if source == ASM_HPACK_PUBLIC)
        || matches!(id, "http2" if source == ASM_HTTP2_PUBLIC)
        || matches!(id, "lz4" if source == ASM_LZ4_PUBLIC)
        || matches!(id, "zstd" if source == ASM_ZSTD_PUBLIC)
        || matches!(id, "jwt" if source == ASM_JWT_PUBLIC)
        || matches!(id, "totp" if source == ASM_TOTP_PUBLIC)
        || matches!(id, "mcu" if source == ASM_MCU_PUBLIC)
        || matches!(id, "noalloc" if source == ASM_NOALLOC_PUBLIC)
        || matches!(id, "crc" if source == ASM_CRC_PUBLIC)
        || matches!(id, "cobs" if source == ASM_COBS_PUBLIC)
        || matches!(id, "slip" if source == ASM_SLIP_PUBLIC)
        || matches!(id, "mqtt" if source == ASM_MQTT_PUBLIC)
        || matches!(id, "modbus" if source == ASM_MODBUS_PUBLIC)
        || matches!(id, "hal_specs" if source == ASM_HAL_SPECS_PUBLIC)
        || matches!(id, "glob" if source == ASM_GLOB_PUBLIC)
        || matches!(id, "diff" if source == ASM_DIFF_PUBLIC)
        || matches!(id, "template" if source == ASM_TEMPLATE_PUBLIC)
        || matches!(id, "wcwidth" if source == ASM_WCWIDTH_PUBLIC)
        || matches!(id, "metrics" if source == ASM_METRICS_PUBLIC)
        || matches!(id, "trace" if source == ASM_TRACE_PUBLIC)
        || matches!(id, "pgwire" if source == ASM_PGWIRE_PUBLIC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_inputs_match_repo_files_and_identity_is_stable() {
        let inputs = stdlib_inputs();
        assert_eq!(inputs.len(), 2);
        let agg = stdlib_aggregates_inputs();
        assert_eq!(agg.len(), 1);
        assert_eq!(agg[0].id, "list");
        assert!(agg.iter().all(|input| is_frozen_std_module(
            &input.id,
            &input.version,
            &input.source
        )));
        for input in &inputs {
            assert_eq!(input.package, "std");
            assert_eq!(input.version, "1.0.0");
            assert!(is_frozen_std_module(
                &input.id,
                &input.version,
                &input.source
            ));
        }
        // a tampered std module is never the frozen identity
        assert!(!is_frozen_std_module(
            "math",
            "1.0.0",
            "pub fn square(x int) int { return x * x + 1 }"
        ));
        assert!(!is_frozen_std_module(
            "list",
            "1.0.0",
            "pub fn sum(xs List<int>) int { return 1 }"
        ));
        assert!(!is_frozen_std_module("text", "9.9.9", TEXT_SOURCE));
    }

    #[test]
    fn unwired_reason_names_exactly_the_i64_family() {
        for name in ["abs", "min", "max"] {
            let reason = unwired_reason("std::math", name).unwrap();
            assert!(reason.contains("i64"), "{reason}");
            assert!(reason.contains(name), "{reason}");
        }
        // everything else — typos, other modules, delivered symbols — is not
        // the named-unwired family and keeps the generic rejection path.
        assert!(unwired_reason("std::math", "square").is_none());
        assert!(unwired_reason("std::text", "min").is_none());
        assert!(unwired_reason("app::math", "min").is_none());
    }

    #[test]
    fn auto_json_and_csv_inputs_match_frozen_sources() {
        let json = auto_json_input();
        let csv = auto_csv_input();
        assert!(is_frozen_auto_std_module(&json));
        assert!(is_frozen_auto_std_module(&csv));
        assert!(!is_frozen_auto_std_module(&age_json_input()));

        let mut tampered_json = json;
        tampered_json
            .source
            .push_str("\npub fn extra() int { return 0 }\n");
        assert!(!is_frozen_auto_std_module(&tampered_json));

        let mut tampered_csv = csv;
        tampered_csv.version = "2.0.0".into();
        assert!(!is_frozen_auto_std_module(&tampered_csv));
    }

    #[test]
    fn auto_json_and_csv_parse_cleanly_in_packages_and_single_file_profiles() {
        let budget = crate::source::cst::FrontBudget::WORK_OWNED_64MIB;
        if let Err(ds) = crate::source::cst::parse_packages_front_auto(auto_json_source(), budget) {
            let d = &ds[0];
            let s = d.span.start.saturating_sub(60);
            let e = (d.span.end + 60).min(auto_json_source().len());
            panic!(
                "packages auto_json parse failed: {ds:?}\naround span: {:?}",
                &auto_json_source()[s..e]
            );
        }
        crate::source::cst::parse_packages_front_auto(auto_csv_source(), budget)
            .unwrap_or_else(|ds| panic!("packages auto_csv parse failed: {ds:?}"));

        let mut single_json = String::new();
        for line in auto_json_source().lines() {
            single_json.push_str(line.strip_prefix("pub ").unwrap_or(line));
            single_json.push('\n');
        }
        if let Err(d) = crate::source::parser::parse_program_with(
            &single_json,
            crate::source::SourceProfile::Auto,
        ) {
            let s = d.span.start.saturating_sub(60);
            let e = (d.span.end + 60).min(single_json.len());
            panic!(
                "single auto_json failed: {d:?}\naround span: {:?}",
                &single_json[s..e]
            );
        }
    }
}
