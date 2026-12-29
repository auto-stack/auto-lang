# ACE 标准库全量 API 参考（自动生成）

> 由 `scripts/gen_ace_stdlib_api_docs.py` 从 `stdlib/ace/{asm,sys,avc}/*.at` 确定性生成；
> `python scripts/gen_ace_stdlib_api_docs.py --check` 强制校验零漂移（PLAN-1235）。
> 统计：共 **175** 个模块文件、**2418** 个公开导出函数/原型。


## 1. L0/L2/L3 纯 Auto 装配模块（`stdlib/ace/asm/`，零 OS 依赖）

### `std.algo` (`stdlib/ace/asm/algo.at`)

> ACE assembled stdlib L2 Pure-Auto Algorithms module (PLAN-1228): Iterative bottom-up stable merge sort, binary search (exact, lower_bound,

```auto
pub fn ALGO_OK() int
pub fn ALGO_ERR_INVALID_ARG() int
pub fn ALGO_ERR_OUT_OF_BOUNDS() int
pub fn is_sorted_i32(xs List<int>) bool
pub fn sort_i32_range_stable(xs List<int>, off int, n int) int
pub fn sort_i32_stable(xs List<int>) int
pub fn sort_pairs_by_key_stable(keys List<int>, vals List<int>) int
pub fn lower_bound_i32(xs List<int>, target int) int
pub fn upper_bound_i32(xs List<int>, target int) int
pub fn binary_search_i32(xs List<int>, target int) int
pub fn reverse_i32(xs List<int>, off int, n int) int
pub fn dedup_sorted_i32(xs List<int>) int
pub fn iter_new(n int) List<int>
pub fn iter_has_next(it List<int>) bool
pub fn iter_next(it List<int>) int
pub fn iter_reset(it List<int>) int
```

### `std.ansi` (`stdlib/ace/asm/ansi.at`)

> ACE assembled library — pure Auto ANSI escape sequences (PLAN-1233). Zero OS / sys.* dependencies; safe on bare-metal, AV, AC, and A2R.

```auto
pub fn ANSI_RED() int
pub fn ANSI_GREEN() int
pub fn ANSI_YELLOW() int
pub fn ANSI_BLUE() int
pub fn ANSI_MAGENTA() int
pub fn ANSI_CYAN() int
pub fn ansi_reset() Str
pub fn ansi_fg(code int, text Str) Str
pub fn ansi_bold(text Str) Str
pub fn ansi_dim(text Str) Str
pub fn ansi_strip(text Str) Str
pub fn ansi_visible_len(text Str) int
```

### `std.archive` (`stdlib/ace/asm/archive.at`)

> ACE assembled stdlib L3 streaming decompression & pure-Auto ZIP reader (PLAN-1232 T-03): - Composable std.streamio (BufReader/BufWriter) Gzip decompression pipeline

```auto
pub fn ZIP_OK() int
pub fn ZIP_ERR_CORRUPT() int
pub fn ZIP_ERR_OVER_LIMIT() int
pub fn ZIP_ERR_CRC_MISMATCH() int
pub fn ZIP_ERR_UNSUPPORTED() int
pub fn ZIP_ERR_UNSAFE_PATH() int
pub fn ZIP_ERR_NOT_FOUND() int
pub fn ZIP_ERR_INVALID_ARG() int
pub fn ZIP_METHOD_STORED() int
pub fn ZIP_METHOD_DEFLATED() int
pub fn ZIP_MAX_ENTRIES() int
pub fn ZIP_MAX_ARCHIVE_BYTES() int
pub fn gzip_stream_copy(br List<int>, r List<int>, src_store List<int>, rbuf List<int>, bw List<int>, w List<int>, dst_store List<int>, wbuf List<int>, max_bytes int) int
pub fn gzip_decompress_storage(src_store List<int>, dst_store List<int>, max_bytes int) int
pub fn zip_reader_open_bytes(raw List<int>) List<int>
pub fn zip_reader_open_storage(src_store List<int>) List<int>
pub fn zip_reader_ok(zr List<int>) bool
pub fn zip_reader_err(zr List<int>) int
pub fn zip_reader_entry_count(zr List<int>) int
pub fn zip_reader_entry_name(zr List<int>, idx int) Str
pub fn zip_reader_entry_method(zr List<int>, idx int) int
pub fn zip_reader_entry_comp_size(zr List<int>, idx int) int
pub fn zip_reader_entry_uncomp_size(zr List<int>, idx int) int
pub fn zip_reader_find_entry(zr List<int>, name Str) int
pub fn zip_reader_read_entry_bytes(zr List<int>, raw List<int>, idx int, max_bytes int, out List<int>) int
pub fn zip_reader_extract_to_writer(zr List<int>, src_store List<int>, idx int, bw List<int>, w List<int>, dst_store List<int>, wbuf List<int>, max_bytes int) int
```

### `std.bigint` (`stdlib/ace/asm/bigint.at`)

> ACE assembled stdlib L3 module: std.bigint (PLAN-1278, Wave 9-B). Arbitrary-precision signed integers using base-10000 little-endian limbs (`[0]=sign`, `[1..]=limbs`).

```auto
pub fn BI_OK() int
pub fn BI_ERR_SYNTAX() int
pub fn BI_ERR_DIV_ZERO() int
pub fn BI_ERR_NEG_EXP() int
pub fn bi_zero() List<int>
pub fn bi_from_int(v int) List<int>
pub fn bi_is_zero(a List<int>) bool
pub fn bi_cmp(a List<int>, b List<int>) int
pub fn bi_neg(a List<int>) List<int>
pub fn bi_add(a List<int>, b List<int>) List<int>
pub fn bi_sub(a List<int>, b List<int>) List<int>
pub fn bi_mul(a List<int>, b List<int>) List<int>
pub fn bi_divmod(a List<int>, b List<int>, out_q List<int>, out_r List<int>) int
pub fn bi_mod(a List<int>, m List<int>, out_r List<int>) int
pub fn bi_pow(base List<int>, exp int) List<int>
pub fn bi_mod_pow(base List<int>, exp List<int>, modulus List<int>, out List<int>) int
pub fn bi_gcd(a List<int>, b List<int>) List<int>
pub fn bi_from_str(s Str, out List<int>) int
pub fn bi_to_str(a List<int>) Str
```

### `std.binenc` (`stdlib/ace/asm/binenc.at`)

> ACE assembled stdlib L3 Pure-Auto Binary Encodings (PLAN-1246): - Base32 (RFC 4648) & Base64URL (RFC 4648 §5)

```auto
pub fn BINENC_OK() int
pub fn BINENC_ERR_INVALID() int
pub fn BINENC_ERR_TRUNCATED() int
pub fn BINENC_ERR_TYPE() int
pub fn base32_encode(data List<int>) Str
pub fn base32_decode(s Str, out List<int>) int
pub fn base64url_encode(data List<int>, padded bool) Str
pub fn base64url_decode(s Str, out List<int>) int
pub fn cbor_enc_uint(out List<int>, v int) int
pub fn cbor_enc_int(out List<int>, v int) int
pub fn cbor_enc_bool(out List<int>, v bool) int
pub fn cbor_enc_null(out List<int>) int
pub fn cbor_enc_bytes(out List<int>, bs List<int>) int
pub fn cbor_enc_str(out List<int>, s Str) int
pub fn cbor_enc_array_hdr(out List<int>, len int) int
pub fn cbor_enc_map_hdr(out List<int>, len int) int
pub fn cbor_dec_peek(buf List<int>, pos int, out_info List<int>) int
pub fn cbor_dec_int(buf List<int>, pos int, out_val List<int>) int
pub fn cbor_dec_str(buf List<int>, pos int, out_next List<int>) Str
pub fn cbor_dec_bytes(buf List<int>, pos int, out_bytes List<int>, out_next List<int>) int
pub fn msgpack_enc_nil(out List<int>) int
pub fn msgpack_enc_bool(out List<int>, v bool) int
pub fn msgpack_enc_int(out List<int>, v int) int
pub fn msgpack_enc_str(out List<int>, s Str) int
pub fn msgpack_enc_bin(out List<int>, bs List<int>) int
pub fn msgpack_enc_array_hdr(out List<int>, len int) int
pub fn msgpack_enc_map_hdr(out List<int>, len int) int
pub fn msgpack_dec_int(buf List<int>, pos int, out_val List<int>) int
pub fn msgpack_dec_str(buf List<int>, pos int, out_next List<int>) Str
pub fn msgpack_dec_bin(buf List<int>, pos int, out_bytes List<int>, out_next List<int>) int
pub fn msgpack_dec_hdr(buf List<int>, pos int, out_info List<int>) int
```

### `std.bits` (`stdlib/ace/asm/bits.at`)

> ACE assembled stdlib L0 Bits, Endian & Checked Arithmetic module (PLAN-1236): Pure Auto, zero OS imports, 16-bit & 32-bit (hi16, lo16) bitwise operations,

```auto
pub fn BITS_OK() int
pub fn BITS_ERR_INVALID_ARG() int
pub fn BITS_ERR_OUT_OF_BOUNDS() int
pub fn BITS_ERR_OVERFLOW() int
pub fn bit_and16(a int, b int) int
pub fn bit_or16(a int, b int) int
pub fn bit_xor16(a int, b int) int
pub fn bit_not16(a int) int
pub fn shl16(a int, n int) int
pub fn shr16(a int, n int) int
pub fn popcount16(a int) int
pub fn popcount_u32(hi16 int, lo16 int) int
pub fn clz16(a int) int
pub fn clz_u32(hi16 int, lo16 int) int
pub fn ctz16(a int) int
pub fn ctz_u32(hi16 int, lo16 int) int
pub fn rotl_u32_hi(hi16 int, lo16 int, n int) int
pub fn rotl_u32_lo(hi16 int, lo16 int, n int) int
pub fn rotr_u32_hi(hi16 int, lo16 int, n int) int
pub fn rotr_u32_lo(hi16 int, lo16 int, n int) int
pub fn checked_add_i32(a int, b int) ?int
pub fn checked_sub_i32(a int, b int) ?int
pub fn checked_mul_i32(a int, b int) ?int
pub fn saturating_add_i32(a int, b int) int
pub fn saturating_sub_i32(a int, b int) int
pub fn clamp_i32(v int, lo int, hi int) int
pub fn read_u16_le(buf List<int>, off int) int
pub fn read_u16_be(buf List<int>, off int) int
pub fn write_u16_le(out List<int>, v int) int
pub fn write_u16_be(out List<int>, v int) int
pub fn read_u32_le_pair(buf List<int>, off int, out_pair List<int>) int
pub fn read_u32_be_pair(buf List<int>, off int, out_pair List<int>) int
pub fn write_u32_le(out List<int>, hi16 int, lo16 int) int
pub fn write_u32_be(out List<int>, hi16 int, lo16 int) int
pub fn encode_uleb128(v int, out List<int>) int
pub fn decode_uleb128(buf List<int>, off int, out_pair List<int>) int
pub fn zigzag_encode_i32(n int) int
pub fn zigzag_decode_i32(z int) int
```

### `std.builder` (`stdlib/ace/asm/builder.at`)

> PLAN-1131 T-03: the ordinary-face StringBuilder legacy compat graft — a pure Auto record over the frozen collections List<Str> and the `+`

_（无公开导出函数）_

### `std.bytes` (`stdlib/ace/asm/bytes.at`)

> ACE assembled stdlib bytes module (PLAN-972 T-02): the S-03 byte-access surface as pure Auto single-source algorithms over the scalar-indexed

```auto
pub fn byte_at(s Str, i int) ?int
pub fn utf8_len(p int) int
pub fn byte_of(p int, k int) int
pub fn byte_hash(s Str) i64
pub fn to_hex(s Str) Str
pub fn to_base64(s Str) Str
pub fn decode_utf8(bytes List<int>) ?Str
pub fn decode_hex(s Str) ?List<int>
pub fn decode_base64(s Str) ?List<int>
pub fn decode_hex_str(s Str) ?Str
pub fn decode_base64_str(s Str) ?Str
```

### `std.cancel` (`stdlib/ace/asm/cancel.at`)

> ACE assembled stdlib L2 Pure-Auto Structured Cancellation & Deadline module (PLAN-1230): Split monotonic (lo, hi) deadline arithmetic (lo in 0..999_999_999 ms, hi >= 0,

```auto
pub fn CANCEL_OK() int
pub fn CANCEL_ERR_INVALID_ARG() int
pub fn CANCEL_ERR_CLOSED() int
pub fn CANCEL_ERR_DEADLINE_EXCEEDED() int
pub fn CANCEL_ERR_CANCELLED() int
pub fn DEADLINE_NONE() int
pub fn DEADLINE_BASE_LO() int
pub fn deadline_has(dl_lo int, dl_hi int) bool
pub fn deadline_cmp(a_lo int, a_hi int, b_lo int, b_hi int) int
pub fn deadline_from_offset(now_lo int, now_hi int, delta_ms int, out_dl List<int>) int
pub fn deadline_min(a_lo int, a_hi int, b_lo int, b_hi int, out_dl List<int>) int
pub fn deadline_expired(dl_lo int, dl_hi int, now_lo int, now_hi int) bool
pub fn deadline_remaining_ms(dl_lo int, dl_hi int, now_lo int, now_hi int) int
pub fn scope_tree_new() List<int>
pub fn scope_root(t List<int>, dl_lo int, dl_hi int) int
pub fn scope_child(t List<int>, parent_id int, dl_lo int, dl_hi int) int
pub fn scope_cancel(t List<int>, scope_id int, reason int) int
pub fn scope_is_cancelled(t List<int>, scope_id int) bool
pub fn scope_reason(t List<int>, scope_id int) int
pub fn scope_deadline_lo(t List<int>, scope_id int) int
pub fn scope_deadline_hi(t List<int>, scope_id int) int
pub fn scope_check(t List<int>, scope_id int, now_lo int, now_hi int) int
pub fn scope_close(t List<int>, scope_id int) int
pub fn async_scope_enter(parent_handle int, state int, reason int, remaining_ms int) int
pub fn async_scope_exit(handle int) int
pub fn async_scope_cancel(handle int, reason int) int
pub fn async_scope_last_status() int
pub fn scope_enter_async(t List<int>, scope_id int, now_lo int, now_hi int, parent_handle int) int
```

### `std.char` (`stdlib/ace/asm/char.at`)

> ACE assembled stdlib char module (PLAN-972 T-02): the S-02 char predicate family as pure Auto algorithms over codepoints. ASCII-subset boundaries

```auto
pub fn is_digit(c char) bool
pub fn is_alpha_ascii(c char) bool
pub fn is_alphanum_ascii(c char) bool
pub fn is_ident_ascii(c char) bool
pub fn is_whitespace(c char) bool
pub fn to_upper_ascii(p int) int
pub fn to_lower_ascii(p int) int
```

### `std.cli` (`stdlib/ace/asm/cli.at`)

> ACE assembled stdlib L3 CLI parser module (PLAN-1231 T-02): Pure-Auto POSIX/GNU argument & subcommand parser.

```auto
pub fn CLI_OK() int
pub fn CLI_ERR_INVALID_ARG() int
pub fn CLI_ERR_UNKNOWN_FLAG() int
pub fn CLI_ERR_MISSING_VALUE() int
pub fn CLI_ERR_DUPLICATE_OPT() int
pub fn cli_spec_new(prog_name Str) List<int>
pub fn cli_spec_add_flag(sp List<int>, short_cp int, long_name Str, help Str) int
pub fn cli_spec_add_opt(sp List<int>, short_cp int, long_name Str, default_val Str, help Str) int
pub fn cli_spec_add_subcmd(sp List<int>, name Str, help Str) int
pub fn cli_usage(sp List<int>) Str
pub fn cli_argv_new() List<int>
pub fn cli_argv_push(argv_buf List<int>, arg Str) int
pub fn cli_parse_buf(sp List<int>, argv_buf List<int>) List<int>
pub fn cli_parse(sp List<int>, argv List<Str>) List<int>
pub fn cli_ok(res List<int>) bool
pub fn cli_err_code(res List<int>) int
pub fn cli_err_msg(res List<int>) Str
pub fn cli_subcmd(res List<int>) Str
pub fn cli_flag_count(res List<int>, long_name Str) int
pub fn cli_has_flag(res List<int>, long_name Str) bool
pub fn cli_get_opt(res List<int>, long_name Str) Str
pub fn cli_pos_count(res List<int>) int
pub fn cli_pos_get(res List<int>, idx int) Str
```

### `std.cobs` (`stdlib/ace/asm/cobs.at`)

> ACE assembled stdlib L0 module: std.cobs (PLAN-1281, Wave 10-B). Consistent Overhead Byte Stuffing (COBS) encoder/decoder and 0x00-delimited

```auto
pub fn COBS_OK() int
pub fn COBS_ERR_INVALID() int
pub fn COBS_ERR_TRUNCATED() int
pub fn cobs_encode(src List<int>, out List<int>) int
pub fn cobs_decode(src List<int>, out List<int>) int
pub fn cobs_encode_framed(src List<int>, out List<int>) int
pub fn cobs_decode_framed(src List<int>, out List<int>) int
```

### `std.collections` (`stdlib/ace/asm/collections.at`)

> ACE assembled stdlib L2 Storage-bound Collections module (PLAN-1228): Pure-Auto RingBuf, ByteVec, IntVec, open-addressing HashMap, and HashSet

```auto
pub fn COLL_ERR_EMPTY() int
pub fn COLL_ERR_NOT_FOUND() int
pub fn ring_new(cap int, use_heap bool, max_cap int) List<int>
pub fn ring_cap(rb List<int>) int
pub fn ring_len(rb List<int>) int
pub fn ring_is_empty(rb List<int>) bool
pub fn ring_is_full(rb List<int>) bool
pub fn ring_clear(rb List<int>) int
pub fn ring_push_back(rb List<int>, val int) int
pub fn ring_push_front(rb List<int>, val int) int
pub fn ring_pop_front(rb List<int>, out_val List<int>) int
pub fn ring_pop_back(rb List<int>, out_val List<int>) int
pub fn ring_peek_front(rb List<int>, out_val List<int>) int
pub fn bvec_new_fixed(cap int) List<int>
pub fn bvec_new_heap(init_cap int, max_cap int) List<int>
pub fn bvec_len(bv List<int>) int
pub fn bvec_cap(bv List<int>) int
pub fn bvec_push(bv List<int>, b int) int
pub fn bvec_get(bv List<int>, idx int) int
pub fn bvec_clear(bv List<int>) int
pub fn bvec_append_slice(bv List<int>, src List<int>, off int, n int) int
pub fn ivec_new(cap int, use_heap bool, max_cap int) List<int>
pub fn ivec_cap(iv List<int>) int
pub fn ivec_len(iv List<int>) int
pub fn ivec_reserve(iv List<int>, needed int) int
pub fn ivec_push(iv List<int>, val int) int
pub fn ivec_pop(iv List<int>, out_val List<int>) int
pub fn ivec_get(iv List<int>, idx int, out_val List<int>) int
pub fn ivec_set(iv List<int>, idx int, val int) int
pub fn ivec_truncate(iv List<int>, new_len int) int
pub fn ivec_clear(iv List<int>) int
pub fn hmap_new(init_cap int, max_cap int, use_heap bool) List<int>
pub fn hmap_cap(m List<int>) int
pub fn hmap_len(m List<int>) int
pub fn hmap_rehash(m List<int>, new_cap int) int
pub fn hmap_put(m List<int>, key int, val int) int
pub fn hmap_get(m List<int>, key int, out_val List<int>) int
pub fn hmap_has(m List<int>, key int) bool
pub fn hmap_remove(m List<int>, key int) bool
pub fn hmap_clear(m List<int>) int
pub fn hset_new(init_cap int, max_cap int, use_heap bool) List<int>
pub fn hset_insert(s List<int>, key int) int
pub fn hset_contains(s List<int>, key int) bool
pub fn hset_remove(s List<int>, key int) bool
pub fn hset_len(s List<int>) int
pub fn hset_cap(s List<int>) int
pub fn hset_clear(s List<int>) int
```

### `std.collections_ext` (`stdlib/ace/asm/collections_ext.at`)

> ACE assembled stdlib L2 Ordered & Extended Collections module (PLAN-1238): Pure-Auto BinaryHeap (min/max), BitSet, BTreeMap (sorted int->int),

```auto
pub fn CEXT_OK() int
pub fn CEXT_ERR_INVALID_ARG() int
pub fn CEXT_ERR_OUT_OF_BOUNDS() int
pub fn CEXT_ERR_WRONG_KIND() int
pub fn CEXT_ERR_EMPTY() int
pub fn CEXT_ERR_NOT_FOUND() int
pub fn heap_new_min() List<int>
pub fn heap_new_max() List<int>
pub fn heap_len(h List<int>) int
pub fn heap_is_empty(h List<int>) bool
pub fn heap_clear(h List<int>) int
pub fn heap_push_kv(h List<int>, key int, val int) int
pub fn heap_push(h List<int>, key int) int
pub fn heap_peek(h List<int>, out_key List<int>) int
pub fn heap_peek_kv(h List<int>, out_kv List<int>) int
pub fn heap_pop_kv(h List<int>, out_kv List<int>) int
pub fn heap_pop(h List<int>, out_key List<int>) int
pub fn bitset_new(nbits int) List<int>
pub fn bitset_nbits(bs List<int>) int
pub fn bitset_set(bs List<int>, idx int) int
pub fn bitset_clear(bs List<int>, idx int) int
pub fn bitset_toggle(bs List<int>, idx int) int
pub fn bitset_test(bs List<int>, idx int) bool
pub fn bitset_count(bs List<int>) int
pub fn bitset_clear_all(bs List<int>) int
pub fn bitset_next_set(bs List<int>, after int) int
pub fn bitset_first_set(bs List<int>) int
pub fn bitset_union(a List<int>, b List<int>) List<int>
pub fn bitset_intersect(a List<int>, b List<int>) List<int>
pub fn bitset_diff(a List<int>, b List<int>) List<int>
pub fn bitset_xor(a List<int>, b List<int>) List<int>
pub fn btree_new() List<int>
pub fn btree_len(m List<int>) int
pub fn btree_is_empty(m List<int>) bool
pub fn btree_clear(m List<int>) int
pub fn btree_put(m List<int>, key int, val int) int
pub fn btree_get(m List<int>, key int, out_val List<int>) int
pub fn btree_has(m List<int>, key int) bool
pub fn btree_remove(m List<int>, key int) bool
pub fn btree_min_key(m List<int>, out_kv List<int>) int
pub fn btree_max_key(m List<int>, out_kv List<int>) int
pub fn btree_floor(m List<int>, key int, out_kv List<int>) int
pub fn btree_ceil(m List<int>, key int, out_kv List<int>) int
pub fn btree_range(m List<int>, lo int, hi int, out_keys List<int>, out_vals List<int>) int
pub fn lru_new(cap int) List<int>
pub fn lru_cap(c List<int>) int
pub fn lru_len(c List<int>) int
pub fn lru_clear(c List<int>) int
pub fn lru_put(c List<int>, key int, val int) int
pub fn lru_get(c List<int>, key int, out_val List<int>) int
pub fn lru_peek(c List<int>, key int, out_val List<int>) int
pub fn lru_has(c List<int>, key int) bool
pub fn lru_remove(c List<int>, key int) bool
pub fn lru_mru_key(c List<int>, out_key List<int>) int
pub fn lru_lru_key(c List<int>, out_key List<int>) int
pub fn fnv1a_hash_str(s Str) int
pub fn strmap_new(init_cap int) List<int>
pub fn strmap_len(m List<int>) int
pub fn strmap_cap(m List<int>) int
pub fn strmap_clear(m List<int>) int
pub fn strmap_put_int(m List<int>, key Str, val int) int
pub fn strmap_put_str(m List<int>, key Str, val Str) int
pub fn strmap_get_int(m List<int>, key Str, out_val List<int>) int
pub fn strmap_get_str(m List<int>, key Str, out_val List<Str>) int
pub fn strmap_has(m List<int>, key Str) bool
pub fn strmap_remove(m List<int>, key Str) bool
pub fn strmap_keys(m List<int>, out_keys List<Str>) int
```

### `std.config` (`stdlib/ace/asm/config.at`)

> ACE assembled stdlib L3 configuration parser module (PLAN-1231 T-04): Pure-Auto in-memory .env and TOML-lite parsers with 1-based line diagnostics

```auto
pub fn CFG_OK() int
pub fn CFG_ERR_SYNTAX() int
pub fn CFG_ERR_UNTERMINATED_QUOTE() int
pub fn CFG_ERR_INVALID_SECTION() int
pub fn CFG_ERR_INVALID_VALUE() int
pub fn CFG_ERR_INVALID_KEY() int
pub fn dotenv_parse(src Str) List<int>
pub fn toml_parse(src Str) List<int>
pub fn cfg_ok(c List<int>) bool
pub fn cfg_err_code(c List<int>) int
pub fn cfg_err_line(c List<int>) int
pub fn cfg_key_count(c List<int>) int
pub fn cfg_has(c List<int>, key Str) bool
pub fn cfg_get_str(c List<int>, key Str, def Str) Str
pub fn cfg_get_int(c List<int>, key Str, def int) int
pub fn cfg_get_bool(c List<int>, key Str, def bool) bool
pub fn cfg_array_len(c List<int>, key Str) int
pub fn cfg_array_get_str(c List<int>, key Str, idx int) Str
pub fn cfg_array_get_int(c List<int>, key Str, idx int) int
```

### `std.conv` (`stdlib/ace/asm/conv.at`)

> ACE assembled stdlib conv module (PLAN-972 T-02): the S-05 parse/format family as pure Auto algorithms (scalar-indexed, codepoint arithmetic;

```auto
pub fn to_int(s Str) ?int
pub fn is_uint(s Str) bool
pub fn from_uint(n int) Str
pub fn from_int(n int) Str
pub fn parse_u64(s Str) ?u64
pub fn from_u64(n u64) Str
```

### `std.crc` (`stdlib/ace/asm/crc.at`)

> ACE assembled stdlib L0 module: std.crc (PLAN-1281, Wave 10-B). Pure-Auto zero-import CRC-8/SMBUS, CRC-8/MAXIM, CRC-16/CCITT-FALSE,

```auto
pub fn CRC_OK() int
pub fn crc8_smbus(data List<int>) int
pub fn crc8_maxim(data List<int>) int
pub fn crc16_ccitt_false(data List<int>) int
pub fn crc16_modbus(data List<int>) int
pub fn crc32c_castagnoli(data List<int>) i64
pub fn crc32_ieee(data List<int>) i64
```

### `std.crypto` (`stdlib/ace/asm/crypto.at`)

> ACE assembled stdlib L3 Pure-Auto Cryptography module (PLAN-1229): Constant-time byte comparison, HMAC-SHA256 (RFC 2104 / RFC 4231),

```auto
pub fn CRYPTO_OK() int
pub fn CRYPTO_ERR_INVALID_ARG() int
pub fn CRYPTO_ERR_OUT_OF_BOUNDS() int
pub fn CRYPTO_ERR_AUTH_FAILED() int
pub fn CRYPTO_ERR_OUTPUT_TOO_LONG() int
pub fn crypto_bytes_to_hex(bs List<int>) Str
pub fn ct_eq_range(a List<int>, a_off int, b List<int>, b_off int, n int) bool
pub fn ct_eq_bytes(a List<int>, b List<int>) bool
pub fn hmac_sha256_bytes(key List<int>, msg List<int>) List<int>
pub fn hmac_sha256_hex(key List<int>, msg List<int>) Str
pub fn hmac_sha256_verify(key List<int>, msg List<int>, expected List<int>) bool
pub fn hkdf_sha256_extract(salt List<int>, ikm List<int>) List<int>
pub fn hkdf_sha256_expand(prk List<int>, info List<int>, okm_len int) List<int>
pub fn hkdf_sha256(salt List<int>, ikm List<int>, info List<int>, okm_len int) List<int>
pub fn chacha20_block(key32 List<int>, nonce12 List<int>, counter int, out64 List<int>) int
pub fn chacha20_xor(key32 List<int>, nonce12 List<int>, counter int, input List<int>, out List<int>) int
pub fn poly1305_mac(key32 List<int>, msg List<int>, out_tag16 List<int>) int
pub fn aead_chacha20_poly1305_seal(key32 List<int>, nonce12 List<int>, aad List<int>, plaintext List<int>, out_ct List<int>, out_tag16 List<int>) int
pub fn aead_chacha20_poly1305_open(key32 List<int>, nonce12 List<int>, aad List<int>, ciphertext List<int>, tag16 List<int>, out_pt List<int>) int
```

### `std.cryptox` (`stdlib/ace/asm/cryptox.at`)

> ACE assembled stdlib L3 Pure-Auto Advanced Cryptography module (PLAN-1245): - SHA-512 / SHA-384 / HMAC-SHA512 (FIPS 180-4 / RFC 2104)

```auto
pub fn CRYPTOX_OK() int
pub fn CRYPTOX_ERR_INVALID_ARG() int
pub fn CRYPTOX_ERR_AUTH_FAILED() int
pub fn cryptox_bytes_to_hex(bs List<int>) Str
pub fn sha512_bytes(data List<int>, out List<int>) int
pub fn sha512_hex(data List<int>) Str
pub fn sha384_bytes(data List<int>, out List<int>) int
pub fn sha384_hex(data List<int>) Str
pub fn hmac_sha512_bytes(key List<int>, msg List<int>, out List<int>) int
pub fn hmac_sha512_hex(key List<int>, msg List<int>) Str
pub fn blake3_hash(data List<int>, out List<int>) int
pub fn blake3_hex(data List<int>) Str
pub fn blake3_keyed_hash(key32 List<int>, data List<int>, out List<int>) int
pub fn blake3_derive_key(context List<int>, key_material List<int>, out List<int>) int
pub fn aes_gcm_seal(key List<int>, nonce12 List<int>, aad List<int>, pt List<int>, out_ct List<int>, out_tag16 List<int>) int
pub fn aes_gcm_open(key List<int>, nonce12 List<int>, aad List<int>, ct List<int>, tag16 List<int>, out_pt List<int>) int
```

### `std.csvstream` (`stdlib/ace/asm/csvstream.at`)

> ACE assembled stdlib streaming RFC 4180 CSV parser (PLAN-1204): Single-source pure-Auto incremental CSV row lexer over scalar codepoint buffer,

```auto
pub fn csv_stream_new_state(delim_cp int) List<int>
pub fn csv_stream_feed(buf List<int>, st List<int>, chunk Str) int
pub fn csv_stream_finish(st List<int>) int
pub fn csv_stream_next_row(buf List<int>, st List<int>, out_fields List<Str>) int
```

### `std.datetime` (`stdlib/ace/asm/datetime.at`)

> ACE assembled stdlib datetime module (PLAN-1202): Single-source pure-Auto Gregorian calendar, Duration, UTC DateTime, and

```auto
pub fn is_leap_year(year int) bool
pub fn days_in_month(year int, month int) int
pub fn is_valid_date(year int, month int, day int) bool
pub fn days_from_civil(year int, month int, day int) int
pub fn civil_from_days(z int, out List<int>) int
pub fn weekday_from_days(z int) int
pub fn day_of_year(year int, month int, day int) int
pub fn duration_from_ms(ms int) List<int>
pub fn duration_from_secs(secs int) List<int>
pub fn duration_from_hms_ms(hours int, mins int, secs int, ms int) List<int>
pub fn duration_days(d List<int>) int
pub fn duration_ms_of_day(d List<int>) int
pub fn duration_add(a List<int>, b List<int>) List<int>
pub fn duration_sub(a List<int>, b List<int>) List<int>
pub fn duration_cmp(a List<int>, b List<int>) int
pub fn duration_total_secs(d List<int>) int
pub fn duration_format_iso(d List<int>) Str
pub fn datetime_is_valid(y int, m int, d int, hh int, mm int, ss int, ms int) bool
pub fn datetime_to_epoch_parts(dt List<int>, out List<int>) int
pub fn datetime_from_epoch_parts(days int, ms_of_day int, out List<int>) int
pub fn datetime_add_duration(dt List<int>, dur List<int>, out List<int>) int
pub fn datetime_diff(a List<int>, b List<int>, out List<int>) int
pub fn datetime_cmp(a List<int>, b List<int>) int
pub fn rfc3339_format_utc(dt List<int>) Str
pub fn rfc3339_parse_utc(s Str, out List<int>) int
```

### `std.db` (`stdlib/ace/asm/db.at`)

> ACE assembled stdlib L3 Pure-Auto Database Contract & In-Memory SQL Subset (PLAN-1246). Provides standard error/value/parameter contract, wire encoding, and zero-OS

```auto
pub fn DB_OK() int
pub fn DB_ERR_SYNTAX() int
pub fn DB_ERR_NOT_FOUND() int
pub fn DB_ERR_CONSTRAINT() int
pub fn DB_ERR_TYPE() int
pub fn DB_ERR_TX() int
pub fn DB_ERR_INVALID_ARG() int
pub fn DB_VAL_NULL() int
pub fn DB_VAL_INT() int
pub fn DB_VAL_STR() int
pub fn DB_VAL_BOOL() int
pub fn db_params_new() List<int>
pub fn db_params_count(p List<int>) int
pub fn db_params_push_null(p List<int>) int
pub fn db_params_push_int(p List<int>, v int) int
pub fn db_params_push_bool(p List<int>, v bool) int
pub fn db_params_push_str(p List<int>, s Str) int
pub fn db_encode_params(p List<int>, out List<int>) int
pub fn db_decode_row(wire List<int>, out_row List<int>) int
pub fn db_open_mem() List<int>
pub fn db_close(db List<int>) int
pub fn db_last_err(db List<int>) int
pub fn db_begin(db List<int>) int
pub fn db_commit(db List<int>) int
pub fn db_rollback(db List<int>) int
pub fn db_exec(db List<int>, sql_str Str, params List<int>) int
pub fn db_query(db List<int>, sql_str Str, params List<int>, out_rows List<int>) int
pub fn db_row_count(rows List<int>) int
pub fn db_row_col_count(rows List<int>, row_idx int) int
pub fn db_row_is_null(rows List<int>, row_idx int, col_idx int) bool
pub fn db_row_get_int(rows List<int>, row_idx int, col_idx int) int
pub fn db_row_get_bool(rows List<int>, row_idx int, col_idx int) bool
pub fn db_row_get_str(rows List<int>, row_idx int, col_idx int) Str
```

### `std.decimal` (`stdlib/ace/asm/decimal.at`)

> ACE assembled stdlib L3 module: std.decimal (PLAN-1278, Wave 9-B). Exact arbitrary-precision decimal arithmetic (`[0]=scale`, `[1]=sign`, `[2..]=base-10000 limbs`).

```auto
pub fn DEC_OK() int
pub fn DEC_ERR_SYNTAX() int
pub fn DEC_ERR_DIV_ZERO() int
pub fn DEC_ROUND_HALF_UP() int
pub fn DEC_ROUND_HALF_EVEN() int
pub fn DEC_ROUND_DOWN() int
pub fn DEC_ROUND_UP() int
pub fn DEC_ROUND_FLOOR() int
pub fn DEC_ROUND_CEILING() int
pub fn dec_from_int(v int) List<int>
pub fn dec_scale(d List<int>) int
pub fn dec_from_str(s Str, out List<int>) int
pub fn dec_normalize(d List<int>) List<int>
pub fn dec_to_str(d List<int>) Str
pub fn dec_cmp(a List<int>, b List<int>) int
pub fn dec_add(a List<int>, b List<int>) List<int>
pub fn dec_sub(a List<int>, b List<int>) List<int>
pub fn dec_mul(a List<int>, b List<int>) List<int>
pub fn dec_round(d List<int>, new_scale int, mode int) List<int>
pub fn dec_div(a List<int>, b List<int>, scale int, mode int, out List<int>) int
```

### `std.diff` (`stdlib/ace/asm/diff.at`)

> std.diff — Pure Auto LCS line diff & unified patch formatter (PLAN-1283 Wave 11-A)

```auto
pub fn DIFF_EQ() int
pub fn DIFF_DEL() int
pub fn DIFF_INS() int
pub fn diff_lines(a_text Str, b_text Str) List<int>
pub fn diff_eq_count(ops List<int>) int
pub fn diff_del_count(ops List<int>) int
pub fn diff_ins_count(ops List<int>) int
pub fn diff_unified(a_name Str, b_name Str, a_text Str, b_text Str) Str
```

### `std.digest` (`stdlib/ace/asm/digest.at`)

> ACE assembled stdlib digest module (PLAN-1186): Single-source pure-Auto FIPS 180-4 SHA-256 and IEEE CRC-32 (`0xEDB88320`)

```auto
pub fn sha256_new() List<int>
pub fn sha256_update_range(st List<int>, data List<int>, off int, len int) int
pub fn sha256_update(st List<int>, data List<int>) int
pub fn sha256_update_str(st List<int>, s Str) int
pub fn sha256_finalize_bytes(st List<int>) List<int>
pub fn sha256_finalize_hex(st List<int>) Str
pub fn sha256_bytes(bs List<int>) List<int>
pub fn sha256_hex_bytes(bs List<int>) Str
pub fn sha256_hex(data Str) Str
pub fn sha256_bytes_str(data Str) List<int>
pub fn crc32_new() List<int>
pub fn crc32_update_range(st List<int>, data List<int>, off int, len int) int
pub fn crc32_update(st List<int>, data List<int>) int
pub fn crc32_update_str(st List<int>, s Str) int
pub fn crc32_finalize_hex(st List<int>) Str
pub fn crc32_finalize_hi(st List<int>) int
pub fn crc32_peek_lo(st List<int>) int
pub fn crc32_hex_bytes(bs List<int>) Str
pub fn crc32_hex(data Str) Str
pub fn crc32_verify(bs List<int>, want_hi int, want_lo int) bool
pub fn crc32_writer_write(st List<int>, data List<int>, off int, len int) int
pub fn sha256_writer_write(st List<int>, data List<int>, off int, len int) int
```

### `std.digest_io` (`stdlib/ace/asm/digest_io.at`)

> ACE assembled stdlib digest I/O composition module (PLAN-1220 T-04): Composes std.streamio (LimitReader, BufWriter) with std.digest (CRC-32, SHA-256)

```auto
pub fn tee_crc32_read(lr List<int>, r List<int>, src_store List<int>, crc_st List<int>, out List<int>, max_n int) int
pub fn tee_sha256_read(lr List<int>, r List<int>, src_store List<int>, sha_st List<int>, out List<int>, max_n int) int
pub fn pipeline_limit_tee_crc32_bufwrite(r List<int>, src_store List<int>, limit int, crc_st List<int>, bw List<int>, w List<int>, dst_store List<int>, bw_buf List<int>, chunk_size int) int
pub fn pipeline_limit_tee_sha256_bufwrite(r List<int>, src_store List<int>, limit int, sha_st List<int>, bw List<int>, w List<int>, dst_store List<int>, bw_buf List<int>, chunk_size int) int
```

### `std.ecc` (`stdlib/ace/asm/ecc.at`)

> ACE assembled stdlib L3 Pure-Auto Elliptic Curve Cryptography module (PLAN-1245): - X25519 ECDH (RFC 7748)

```auto
pub fn ECC_OK() int
pub fn ECC_ERR_INVALID_ARG() int
pub fn ECC_ERR_VERIFY_FAILED() int
pub fn ECC_ERR_ALL_ZERO() int
pub fn x25519_scalarmult(scalar32 List<int>, u_coord32 List<int>, out32 List<int>) int
pub fn x25519_public_key(scalar32 List<int>, out32 List<int>) int
pub fn ed25519_public_key(seed32 List<int>, out_pk32 List<int>) int
pub fn ed25519_sign_with_pk(seed32 List<int>, pk32 List<int>, msg List<int>, out_sig64 List<int>) int
pub fn ed25519_sign(seed32 List<int>, msg List<int>, out_sig64 List<int>) int
pub fn ed25519_verify(pk32 List<int>, msg List<int>, sig64 List<int>) int
```

### `std.error` (`stdlib/ace/asm/error.at`)

> ACE assembled stdlib L0/L2 Structured Error & Causal Chain module (PLAN-1237): Pure Auto, zero OS imports. Stores error nodes in a flat List<int> arena:

```auto
pub fn ERR_KIND_OK() int
pub fn ERR_KIND_INVALID_ARG() int
pub fn ERR_KIND_NOT_FOUND() int
pub fn ERR_KIND_OUT_OF_BOUNDS() int
pub fn ERR_KIND_TIMEOUT() int
pub fn ERR_KIND_CANCELLED() int
pub fn ERR_KIND_IO() int
pub fn ERR_KIND_AUTH() int
pub fn ERR_KIND_OVERFLOW() int
pub fn ERR_KIND_STATE() int
pub fn ERR_KIND_PROTOCOL() int
pub fn ERR_KIND_INTERNAL() int
pub fn err_chain_new() List<int>
pub fn err_root(st List<int>, kind int, code int, domain Str, msg Str) int
pub fn err_wrap(st List<int>, cause_id int, kind int, code int, domain Str, msg Str) int
pub fn err_count(st List<int>) int
pub fn err_kind(st List<int>, id int) int
pub fn err_code(st List<int>, id int) int
pub fn err_cause(st List<int>, id int) int
pub fn err_domain(st List<int>, id int) Str
pub fn err_msg(st List<int>, id int) Str
pub fn err_depth(st List<int>, id int) int
pub fn err_is_kind(st List<int>, id int, kind int) bool
pub fn err_is_code(st List<int>, id int, code int) bool
pub fn err_format_chain(st List<int>, id int) Str
```

### `std.ffi_frame` (`stdlib/ace/asm/ffi_frame.at`)

> ACE assembled stdlib FFI Frame module (PLAN-1219 T-01/T-02): L0 pure-Auto FFI boundary primitives: borrowed/mutable view descriptors,

```auto
pub fn FFI_OK() int
pub fn FFI_ERR_NULL_PTR() int
pub fn FFI_ERR_EOF() int
pub fn FFI_ERR_INVALID_LEN() int
pub fn FFI_ERR_OUT_OF_BOUNDS() int
pub fn FFI_ERR_STALE_HANDLE() int
pub fn FFI_ERR_NUL_IN_PATH() int
pub fn FFI_ERR_IO() int
pub fn FFI_ERR_PATH_TOO_LONG() int
pub fn FFI_ERR_TIMEOUT() int
pub fn FFI_ERR_UNSET() int
pub fn FFI_MAX_CSTR_BYTES() int
pub fn cview_new(ptr_id int, len int, cap int) CView
pub fn cview_validate(v CView) int
pub fn cview_is_empty(v CView) bool
pub fn cview_subslice(v CView, sub_off int, sub_len int) CView
pub fn cmutview_new(ptr_id int, cap int, writable bool) CMutView
pub fn cmutview_validate(v CMutView) int
pub fn cmutview_check_write(v CMutView, written int) int
pub fn cmutview_advance(v CMutView, written int) CMutView
pub fn cresult_ok(v int) CResult
pub fn cresult_err(code int) CResult
pub fn cresult_is_ok(r CResult) bool
pub fn cresult_unwrap_or(r CResult, fallback int) int
pub fn handle_new(id int, generation int, kind int) OpaqueHandle
pub fn handle_is_live(h OpaqueHandle) bool
pub fn handle_check(h OpaqueHandle, expected_gen int, expected_kind int) int
pub fn handle_close_status(h OpaqueHandle, expected_gen int) CResult
pub fn handle_mark_closed(h OpaqueHandle) OpaqueHandle
pub fn ffi_check_cstr_path(path Str, max_bytes int) int
pub fn ffi_normalize_posix_errno(errno_val int) int
pub fn ffi_normalize_win32_error(err int) int
```

### `std.fmt` (`stdlib/ace/asm/fmt.at`)

> ACE assembled stdlib L0 Formatting & Float Text Conversion module (PLAN-1236): Pure Auto, zero OS imports: format_f64, parse_f64, hex/binary formatting,

```auto
pub fn format_hex_u16(v int, upper bool) Str
pub fn format_hex_u32(hi16 int, lo16 int, upper bool) Str
pub fn format_bin_u16(v int, width int) Str
pub fn pad_left(s Str, width int, pad Str) Str
pub fn pad_right(s Str, width int, pad Str) Str
pub fn format_f64(x double, prec int) Str
pub fn parse_f64(s Str) ?double
pub fn format_template3(tpl Str, a0 Str, a1 Str, a2 Str) Str
pub fn format_template1(tpl Str, a0 Str) Str
pub fn format_template2(tpl Str, a0 Str, a1 Str) Str
```

### `std.glob` (`stdlib/ace/asm/glob.at`)

> std.glob — Pure Auto glob pattern matcher (PLAN-1283 Wave 11-A) Supports `*`, `?`, `**` (path segments), `[abc]`, `[a-z]`, `[!a-z]` / `[^a-z]`.

```auto
pub fn glob_match(pattern Str, text Str) bool
pub fn glob_match_path(pattern Str, path Str) bool
pub fn glob_filter_lines(pattern Str, paths_nl Str) Str
```

### `std.gzip` (`stdlib/ace/asm/gzip.at`)

> ACE assembled stdlib gzip module (PLAN-1196): Single-source pure-Auto RFC 1952 (gzip) + RFC 1951 (DEFLATE) streaming

```auto
pub fn gzip_writer_new() List<int>
pub fn gzip_writer_write_range(w List<int>, data List<int>, off int, len int) int
pub fn gzip_writer_write(w List<int>, data List<int>) int
pub fn gzip_writer_finish(w List<int>, out List<int>) int
pub fn gzip_compress_bytes(data List<int>, out List<int>) int
pub fn gzip_decompress_bytes(raw List<int>, max_bytes int, out List<int>) int
pub fn deflate_decompress_bytes(raw List<int>, max_bytes int, out List<int>) int
pub fn gzip_reader_new(max_bytes int) List<int>
pub fn gzip_reader_feed(r List<int>, chunk List<int>, off int, len int) int
pub fn gzip_reader_finish(r List<int>) int
pub fn gzip_reader_read(r List<int>, out List<int>, max_n int) int
pub fn gzip_reader_eof(r List<int>) bool
pub fn gzip_reader_total_out(r List<int>) int
```

### `std.hal_specs` (`stdlib/ace/asm/hal_specs.at`)

> ACE assembled stdlib L0 module: std.hal_specs (PLAN-1281, Wave 10-B). Pure-Auto HAL contracts and virtual loopback adapters for embedded peripherals:

```auto
pub fn HAL_SPEC_VERSION() int
pub fn HAL_OK() int
pub fn HAL_ERR_PIN() int
pub fn HAL_ERR_MODE() int
pub fn HAL_ERR_FULL() int
pub fn HAL_ERR_EMPTY() int
pub fn HAL_ERR_NACK() int
pub fn HAL_ERR_INVALID() int
pub fn HAL_GPIO_INPUT() int
pub fn HAL_GPIO_OUTPUT() int
pub fn HAL_GPIO_PULLUP() int
pub fn gpio_new(pin int, mode int) List<int>
pub fn gpio_set_mode(g List<int>, mode int) int
pub fn gpio_write(g List<int>, high bool) int
pub fn gpio_read(g List<int>) int
pub fn gpio_toggle(g List<int>) int
pub fn uart_new(baud int, cap int) List<int>
pub fn uart_baud(u List<int>) int
pub fn uart_tx_push(u List<int>, b int) int
pub fn uart_loopback_step(u List<int>) int
pub fn uart_rx_pop(u List<int>, out_byte List<int>) int
pub fn spi_new(hz int, mode int) List<int>
pub fn spi_set_cs(s List<int>, active bool) int
pub fn spi_transfer_loopback(s List<int>, tx List<int>, rx List<int>) int
pub fn i2c_bus_new() List<int>
pub fn i2c_register_dev(b List<int>, addr int) int
pub fn i2c_write_reg(b List<int>, addr int, reg int, val int) int
pub fn i2c_read_reg(b List<int>, addr int, reg int, out_val List<int>) int
pub fn pwm_new(freq_hz int) List<int>
pub fn pwm_set_duty(p List<int>, duty_permille int) int
pub fn pwm_duty_permille(p List<int>) int
pub fn pwm_enable(p List<int>, on bool) int
pub fn pwm_is_enabled(p List<int>) bool
pub fn timer_new(period_us int) List<int>
pub fn timer_tick(t List<int>, delta_us int) bool
pub fn timer_elapsed(t List<int>) int
pub fn timer_reset(t List<int>) int
```

### `std.hash` (`stdlib/ace/asm/hash.at`)

> ACE assembled stdlib hash module (PLAN-972 T-02): the S-06 default hash over the codepoint domain (scalar units — consistent with scalar_len /

```auto
pub fn codepoint_hash(s Str) i64
```

### `std.hpack` (`stdlib/ace/asm/hpack.at`)

> ACE assembled stdlib L3 module: std.hpack (PLAN-1279, Wave 9-C). RFC 7541 HPACK header compression: prefix-integer encode/decode, static table lookup,

```auto
pub fn HPACK_OK() int
pub fn HPACK_ERR_SYNTAX() int
pub fn HPACK_ERR_INDEX() int
pub fn HPACK_ERR_TRUNCATED() int
pub fn hpack_tbl_add(tbl List<int>, name_s Str, val_s Str) int
pub fn hpack_tbl_count(tbl List<int>) int
pub fn hpack_tbl_name(tbl List<int>, idx int) Str
pub fn hpack_tbl_val(tbl List<int>, idx int) Str
pub fn hpack_enc_int(out List<int>, prefix_bits int, first_mask int, value int) int
pub fn hpack_dec_int(buf List<int>, pos int, prefix_bits int, out_val List<int>, out_next List<int>) int
pub fn hpack_static_name(idx int) Str
pub fn hpack_static_val(idx int) Str
pub fn hpack_encode_headers(hdr_tbl List<int>, out List<int>) int
pub fn hpack_decode_headers(buf List<int>, dyn_tbl List<int>, out_tbl List<int>) int
```

### `std.http2` (`stdlib/ace/asm/http2.at`)

> ACE assembled stdlib L3 module: std.http2 (PLAN-1279, Wave 9-C). RFC 9113 HTTP/2 connection preface, 9-byte frame encoder/decoder,

```auto
pub fn H2_OK() int
pub fn H2_ERR_TRUNCATED() int
pub fn H2_ERR_FRAME_SIZE() int
pub fn H2_ERR_PROTOCOL() int
pub fn H2_FRAME_DATA() int
pub fn H2_FRAME_HEADERS() int
pub fn H2_FRAME_RST_STREAM() int
pub fn H2_FRAME_SETTINGS() int
pub fn H2_FRAME_PING() int
pub fn H2_FRAME_GOAWAY() int
pub fn H2_FRAME_WINDOW_UPDATE() int
pub fn H2_FLAG_END_STREAM() int
pub fn H2_FLAG_ACK() int
pub fn H2_FLAG_END_HEADERS() int
pub fn H2_STATE_IDLE() int
pub fn H2_STATE_OPEN() int
pub fn H2_STATE_HALF_CLOSED_LOCAL() int
pub fn H2_STATE_HALF_CLOSED_REMOTE() int
pub fn H2_STATE_CLOSED() int
pub fn H2_EV_SEND_HEADERS() int
pub fn H2_EV_RECV_HEADERS() int
pub fn H2_EV_SEND_END_STREAM() int
pub fn H2_EV_RECV_END_STREAM() int
pub fn H2_EV_RST_STREAM() int
pub fn H2_CLIENT_PREFACE() Str
pub fn h2_encode_frame(ftype int, flags int, stream_id int, payload List<int>, out List<int>) int
pub fn h2_decode_frame(buf List<int>, pos int, out_hdr List<int>, out_payload List<int>) int
pub fn h2_build_settings(ids List<int>, vals List<int>, ack bool, out List<int>) int
pub fn h2_build_ping(opaque8 List<int>, ack bool, out List<int>) int
pub fn h2_build_window_update(stream_id int, increment int, out List<int>) int
pub fn h2_build_goaway(last_stream_id int, err_code int, out List<int>) int
pub fn h2_stream_next_state(cur_state int, event int) int
```

### `std.httprouter` (`stdlib/ace/asm/httprouter.at`)

> ACE standard library — pure-Auto zero-OS HTTP router, query parser & SSE framing (PLAN-1242).

```auto
pub fn router_new() List<int>
pub fn router_add(r List<int>, method Str, pattern Str, handler_id Str) int
pub fn router_match(r List<int>, method Str, path Str, out_params List<Str>) Str
pub fn query_get(query Str, key Str) Str
pub fn http_should_keep_alive(version Str, connection_hdr Str) bool
pub fn sse_format_event(event Str, id Str, data Str, retry_ms int) Str
pub fn sse_parse_data_line(line Str) Str
```

### `std.iter` (`stdlib/ace/asm/iter.at`)

> ACE assembled stdlib L2 Sequence Pipeline & String Algorithms module (PLAN-1238): Pure-Auto sequence combinators, top-k, sorted set algebra, stable Str merge

```auto
pub fn ITER_OK() int
pub fn ITER_ERR_INVALID_ARG() int
pub fn ITER_ERR_EMPTY() int
pub fn seq_range(start int, stop int, step int) List<int>
pub fn seq_take(xs List<int>, n int) List<int>
pub fn seq_skip(xs List<int>, n int) List<int>
pub fn seq_slice(xs List<int>, start int, end int) List<int>
pub fn seq_concat(a List<int>, b List<int>) List<int>
pub fn seq_zip_pairs(a List<int>, b List<int>) List<int>
pub fn seq_sum(xs List<int>) int
pub fn seq_min(xs List<int>, out_val List<int>) int
pub fn seq_max(xs List<int>, out_val List<int>) int
pub fn seq_filter_range(xs List<int>, lo int, hi int) List<int>
pub fn seq_top_k(xs List<int>, k int) List<int>
pub fn set_union_sorted(a List<int>, b List<int>) List<int>
pub fn set_intersect_sorted(a List<int>, b List<int>) List<int>
pub fn set_diff_sorted(a List<int>, b List<int>) List<int>
pub fn is_sorted_str(xs List<Str>) bool
pub fn sort_str_stable(xs List<Str>) int
pub fn binary_search_str(xs List<Str>, target Str) int
pub fn kmp_find_all(haystack Str, needle Str) List<int>
pub fn kmp_find_first(haystack Str, needle Str) int
pub fn kmp_count(haystack Str, needle Str) int
```

### `std.jsonstream` (`stdlib/ace/asm/jsonstream.at`)

> ACE assembled stdlib streaming JSON tokenizer & exact i64/u64 validator (PLAN-1204): Single-source pure-Auto incremental JSON lexer over scalar codepoint buffer,

```auto
pub fn json_stream_new_state() List<int>
pub fn json_stream_feed(buf List<int>, st List<int>, chunk Str) int
pub fn json_stream_finish(st List<int>) int
pub fn json_stream_next_token(buf List<int>, st List<int>, out_text List<Str>) int
pub fn json_is_exact_u64(lex Str) bool
pub fn json_is_exact_i64(lex Str) bool
```

### `std.jsonwriter` (`stdlib/ace/asm/jsonwriter.at`)

> ACE assembled stdlib L3 Pure-Auto Streaming JSON Writer (PLAN-1246). Strict container/key/value state machine, compact and pretty output.

```auto
pub fn JW_OK() int
pub fn JW_ERR_STATE() int
pub fn JW_ERR_DEPTH() int
pub fn JW_ERR_INVALID_NUM() int
pub fn jw_new() List<int>
pub fn jw_new_pretty(indent int) List<int>
pub fn jw_last_err(jw List<int>) int
pub fn jw_begin_obj(jw List<int>) int
pub fn jw_end_obj(jw List<int>) int
pub fn jw_begin_arr(jw List<int>) int
pub fn jw_end_arr(jw List<int>) int
pub fn jw_key(jw List<int>, k Str) int
pub fn jw_str(jw List<int>, s Str) int
pub fn jw_int(jw List<int>, v int) int
pub fn jw_bool(jw List<int>, v bool) int
pub fn jw_null(jw List<int>) int
pub fn jw_raw_num(jw List<int>, num_lex Str) int
pub fn jw_finish(jw List<int>) Str
```

### `std.jwt` (`stdlib/ace/asm/jwt.at`)

> ACE assembled stdlib L3 module: std.jwt (PLAN-1279, Wave 9-C). RFC 7519 JSON Web Tokens: HS256 (HMAC-SHA256) and EdDSA (Ed25519) sign, verify,

```auto
pub fn JWT_OK() int
pub fn JWT_ERR_FORMAT() int
pub fn JWT_ERR_ALG() int
pub fn JWT_ERR_SIG() int
pub fn JWT_ERR_EXPIRED() int
pub fn jwt_sign_hs256(payload_json Str, secret List<int>) Str
pub fn jwt_sign_eddsa(payload_json Str, seed32 List<int>) Str
pub fn jwt_decode_unverified(token Str, out_parts List<Str>) int
pub fn jwt_verify_hs256(token Str, secret List<int>, out_payload List<Str>) int
pub fn jwt_verify_eddsa(token Str, pk32 List<int>, out_payload List<Str>) int
pub fn jwt_check_exp(payload_json Str, now_unix i64) int
```

### `std.kdf` (`stdlib/ace/asm/kdf.at`)

> ACE assembled stdlib L3 Pure-Auto Key Derivation Functions module (PLAN-1245): - BLAKE2b-512 & variable-length BLAKE2b H' (RFC 7693 / RFC 9106)

```auto
pub fn KDF_OK() int
pub fn KDF_ERR_INVALID_ARG() int
pub fn blake2b_hash(data List<int>, out_len int, out List<int>) int
pub fn blake2b_512_bytes(data List<int>, out List<int>) int
pub fn blake2b_512_hex(data List<int>) Str
pub fn blake2b_var_bytes(data List<int>, out_len int, out List<int>) int
pub fn pbkdf2_sha256_bytes(password List<int>, salt List<int>, iters int, dk_len int, out List<int>) int
pub fn pbkdf2_sha256_hex(password List<int>, salt List<int>, iters int, dk_len int) Str
pub fn pbkdf2_sha512_bytes(password List<int>, salt List<int>, iters int, dk_len int, out List<int>) int
pub fn pbkdf2_sha512_hex(password List<int>, salt List<int>, iters int, dk_len int) Str
pub fn argon2id_hash(password List<int>, salt List<int>, t_cost int, m_cost_kib int, tag_len int, out_tag List<int>) int
```

### `std.linalg` (`stdlib/ace/asm/linalg.at`)

> ACE assembled stdlib L3 module: std.linalg (PLAN-1278, Wave 9-B). Complex arithmetic (`[re, im]`), vector dot/norm2, row-major matrix mul/transpose/det/solve,

```auto
pub fn LA_OK() int
pub fn LA_ERR_DIM() int
pub fn LA_ERR_SINGULAR() int
pub fn LA_ERR_NOT_POW2() int
pub fn c_new(re double, im double) List<double>
pub fn c_add(a List<double>, b List<double>) List<double>
pub fn c_sub(a List<double>, b List<double>) List<double>
pub fn c_mul(a List<double>, b List<double>) List<double>
pub fn c_abs(a List<double>) double
pub fn c_conj(a List<double>) List<double>
pub fn vec_dot(a List<double>, b List<double>) double
pub fn vec_norm2(a List<double>) double
pub fn mat_mul(a List<double>, ar int, ac int, b List<double>, bc int, out List<double>) int
pub fn mat_transpose(a List<double>, r int, c int, out List<double>) int
pub fn mat_det(a List<double>, n int, out List<double>) int
pub fn mat_solve(a List<double>, b List<double>, n int, out_x List<double>) int
pub fn fft_radix2(re List<double>, im List<double>, inverse bool) int
```

### `std.list` (`stdlib/ace/asm/list.at`)

> ACE assembled stdlib list module (PLAN-972 T-02): the PLAN-946 frozen slice superset (sum/find_first_gt/pop/total_len over the frozen collections

```auto
pub fn sum(xs List<int>) int
pub fn find_first_gt(xs List<int>, threshold int) ?int
pub fn pop(xs List<int>) ?int
pub fn total_len(xs List<Str>) int
pub fn reduce(xs List<int>, init int, f fn(int, int) -> int) int
pub fn find(xs List<int>, p fn(int) -> bool) ?int
pub fn any(xs List<int>, p fn(int) -> bool) bool
pub fn all(xs List<int>, p fn(int) -> bool) bool
pub fn filter(xs List<int>, p fn(int) -> bool) List<int>
pub fn map(xs List<int>, f fn(int) -> int) List<int>
pub fn sort(xs List<int>) List<int>
```

### `std.log` (`stdlib/ace/asm/log.at`)

> ACE assembled stdlib L3 structured logging module (PLAN-1231 T-03): Pure-Auto leveled structured logger supporting logfmt & JSON formatting

```auto
pub fn LOG_TRACE() int
pub fn LOG_DEBUG() int
pub fn LOG_INFO() int
pub fn LOG_WARN() int
pub fn LOG_ERROR() int
pub fn LOG_OFF() int
pub fn LOG_FMT_LOGFMT() int
pub fn LOG_FMT_JSON() int
pub fn log_new(min_level int, fmt int) List<int>
pub fn log_set_level(lg List<int>, level int) int
pub fn log_set_format(lg List<int>, fmt int) int
pub fn log_enabled(lg List<int>, level int) bool
pub fn log_level_name(level int) Str
pub fn log_rec_new(level int, msg Str) List<int>
pub fn log_rec_str(rec List<int>, key Str, val Str) int
pub fn log_rec_int(rec List<int>, key Str, val int) int
pub fn log_rec_bool(rec List<int>, key Str, val bool) int
pub fn log_format_line(lg List<int>, rec List<int>) Str
pub fn log_emit_bytes(lg List<int>, rec List<int>, out List<int>) int
pub fn log_emit_writer(lg List<int>, rec List<int>, bw List<int>, w List<int>, dst_store List<int>, buf_store List<int>) int
```

### `std.lz4` (`stdlib/ace/asm/lz4.at`)

> ACE assembled stdlib L3 module: std.lz4 (PLAN-1279, Wave 9-C). Standard LZ4 block format + LZ4 Frame format (`0x184D2204`) compression/decompression

```auto
pub fn LZ4_OK() int
pub fn LZ4_ERR_CORRUPT() int
pub fn LZ4_ERR_OVERFLOW() int
pub fn lz4_compress_block(src List<int>, out List<int>) int
pub fn lz4_decompress_block(src List<int>, max_out int, out List<int>) int
pub fn lz4_compress_frame(src List<int>, out List<int>) int
pub fn lz4_decompress_frame(src List<int>, max_out int, out List<int>) int
```

### `std.map` (`stdlib/ace/asm/map.at`)

> ACE assembled stdlib map module (PLAN-972 T-02): the collections full-set map slice as a pure Auto algorithm over the instantiated

```auto
pub fn map_new() List<int>
pub fn map_put(m List<int>, k int, v int) int
pub fn map_get(m List<int>, k int) ?int
pub fn map_has(m List<int>, k int) bool
pub fn map_len(m List<int>) int
pub fn map_remove(m List<int>, k int) bool
```

### `std.map_str` (`stdlib/ace/asm/map_str.at`)

> PLAN-1121 T-02: the ordinary-face HashMap/HashSet migration compat graft — pure Auto over the frozen collections method table

_（无公开导出函数）_

### `std.math` (`stdlib/ace/asm/math.at`)

> ACE assembled stdlib math module (PLAN-972 T-02/T-09): the S-01 int/i64 domain as pure Auto single-source algorithms. The i64 public family

```auto
pub fn abs(n i64) i64
pub fn min(a i64, b i64) i64
pub fn max(a i64, b i64) i64
pub fn square(x int) int
pub fn cube(x int) int
pub fn abs_f(x double) double
pub fn sqrt(x double) double
pub fn sin(x double) double
pub fn cos(x double) double
pub fn powf(x double, y double) double
```

### `std.mathx` (`stdlib/ace/asm/mathx.at`)

> ACE assembled stdlib L0 Extended Math module (PLAN-1236): Pure Auto, zero OS imports, IEEE double rounding, transcendentals, and integer math.

```auto
pub fn MATH_PI() double
pub fn MATH_TAU() double
pub fn MATH_E() double
pub fn MATH_LN2() double
pub fn MATH_LN10() double
pub fn MATH_SQRT2() double
pub fn min_f(a double, b double) double
pub fn max_f(a double, b double) double
pub fn clamp_f(x double, lo double, hi double) double
pub fn lerp_f(a double, b double, t double) double
pub fn trunc_f(x double) double
pub fn floor_f(x double) double
pub fn ceil_f(x double) double
pub fn round_f(x double) double
pub fn fract_f(x double) double
pub fn fmod_f(x double, y double) double
pub fn hypot_f(x double, y double) double
pub fn exp_f(x double) double
pub fn exp2_f(x double) double
pub fn ln_f(x double) double
pub fn log2_f(x double) double
pub fn log10_f(x double) double
pub fn tan_f(x double) double
pub fn atan_f(x double) double
pub fn atan2_f(y double, x double) double
pub fn asin_f(x double) double
pub fn acos_f(x double) double
pub fn sinh_f(x double) double
pub fn cosh_f(x double) double
pub fn tanh_f(x double) double
pub fn gcd_i32(a int, b int) int
pub fn lcm_i32(a int, b int) ?int
pub fn isqrt_i32(n int) int
pub fn ipow_i32(base int, exp int) ?int
```

### `std.mcu` (`stdlib/ace/asm/mcu.at`)

> ACE assembled stdlib L0 module: std.mcu (PLAN-1280, Wave 10-A). Pure-scalar zero-heap MCU primitives: bitmask slot allocator, bounded RingIdx

```auto
pub fn MCU_OK() int
pub fn MCU_ERR_FULL() int
pub fn MCU_ERR_EMPTY() int
pub fn MCU_ERR_INVALID() int
pub fn MCU_ERR_DOUBLE_FREE() int
pub fn mcu_mask_is_set(mask int, slot int) bool
pub fn mcu_mask_alloc(mask int, cap int) int
pub fn mcu_mask_set(mask int, slot int) int
pub fn mcu_mask_free(mask int, slot int) int
pub fn mcu_mask_used(mask int, cap int) int
pub fn mcu_mask_free_count(mask int, cap int) int
pub fn mcu_ring_init() int
pub fn mcu_ring_head(st int) int
pub fn mcu_ring_len(st int) int
pub fn mcu_ring_is_empty(st int) bool
pub fn mcu_ring_is_full(st int, cap int) bool
pub fn mcu_ring_tail_slot(st int, cap int) int
pub fn mcu_ring_push(st int, cap int) int
pub fn mcu_ring_pop(st int, cap int) int
pub fn mcu_pack_u8x2(lo int, hi int) int
pub fn mcu_unpack_u8(word int, idx int) int
pub fn mcu_sat_add(a int, b int, max_v int) int
pub fn mcu_sat_sub(a int, b int, min_v int) int
pub fn mcu_clamp(v int, lo int, hi int) int
pub fn mcu_crc8_step(crc int, byte_val int) int
```

### `std.memstorage` (`stdlib/ace/asm/memstorage.at`)

> ACE assembled stdlib L0 memory storage module (PLAN-1220 T-01/T-02): Pure-Auto L0 storage strategies: FixedStorage (zero-growth bounded slab),

```auto
pub fn ALLOC_OK() int
pub fn ALLOC_ERR_OUT_OF_CAPACITY() int
pub fn ALLOC_ERR_OUT_OF_MEMORY() int
pub fn ALLOC_ERR_INVALID_ARG() int
pub fn ALLOC_ERR_OUT_OF_BOUNDS() int
pub fn ALLOC_ERR_STALE_OR_FREED() int
pub fn ALLOC_ERR_LEAK_DETECTED() int
pub fn ALLOC_ERR_WRONG_KIND() int
pub fn STORAGE_KIND_FIXED() int
pub fn STORAGE_KIND_ARENA() int
pub fn STORAGE_KIND_POOL() int
pub fn STORAGE_KIND_HEAP() int
pub fn fixed_new(cap int) List<int>
pub fn fixed_cap(st List<int>) int
pub fn fixed_len(st List<int>) int
pub fn fixed_remaining(st List<int>) int
pub fn fixed_clear(st List<int>) int
pub fn fixed_push_byte(st List<int>, b int) int
pub fn fixed_write_slice(st List<int>, src List<int>, off int, n int) int
pub fn fixed_get_byte(st List<int>, idx int) int
pub fn fixed_set_byte(st List<int>, idx int, b int) int
pub fn fixed_set_len(st List<int>, new_len int) int
pub fn fixed_read_slice(st List<int>, off int, n int, dst List<int>) int
pub fn arena_new(cap int) List<int>
pub fn arena_cap(st List<int>) int
pub fn arena_used(st List<int>) int
pub fn arena_remaining(st List<int>) int
pub fn arena_epoch(st List<int>) int
pub fn arena_alloc(st List<int>, size int, align int) int
pub fn arena_mark(st List<int>) int
pub fn arena_reset_to(st List<int>, mark int) int
pub fn arena_reset(st List<int>) int
pub fn arena_write_at(st List<int>, req_epoch int, off int, src List<int>, src_off int, n int) int
pub fn arena_read_at(st List<int>, req_epoch int, off int, n int, dst List<int>) int
pub fn pool_new(block_size int, block_count int) List<int>
pub fn pool_block_size(st List<int>) int
pub fn pool_block_count(st List<int>) int
pub fn pool_free_count(st List<int>) int
pub fn pool_live_count(st List<int>) int
pub fn pool_borrow(st List<int>) int
pub fn pool_release(st List<int>, slot int) int
pub fn pool_write_block(st List<int>, slot int, off int, src List<int>, src_off int, n int) int
pub fn pool_read_block(st List<int>, slot int, off int, n int, dst List<int>) int
pub fn heap_new(init_cap int, max_cap int) List<int>
pub fn heap_cap(st List<int>) int
pub fn heap_len(st List<int>) int
pub fn heap_max_cap(st List<int>) int
pub fn heap_grow_count(st List<int>) int
pub fn heap_is_freed(st List<int>) bool
pub fn heap_reserve(st List<int>, needed int) int
pub fn heap_push_byte(st List<int>, b int) int
pub fn heap_write_slice(st List<int>, src List<int>, off int, n int) int
pub fn heap_get_byte(st List<int>, idx int) int
pub fn heap_read_slice(st List<int>, off int, n int, dst List<int>) int
pub fn heap_clear(st List<int>) int
pub fn heap_free(st List<int>) int
pub fn heap_check_no_leak(st List<int>) int
pub fn storage_kind(st List<int>) int
pub fn storage_cap(st List<int>) int
pub fn storage_len(st List<int>) int
pub fn storage_write_slice(st List<int>, src List<int>, off int, n int) int
pub fn storage_get_byte(st List<int>, idx int) int
pub fn storage_read_slice(st List<int>, off int, n int, dst List<int>) int
pub fn storage_clear(st List<int>) int
```

### `std.metrics` (`stdlib/ace/asm/metrics.at`)

> std.metrics — Pure Auto metrics registry & Prometheus text exporter (PLAN-1284 Wave 11-B) Buffer layout (flat List<int>):

```auto
pub fn METRIC_COUNTER() int
pub fn METRIC_GAUGE() int
pub fn METRIC_HISTOGRAM() int
pub fn metrics_reg_new() List<int>
pub fn metrics_counter_new(reg List<int>, name Str, help Str) int
pub fn metrics_gauge_new(reg List<int>, name Str, help Str) int
pub fn metrics_hist_new(reg List<int>, name Str, help Str, buckets List<int>) int
pub fn metrics_counter_inc(reg List<int>, h int, delta int) int
pub fn metrics_counter_get(reg List<int>, h int) int
pub fn metrics_gauge_set(reg List<int>, h int, val int) int
pub fn metrics_gauge_add(reg List<int>, h int, delta int) int
pub fn metrics_gauge_get(reg List<int>, h int) int
pub fn metrics_hist_observe(reg List<int>, h int, val int) int
pub fn metrics_hist_count(reg List<int>, h int) int
pub fn metrics_hist_sum(reg List<int>, h int) int
pub fn metrics_export_prometheus(reg List<int>) Str
```

### `std.mime` (`stdlib/ace/asm/mime.at`)

> ACE assembled stdlib L3 module: std.mime (PLAN-1276, Wave 9-A). MIME Content-Type parser, extension-to-MIME lookup, and multipart/form-data builder/parser.

```auto
pub fn MIME_OK() int
pub fn MIME_ERR_SYNTAX() int
pub fn MIME_ERR_BOUNDARY() int
pub fn mime_parse_type(header Str, out_parts List<Str>) int
pub fn mime_by_ext(file_ext Str) Str
pub fn mime_is_text(media_type Str) bool
pub fn mime_part_add(parts List<int>, name Str, filename Str, ctype Str, body Str) int
pub fn mime_part_count(parts List<int>) int
pub fn mime_part_name(parts List<int>, idx int) Str
pub fn mime_part_filename(parts List<int>, idx int) Str
pub fn mime_part_ctype(parts List<int>, idx int) Str
pub fn mime_part_body(parts List<int>, idx int) Str
pub fn mime_multipart_build(boundary Str, parts List<int>) Str
pub fn mime_multipart_parse(boundary Str, payload Str, out_parts List<int>) int
```

### `std.modbus` (`stdlib/ace/asm/modbus.at`)

> ACE assembled stdlib L3 module: std.modbus (PLAN-1281, Wave 10-B). Modbus RTU (CRC-16/MODBUS via std.crc) and Modbus TCP (MBAP header) framing.

```auto
pub fn MODBUS_OK() int
pub fn MODBUS_ERR_CRC() int
pub fn MODBUS_ERR_LEN() int
pub fn MODBUS_ERR_EXCEPTION() int
pub fn MODBUS_ERR_INVALID() int
pub fn MODBUS_FC_READ_COILS() int
pub fn MODBUS_FC_READ_HOLDING() int
pub fn MODBUS_FC_WRITE_SINGLE_COIL() int
pub fn MODBUS_FC_WRITE_SINGLE_REG() int
pub fn MODBUS_FC_WRITE_MULTI_REGS() int
pub fn modbus_rtu_read_holding_req(unit_id int, start_addr int, qty int, out List<int>) int
pub fn modbus_rtu_write_reg_req(unit_id int, reg_addr int, value int, out List<int>) int
pub fn modbus_rtu_read_holding_resp(unit_id int, regs List<int>, out List<int>) int
pub fn modbus_rtu_verify_crc(frame List<int>) bool
pub fn modbus_rtu_parse(frame List<int>, out_meta List<int>, out_data List<int>) int
pub fn modbus_tcp_wrap(tx_id int, unit_id int, pdu List<int>, out List<int>) int
pub fn modbus_tcp_parse(frame List<int>, out_meta List<int>, out_pdu List<int>) int
```

### `std.mqtt` (`stdlib/ace/asm/mqtt.at`)

> ACE assembled stdlib L3 module: std.mqtt (PLAN-1281, Wave 10-B). MQTT 3.1.1 wire packet encoder/decoder (CONNECT, CONNACK, PUBLISH,

```auto
pub fn MQTT_OK() int
pub fn MQTT_ERR_TRUNCATED() int
pub fn MQTT_ERR_PROTOCOL() int
pub fn MQTT_ERR_OVERFLOW() int
pub fn MQTT_CONNECT() int
pub fn MQTT_CONNACK() int
pub fn MQTT_PUBLISH() int
pub fn MQTT_PUBACK() int
pub fn MQTT_SUBSCRIBE() int
pub fn MQTT_SUBACK() int
pub fn MQTT_PINGREQ() int
pub fn MQTT_PINGRESP() int
pub fn MQTT_DISCONNECT() int
pub fn mqtt_encode_varlen(val int, out List<int>) int
pub fn mqtt_decode_varlen(buf List<int>, pos int, out_val List<int>, out_next List<int>) int
pub fn mqtt_build_connect(client_id Str, keep_alive int, clean_session bool, out List<int>) int
pub fn mqtt_build_connack(session_present bool, return_code int, out List<int>) int
pub fn mqtt_build_publish(topic Str, payload List<int>, qos int, pkt_id int, retain bool, out List<int>) int
pub fn mqtt_build_subscribe(pkt_id int, topic Str, qos int, out List<int>) int
pub fn mqtt_build_pingreq(out List<int>) int
pub fn mqtt_build_disconnect(out List<int>) int
pub fn mqtt_parse_header(buf List<int>, pos int, out_hdr List<int>) int
pub fn mqtt_parse_publish(buf List<int>, pos int, out_topic List<Str>, out_payload List<int>) int
```

### `std.netaddr` (`stdlib/ace/asm/netaddr.at`)

> ACE standard library — pure-Auto zero-OS IPv4/IPv6, SocketAddr & CIDR (PLAN-1242).

```auto
pub fn ipv4_parse(s Str, out List<int>) int
pub fn ipv4_format(octets List<int>, off int) Str
pub fn ipv4_is_loopback(octets List<int>, off int) bool
pub fn ipv4_is_private(octets List<int>, off int) bool
pub fn ipv4_is_link_local(octets List<int>, off int) bool
pub fn ipv6_parse(s Str, out List<int>) int
pub fn ipv6_format(bytes List<int>, off int) Str
pub fn ipv6_is_loopback(bytes List<int>, off int) bool
pub fn ipv6_is_link_local(bytes List<int>, off int) bool
pub fn ipv6_is_unique_local(bytes List<int>, off int) bool
pub fn sockaddr_parse(s Str, out_ip List<int>) int
pub fn sockaddr_format(ip List<int>, port int) Str
pub fn cidr_contains_v4(cidr Str, ip Str) bool
pub fn cidr_contains_v6(cidr Str, ip Str) bool
```

### `std.noalloc` (`stdlib/ace/asm/noalloc.at`)

> ACE assembled stdlib L0 module: std.noalloc (PLAN-1280, Wave 10-A). Zero-growth fixed-capacity slab collections for MCU/RTOS:

```auto
pub fn NOALLOC_OK() int
pub fn NOALLOC_ERR_FULL() int
pub fn NOALLOC_ERR_EMPTY() int
pub fn NOALLOC_ERR_BOUNDS() int
pub fn NOALLOC_ERR_DOUBLE_FREE() int
pub fn NOALLOC_ERR_INVALID() int
pub fn fvec_new(cap int) List<int>
pub fn fvec_cap(v List<int>) int
pub fn fvec_len(v List<int>) int
pub fn fvec_remaining(v List<int>) int
pub fn fvec_is_full(v List<int>) bool
pub fn fvec_clear(v List<int>) int
pub fn fvec_push(v List<int>, val int) int
pub fn fvec_pop(v List<int>, out_val List<int>) int
pub fn fvec_get(v List<int>, idx int, out_val List<int>) int
pub fn fvec_set(v List<int>, idx int, val int) int
pub fn fvec_swap_remove(v List<int>, idx int, out_val List<int>) int
pub fn fring_new(cap int) List<int>
pub fn fring_cap(r List<int>) int
pub fn fring_len(r List<int>) int
pub fn fring_is_empty(r List<int>) bool
pub fn fring_is_full(r List<int>) bool
pub fn fring_clear(r List<int>) int
pub fn fring_push(r List<int>, val int) int
pub fn fring_push_overwrite(r List<int>, val int) int
pub fn fring_pop(r List<int>, out_val List<int>) int
pub fn fring_peek(r List<int>, out_val List<int>) int
pub fn fstr_new(cap int) List<int>
pub fn fstr_cap(fs List<int>) int
pub fn fstr_len(fs List<int>) int
pub fn fstr_remaining(fs List<int>) int
pub fn fstr_clear(fs List<int>) int
pub fn fstr_push_byte(fs List<int>, b int) int
pub fn fstr_append_str(fs List<int>, s Str) int
pub fn fstr_eq_str(fs List<int>, s Str) bool
pub fn fstr_to_str(fs List<int>) Str
pub fn spool_new(num_blocks int, block_ints int) List<int>
pub fn spool_cap(p List<int>) int
pub fn spool_used(p List<int>) int
pub fn spool_free_count(p List<int>) int
pub fn spool_alloc(p List<int>) int
pub fn spool_free(p List<int>, slot int) int
pub fn spool_write(p List<int>, slot int, off int, val int) int
pub fn spool_read(p List<int>, slot int, off int, out_val List<int>) int
```

### `std.pgwire` (`stdlib/ace/asm/pgwire.at`)

> std.pgwire — Pure Auto PostgreSQL v3 wire codec & SCRAM-SHA-256 auth (PLAN-1285 Wave 11-C) Zero OS imports; compatible with AV, AC PE, A2R, A2PY, A2C, A2TS.

```auto
pub fn PG_OK() int
pub fn PG_ERR_INVALID() int
pub fn pg_encode_startup(user Str, database Str) List<int>
pub fn pg_encode_query(sql Str) List<int>
pub fn pg_encode_terminate() List<int>
pub fn pg_scram_client_first_bare(user Str, nonce Str) Str
pub fn pg_scram_client_first(user Str, nonce Str) Str
pub fn pg_scram_server_nonce(server_first Str) Str
pub fn pg_scram_server_salt_b64(server_first Str) Str
pub fn pg_scram_server_iters(server_first Str) int
pub fn pg_scram_client_final(password Str, client_first_bare Str, server_first Str) Str
pub fn pg_parse_ready_for_query(frame List<int>) int
pub fn pg_parse_data_row_cols(frame List<int>) int
pub fn pg_parse_cmd_complete(frame List<int>) Str
```

### `std.prng` (`stdlib/ace/asm/prng.at`)

> ACE assembled stdlib L0 Zero-OS Deterministic PRNG & RFC 9562 UUID Codec (PLAN-1236): Pure Auto, zero OS imports. State is [hi16, lo16] using Xorshift32 over std.bits.

```auto
pub fn PRNG_OK() int
pub fn PRNG_ERR_INVALID_ARG() int
pub fn prng_new(seed_hi int, seed_lo int) List<int>
pub fn prng_next_u32(st List<int>, out_pair List<int>) int
pub fn prng_next_u31(st List<int>) int
pub fn prng_next_range(st List<int>, lo int, hi int) int
pub fn prng_next_bool(st List<int>) bool
pub fn prng_fill_bytes(st List<int>, n int, out List<int>) int
pub fn prng_shuffle_i32(st List<int>, xs List<int>) int
pub fn uuid_format(bytes16 List<int>) Str
pub fn uuid_v4_from_bytes(rand16 List<int>) Str
pub fn uuid_v7_from_ms_and_bytes(ms_hi int, ms_lo int, rand10 List<int>) Str
pub fn uuid_parse(s Str, out16 List<int>) int
pub fn uuid_is_valid(s Str) bool
pub fn uuid_version(s Str) int
```

### `std.protobuf` (`stdlib/ace/asm/protobuf.at`)

> ACE assembled stdlib L3 module: std.protobuf (PLAN-1279, Wave 9-C). Protobuf v3 wire-format encoder/decoder: varints, zigzag sint, fixed32/fixed64,

```auto
pub fn PB_OK() int
pub fn PB_ERR_TRUNCATED() int
pub fn PB_ERR_WIRE() int
pub fn PB_ERR_OVERFLOW() int
pub fn PB_WIRE_VARINT() int
pub fn PB_WIRE_I64() int
pub fn PB_WIRE_LEN() int
pub fn PB_WIRE_I32() int
pub fn pb_zigzag_enc(n int) int
pub fn pb_zigzag_dec(u int) int
pub fn pb_enc_varint(out List<int>, v i64) int
pub fn pb_dec_varint(buf List<int>, pos int, out_val List<i64>, out_next List<int>) int
pub fn pb_enc_tag(out List<int>, field_num int, wire_type int) int
pub fn pb_enc_varint_field(out List<int>, field_num int, v i64) int
pub fn pb_enc_sint_field(out List<int>, field_num int, v int) int
pub fn pb_enc_fixed32_field(out List<int>, field_num int, v int) int
pub fn pb_enc_bytes_field(out List<int>, field_num int, data List<int>) int
pub fn pb_enc_str_field(out List<int>, field_num int, s Str) int
pub fn pb_decode_str(buf List<int>, off int, blen int) Str
```

### `std.reactor` (`stdlib/ace/asm/reactor.at`)

> ACE assembled library — pure-Auto zero-OS event reactor & timer wheel (PLAN-1234). Layout: flat List<int>:

```auto
pub fn REACTOR_READ() int
pub fn REACTOR_WRITE() int
pub fn REACTOR_ERR() int
pub fn REACTOR_HUP() int
pub fn REACTOR_TIMER() int
pub fn REACTOR_CANCEL() int
pub fn reactor_new() List<int>
pub fn reactor_register(r List<int>, fd int, interest int, token int) int
pub fn reactor_modify(r List<int>, slot_id int, interest int) int
pub fn reactor_deregister(r List<int>, slot_id int) int
pub fn reactor_add_timer(r List<int>, dl_lo int, dl_hi int, token int) int
pub fn reactor_cancel_timer(r List<int>, timer_id int) int
pub fn reactor_next_deadline_ms(r List<int>, now_lo int, now_hi int) int
pub fn reactor_inject_ready(r List<int>, token int, revents int) int
pub fn reactor_tick(r List<int>, now_lo int, now_hi int, out_tokens List<int>, out_revents List<int>) int
pub fn reactor_active_sources(r List<int>) int
pub fn reactor_active_timers(r List<int>) int
```

### `std.regex` (`stdlib/ace/asm/regex.at`)

> ACE assembled stdlib bounded regex engine (PLAN-1205): Single-source pure-Auto Thompson NFA bytecode compiler & linear-time

```auto
pub fn regex_validate(pattern Str) int
pub fn regex_find(pattern Str, text Str, out_span List<int>) int
pub fn regex_is_match(pattern Str, text Str) int
pub fn regex_find_all(pattern Str, text Str, out_spans List<int>) int
pub fn regex_replace_first(pattern Str, text Str, repl Str) Str
pub fn regex_replace_all(pattern Str, text Str, repl Str) Str
pub fn regex_match(pattern Str, text Str) int
```

### `std.slip` (`stdlib/ace/asm/slip.at`)

> ACE assembled stdlib L0 module: std.slip (PLAN-1281, Wave 10-B). RFC 1055 Serial Line IP (SLIP) framing encoder/decoder.

```auto
pub fn SLIP_OK() int
pub fn SLIP_ERR_ESCAPE() int
pub fn SLIP_ERR_FRAME() int
pub fn SLIP_END() int
pub fn SLIP_ESC() int
pub fn SLIP_ESC_END() int
pub fn SLIP_ESC_ESC() int
pub fn slip_encode(src List<int>, out List<int>) int
pub fn slip_decode(src List<int>, out List<int>) int
```

### `std.specs` (`stdlib/ace/asm/specs.at`)

> ACE assembled stdlib L3 Pure-Auto Standard Spec Adapters & Contracts (PLAN-1247). Provides concrete package-level adapters matching the seven standard spec contracts:

```auto
pub fn SPEC_CONTRACT_VERSION() int
pub fn SPEC_SEEK_SET() int
pub fn SPEC_SEEK_CUR() int
pub fn SPEC_SEEK_END() int
pub fn mem_reader_new(data List<int>) List<int>
pub fn mem_reader_len(r List<int>) int
pub fn mem_reader_pos(r List<int>) int
pub fn mem_reader_remaining(r List<int>) int
pub fn mem_reader_peek(r List<int>) int
pub fn mem_reader_read_byte(r List<int>) int
pub fn mem_reader_seek(r List<int>, offset int, whence int) int
pub fn mem_reader_read_n(r List<int>, count int, out List<int>) int
pub fn mem_writer_new() List<int>
pub fn mem_writer_write_byte(w List<int>, b int) int
pub fn mem_writer_write_bytes(w List<int>, src List<int>) int
pub fn mem_writer_len(w List<int>) int
pub fn mem_writer_byte_at(w List<int>, idx int) int
pub fn mem_writer_clear(w List<int>) int
pub fn stream_copy_mem(r List<int>, w List<int>, max_bytes int) int
pub fn int_seq_new() List<int>
pub fn int_seq_len(c List<int>) int
pub fn int_seq_is_empty(c List<int>) bool
pub fn int_seq_push(c List<int>, v int) int
pub fn int_seq_get(c List<int>, idx int) int
pub fn int_seq_clear(c List<int>) int
pub fn kv_box_new() List<int>
pub fn kv_box_len(kv List<int>) int
pub fn kv_box_has(kv List<int>, key Str) bool
pub fn kv_box_get(kv List<int>, key Str, fallback int) int
pub fn kv_box_set(kv List<int>, key Str, val int) int
pub fn kv_box_remove(kv List<int>, key Str) bool
```

### `std.stats` (`stdlib/ace/asm/stats.at`)

> ACE assembled stdlib L3 module: std.stats (PLAN-1278, Wave 9-B). Descriptive statistics, quantiles, covariance, Pearson correlation, and linear regression.

```auto
pub fn STATS_OK() int
pub fn STATS_ERR_EMPTY() int
pub fn STATS_ERR_DOMAIN() int
pub fn stats_sum(xs List<double>) double
pub fn stats_mean(xs List<double>) double
pub fn stats_min(xs List<double>) double
pub fn stats_max(xs List<double>) double
pub fn stats_variance(xs List<double>, sample bool) double
pub fn stats_stddev(xs List<double>, sample bool) double
pub fn stats_quantile(xs List<double>, q double) double
pub fn stats_median(xs List<double>) double
pub fn stats_covariance(xs List<double>, ys List<double>, sample bool) double
pub fn stats_pearson_r(xs List<double>, ys List<double>) double
pub fn stats_linreg(xs List<double>, ys List<double>, out_params List<double>) int
```

### `std.streamio` (`stdlib/ace/asm/streamio.at`)

> ACE assembled stdlib L2 composable byte-stream I/O module (PLAN-1220 T-03): Pure-Auto Reader, Writer, Seek, BufReader, BufWriter, LimitReader, TeeReader,

```auto
pub fn IO_OK() int
pub fn IO_ERR_INVALID_ARG() int
pub fn IO_ERR_OUT_OF_BOUNDS() int
pub fn IO_ERR_CLOSED() int
pub fn IO_ERR_SHORT_WRITE() int
pub fn IO_ERR_CAPACITY() int
pub fn IO_ERR_SEEK_INVALID() int
pub fn IO_ERR_UNEXPECTED_EOF() int
pub fn SEEK_START() int
pub fn SEEK_CURRENT() int
pub fn SEEK_END() int
pub fn reader_new(max_chunk int) List<int>
pub fn reader_pos(r List<int>) int
pub fn reader_remaining(r List<int>, src_store List<int>) int
pub fn reader_close(r List<int>) int
pub fn reader_seek(r List<int>, src_store List<int>, offset int, whence int) int
pub fn reader_read_slice(r List<int>, src_store List<int>, out List<int>, max_n int) int
pub fn writer_new(max_chunk int) List<int>
pub fn writer_written(w List<int>) int
pub fn writer_calls(w List<int>) int
pub fn writer_close(w List<int>) int
pub fn writer_write_some(w List<int>, dst_store List<int>, src List<int>, off int, n int) int
pub fn writer_write_all(w List<int>, dst_store List<int>, src List<int>, off int, n int) int
pub fn buf_reader_new() List<int>
pub fn buf_reader_buffered(br List<int>) int
pub fn buf_reader_fill_calls(br List<int>) int
pub fn buf_reader_fill(br List<int>, r List<int>, src_store List<int>, buf_store List<int>) int
pub fn buf_reader_read(br List<int>, r List<int>, src_store List<int>, buf_store List<int>, out List<int>, max_n int) int
pub fn buf_reader_read_byte(br List<int>, r List<int>, src_store List<int>, buf_store List<int>) int
pub fn buf_writer_new() List<int>
pub fn buf_writer_buffered(buf_store List<int>) int
pub fn buf_writer_flush_calls(bw List<int>) int
pub fn buf_writer_total_flushed(bw List<int>) int
pub fn buf_writer_flush(bw List<int>, w List<int>, dst_store List<int>, buf_store List<int>) int
pub fn buf_writer_write(bw List<int>, w List<int>, dst_store List<int>, buf_store List<int>, src List<int>, off int, n int) int
pub fn buf_writer_close(bw List<int>, w List<int>, dst_store List<int>, buf_store List<int>) int
pub fn limit_reader_new(limit int) List<int>
pub fn limit_reader_remaining(lr List<int>) int
pub fn limit_reader_total_read(lr List<int>) int
pub fn limit_reader_read(lr List<int>, r List<int>, src_store List<int>, out List<int>, max_n int) int
pub fn tee_reader_new() List<int>
pub fn tee_reader_total_teed(tr List<int>) int
pub fn tee_reader_read(tr List<int>, r List<int>, src_store List<int>, tee_w List<int>, tee_store List<int>, out List<int>, max_n int) int
pub fn tee_limit_read(tr List<int>, lr List<int>, r List<int>, src_store List<int>, tee_w List<int>, tee_store List<int>, out List<int>, max_n int) int
pub fn copy_all(r List<int>, src_store List<int>, bw List<int>, w List<int>, dst_store List<int>, bw_buf List<int>, chunk_size int) int
pub fn copy_n(r List<int>, src_store List<int>, bw List<int>, w List<int>, dst_store List<int>, bw_buf List<int>, n_limit int, chunk_size int) int
pub fn copy_exact(r List<int>, src_store List<int>, bw List<int>, w List<int>, dst_store List<int>, bw_buf List<int>, n_req int, chunk_size int) int
```

### `std.sync` (`stdlib/ace/asm/sync.at`)

> ACE assembled stdlib L2 Pure-Auto Synchronization & Bounded Channel module (PLAN-1230): Cooperative/deterministic Mutex, writer-preference RwLock, Condvar (paired with

```auto
pub fn SYNC_OK() int
pub fn SYNC_ERR_WOULD_BLOCK() int
pub fn SYNC_ERR_NOT_OWNER() int
pub fn SYNC_ERR_POISONED() int
pub fn SYNC_ERR_CLOSED() int
pub fn SYNC_ERR_FULL() int
pub fn SYNC_ERR_EMPTY() int
pub fn SYNC_WAIT_PENDING() int
pub fn SYNC_WAIT_NOTIFIED() int
pub fn mutex_new() List<int>
pub fn mutex_is_locked(m List<int>) bool
pub fn mutex_is_poisoned(m List<int>) bool
pub fn mutex_owner(m List<int>) int
pub fn mutex_try_lock(m List<int>, owner_id int) int
pub fn mutex_unlock(m List<int>, owner_id int) int
pub fn mutex_mark_poisoned(m List<int>) int
pub fn rwlock_new() List<int>
pub fn rwlock_reader_count(rw List<int>) int
pub fn rwlock_has_writer(rw List<int>) bool
pub fn rwlock_request_write(rw List<int>) int
pub fn rwlock_try_read(rw List<int>) int
pub fn rwlock_read_unlock(rw List<int>) int
pub fn rwlock_try_write(rw List<int>, owner_id int) int
pub fn rwlock_write_unlock(rw List<int>, owner_id int) int
pub fn cond_new() List<int>
pub fn cond_waiting_count(cv List<int>) int
pub fn cond_wait_begin(cv List<int>, m List<int>, owner_id int, waiter_id int) int
pub fn cond_notify_one(cv List<int>) int
pub fn cond_notify_all(cv List<int>) int
pub fn cond_poll_waiter(cv List<int>, tree List<int>, scope_id int, now_lo int, now_hi int, waiter_id int) int
pub fn chan_new(cap int) List<int>
pub fn chan_cap(ch List<int>) int
pub fn chan_len(ch List<int>) int
pub fn chan_is_closed(ch List<int>) bool
pub fn chan_close(ch List<int>) int
pub fn chan_try_send(ch List<int>, val int) int
pub fn chan_try_recv(ch List<int>, out_val List<int>) int
pub fn chan_send_with_scope(ch List<int>, tree List<int>, scope_id int, now_lo int, now_hi int, val int) int
pub fn chan_recv_with_scope(ch List<int>, tree List<int>, scope_id int, now_lo int, now_hi int, out_val List<int>) int
```

### `std.tar` (`stdlib/ace/asm/tar.at`)

> ACE assembled stdlib L3 Pure-Auto POSIX USTAR & .tar.gz module (PLAN-1246). Zero OS/platform imports.

```auto
pub fn TAR_OK() int
pub fn TAR_ERR_CORRUPT() int
pub fn TAR_ERR_UNSAFE_PATH() int
pub fn TAR_ERR_INVALID_ARG() int
pub fn TAR_ERR_NOT_FOUND() int
pub fn TAR_ERR_OVER_LIMIT() int
pub fn TAR_TYPE_FILE() int
pub fn TAR_TYPE_DIR() int
pub fn tar_writer_new() List<int>
pub fn tar_writer_add_file(w List<int>, name Str, data List<int>, mode int) int
pub fn tar_writer_add_dir(w List<int>, name Str, mode int) int
pub fn tar_writer_finish(w List<int>, out List<int>) int
pub fn tar_open(raw List<int>) List<int>
pub fn tar_ok(tr List<int>) bool
pub fn tar_err(tr List<int>) int
pub fn tar_entry_count(tr List<int>) int
pub fn tar_entry_name(tr List<int>, raw List<int>, idx int) Str
pub fn tar_entry_size(tr List<int>, idx int) int
pub fn tar_entry_type(tr List<int>, idx int) int
pub fn tar_find_entry(tr List<int>, raw List<int>, name Str) int
pub fn tar_read_entry_bytes(tr List<int>, raw List<int>, idx int, max_bytes int, out List<int>) int
pub fn targz_compress(tar_raw List<int>, out List<int>) int
pub fn targz_decompress(gz_raw List<int>, max_bytes int, out List<int>) int
```

### `std.taskgroup` (`stdlib/ace/asm/taskgroup.at`)

> ACE assembled library — pure-Auto zero-OS structured TaskGroup (PLAN-1234). Built on std.cancel.CancelScope tree:

```auto
pub fn TASK_PENDING() int
pub fn TASK_READY() int
pub fn TASK_RUNNING() int
pub fn TASK_DONE() int
pub fn TASK_FAILED() int
pub fn TASK_CANCELLED() int
pub fn tg_new(cancel_tree List<int>, parent_scope int, cancel_on_error bool) List<int>
pub fn tg_scope_id(tg List<int>) int
pub fn tg_spawn(tg List<int>, cancel_tree List<int>, kind int, arg int) int
pub fn tg_task_state(tg List<int>, task_id int) int
pub fn tg_task_scope(tg List<int>, task_id int) int
pub fn tg_task_result(tg List<int>, task_id int) int
pub fn tg_mark_running(tg List<int>, task_id int) int
pub fn tg_complete(tg List<int>, task_id int, result int) int
pub fn tg_fail(tg List<int>, cancel_tree List<int>, task_id int, err_code int) int
pub fn tg_cancel_all(tg List<int>, cancel_tree List<int>, reason int) int
pub fn tg_sync_cancel(tg List<int>, cancel_tree List<int>, now_lo int, now_hi int) int
pub fn tg_next_ready(tg List<int>) int
pub fn tg_pending_count(tg List<int>) int
pub fn tg_first_error(tg List<int>) int
pub fn tg_is_settled(tg List<int>) bool
```

### `std.template` (`stdlib/ace/asm/template.at`)

> std.template — Pure Auto template engine (PLAN-1283 Wave 11-A) Supports HTML escaping, `{{key}}`, `{{{raw}}}`, `{{#if key}}...{{/if}}`,

```auto
pub fn tpl_escape_html(s Str) Str
pub fn tpl_render_kv(tpl Str, kv_lines Str) Str
```

### `std.testing` (`stdlib/ace/asm/testing.at`)

> ACE assembled stdlib L2 Testing, Assertions, Benchmark Stats & Fuzz Generators (PLAN-1237): Pure Auto, zero OS imports.

```auto
pub fn suite_new(name Str) List<int>
pub fn suite_case_begin(s List<int>) int
pub fn suite_case_end(s List<int>) int
pub fn suite_skip(s List<int>) int
pub fn suite_passed_count(s List<int>) int
pub fn suite_failed_count(s List<int>) int
pub fn suite_skipped_count(s List<int>) int
pub fn suite_assertion_count(s List<int>) int
pub fn suite_failed_assertion_count(s List<int>) int
pub fn suite_is_ok(s List<int>) bool
pub fn assert_true(s List<int>, label Str, cond bool) bool
pub fn assert_false(s List<int>, label Str, cond bool) bool
pub fn assert_eq_i32(s List<int>, label Str, actual int, expected int) bool
pub fn assert_ne_i32(s List<int>, label Str, actual int, unexpected int) bool
pub fn assert_eq_str(s List<int>, label Str, actual Str, expected Str) bool
pub fn assert_contains_str(s List<int>, label Str, haystack Str, needle Str) bool
pub fn assert_near_f64(s List<int>, label Str, actual double, expected double, tol double) bool
pub fn assert_eq_bytes(s List<int>, label Str, actual List<int>, expected List<int>) bool
pub fn suite_report(s List<int>) Str
pub fn suite_report_json(s List<int>) Str
pub fn bench_stats_new() List<int>
pub fn bench_record(b List<int>, sample int) int
pub fn bench_count(b List<int>) int
pub fn bench_min(b List<int>) int
pub fn bench_max(b List<int>) int
pub fn bench_mean(b List<int>) int
pub fn bench_p50(b List<int>) int
pub fn bench_p95(b List<int>) int
pub fn bench_format_summary(b List<int>, name Str) Str
pub fn fuzz_gen_i32(rng List<int>, lo int, hi int) int
pub fn fuzz_gen_ascii_str(rng List<int>, min_len int, max_len int) Str
pub fn fuzz_gen_bytes(rng List<int>, len int, out List<int>) int
pub fn fuzz_shrink_i32(v int, target int) int
```

### `std.text` (`stdlib/ace/asm/text.at`)

> ACE assembled stdlib text module (PLAN-972 T-02): pure Auto single-source text algorithms over the lane's admitted surface (Str owned values,

```auto
pub fn byte_len(s Str) int
pub fn scalar_len(s Str) int
pub fn char_code_at(s Str, i int) int
pub fn equal(s Str, t Str) bool
pub fn compare(s Str, t Str) int
pub fn starts_with(s Str, prefix Str) bool
pub fn ends_with(s Str, suffix Str) bool
pub fn contains(s Str, needle Str) bool
pub fn repeat(s Str, n int) Str
pub fn upper_ascii(s Str) Str
pub fn lower_ascii(s Str) Str
pub fn find(s Str, sub Str) ?int
pub fn substr(s Str, start int, count int) Str
pub fn reverse(s Str) Str
pub fn trim(s Str) Str
pub fn replace(s Str, from Str, into Str) Str
pub fn split(s Str, sep Str) List<Str>
pub fn lines(s Str) List<Str>
```

### `std.toml` (`stdlib/ace/asm/toml.at`)

> ACE assembled stdlib L3 module: std.toml (PLAN-1276, Wave 9-A). TOML v1.0 parser and emitter: tables `[sec]`, array-of-tables `[[arr]]`,

```auto
pub fn TOML_OK() int
pub fn TOML_ERR_SYNTAX() int
pub fn TOML_ERR_DUPLICATE() int
pub fn TOML_ERR_UNTERMINATED() int
pub fn TOML_STR() int
pub fn TOML_INT() int
pub fn TOML_FLOAT() int
pub fn TOML_BOOL() int
pub fn TOML_DATETIME() int
pub fn TOML_ARRAY() int
pub fn toml_parse(src Str, out_tbl List<int>) int
pub fn toml_count(tbl List<int>) int
pub fn toml_has(tbl List<int>, path Str) bool
pub fn toml_get(tbl List<int>, path Str) Str
pub fn toml_get_int(tbl List<int>, path Str, fallback int) int
pub fn toml_encode_str(s Str) Str
pub fn toml_emit(tbl List<int>) Str
```

### `std.totp` (`stdlib/ace/asm/totp.at`)

> ACE assembled stdlib L3 module: std.totp (PLAN-1279, Wave 9-C). Pure-Auto SHA-1 (RFC 3174), HMAC-SHA1, RFC 4226 HOTP, and RFC 6238 TOTP (SHA-1 & SHA-256).

```auto
pub fn TOTP_OK() int
pub fn TOTP_ERR_INVALID() int
pub fn sha1_bytes(msg List<int>) List<int>
pub fn hmac_sha1_bytes(key List<int>, msg List<int>) List<int>
pub fn hotp_code(secret List<int>, counter i64, digits int) Str
pub fn totp_code_sha1(secret List<int>, unix_sec i64, step_sec int, digits int) Str
pub fn totp_code_sha256(secret List<int>, unix_sec i64, step_sec int, digits int) Str
pub fn totp_verify_window(secret List<int>, code Str, unix_sec i64, step_sec int, digits int, window int) bool
```

### `std.trace` (`stdlib/ace/asm/trace.at`)

> std.trace — Pure Auto W3C traceparent & Span tree (PLAN-1284 Wave 11-B) Compatible with `std.log` structured log correlation.

```auto
pub fn SPAN_STATUS_UNSET() int
pub fn SPAN_STATUS_OK() int
pub fn SPAN_STATUS_ERR() int
pub fn traceparent_valid(tp Str) bool
pub fn traceparent_format(trace_id Str, span_id Str, sampled bool) Str
pub fn traceparent_trace_id(tp Str) Str
pub fn traceparent_span_id(tp Str) Str
pub fn traceparent_sampled(tp Str) bool
pub fn span_tree_new() List<int>
pub fn span_start(tree List<int>, parent_handle int, name Str, start_ms int) int
pub fn span_end(tree List<int>, h int, end_ms int, status int) int
pub fn span_duration(tree List<int>, h int) int
pub fn span_parent(tree List<int>, h int) int
pub fn span_status(tree List<int>, h int) int
pub fn span_count(tree List<int>) int
pub fn span_format_log_line(tree List<int>, h int, trace_id Str, span_id Str, msg Str) Str
```

### `std.tz` (`stdlib/ace/asm/tz.at`)

> ACE standard library — pure-Auto zero-OS timezone, POSIX TZ DST, IANA aliases & strftime/strptime (PLAN-1243).

```auto
pub fn tz_fixed(offset_sec int, out List<int>) int
pub fn tz_parse_posix(tz_spec Str, out List<int>) int
pub fn tz_from_iana(name Str, out List<int>) int
pub fn tz_is_dst_utc(rule List<int>, y int, m int, d int, hh int, mm int, ss int) bool
pub fn tz_offset_at_utc(rule List<int>, y int, m int, d int, hh int, mm int, ss int) int
pub fn tz_utc_to_local(rule List<int>, utc_dt List<int>, out_local List<int>) int
pub fn tz_local_to_utc(rule List<int>, local_dt List<int>, out_utc List<int>) int
pub fn tz_format_rfc3339(dt List<int>) Str
pub fn tz_parse_rfc3339(s Str, out List<int>) int
pub fn tz_strftime(fmt Str, dt List<int>, abbr Str) Str
pub fn tz_strptime(s Str, fmt Str, out List<int>) int
```

### `std.unicode` (`stdlib/ace/asm/unicode.at`)

> GENERATED by scripts/gen_unicode_tables.py — DO NOT HAND-EDIT. Pinned Unicode Standard version: 16.0.0 (PLAN-1203).

```auto
pub fn unicode_version() Str
pub fn is_valid_scalar(cp int) bool
pub fn scalar_count(s Str) int
pub fn utf8_byte_len(s Str) int
pub fn str_to_codepoints(s Str, out List<int>) int
pub fn codepoints_to_utf8_bytes(cps List<int>, out List<int>) int
pub fn codepoints_to_str(cps List<int>) Str
pub fn is_unicode_whitespace(cp int) bool
pub fn is_unicode_digit(cp int) bool
pub fn is_unicode_letter(cp int) bool
pub fn is_unicode_alnum(cp int) bool
pub fn is_unicode_mark(cp int) bool
pub fn combining_class(cp int) int
pub fn to_lower_cp(cp int) int
pub fn to_upper_cp(cp int) int
pub fn case_fold_cp(cp int, out List<int>) int
pub fn case_fold_str(s Str) Str
pub fn case_eq_unicode(a Str, b Str) bool
pub fn normalize_nfd_cps(cps List<int>, out List<int>) int
pub fn normalize_nfc_cps(cps List<int>, out List<int>) int
pub fn normalize_nfd(s Str) Str
pub fn normalize_nfc(s Str) Str
pub fn is_nfd(s Str) bool
pub fn is_nfc(s Str) bool
```

### `std.url` (`stdlib/ace/asm/url.at`)

> ACE assembled stdlib URL module (PLAN-1184 T-02): Pure-Auto RFC 3986 URI / URI-reference parser, relative resolver,

```auto
pub fn URL_OK() int
pub fn URL_ERR_SYNTAX() int
pub fn URL_ERR_SCHEME() int
pub fn URL_ERR_HOST() int
pub fn URL_ERR_PORT() int
pub fn URL_ERR_PERCENT() int
pub fn URL_ERR_UTF8() int
pub fn url_encode(s Str) Str
pub fn url_encode_path_segment(s Str) Str
pub fn url_encode_query_component(s Str) Str
pub fn url_encode_form_component(s Str) Str
pub fn url_decode_bytes(s Str, plus_as_space bool) UrlDecodeBytesResult
pub fn url_decode(s Str) UrlDecodeResult
pub fn url_decode_form(s Str) UrlDecodeResult
pub fn url_parse(input Str) Url
pub fn url_parse_absolute(input Str) Url
pub fn url_authority(u Url) Str
pub fn url_request_target(u Url) Str
pub fn url_format(u Url) Str
pub fn url_effective_port(u Url) int
pub fn url_same_origin(a Url, b Url) bool
pub fn url_resolve(base Url, rel_str Str) Url
pub fn url_query_new() UrlQuery
pub fn url_query_add(q UrlQuery, key Str, value Str) UrlQuery
pub fn url_query_count(q UrlQuery) int
pub fn url_parse_query(q Str) UrlQuery
pub fn url_parse_form(q Str) UrlQuery
pub fn url_query_get(pairs UrlQuery, key Str) ?Str
pub fn url_query_get_all(pairs UrlQuery, key Str) List<Str>
pub fn url_encode_query_pairs(pairs UrlQuery) Str
pub fn url_encode_form_pairs(pairs UrlQuery) Str
pub fn url_join_path(a Str, b Str) Str
```

### `std.wcwidth` (`stdlib/ace/asm/wcwidth.at`)

> std.wcwidth — Pure Auto Unicode terminal display width (PLAN-1283 Wave 11-A)

```auto
pub fn wcwidth_cp(cp int) int
pub fn wcswidth_str(s Str) int
pub fn wcs_truncate(s Str, max_cols int) Str
pub fn wcs_pad_right(s Str, target_cols int) Str
```

### `std.wsframe` (`stdlib/ace/asm/wsframe.at`)

> ACE standard library — pure-Auto zero-OS RFC 6455 WebSocket handshake & framing (PLAN-1242).

```auto
pub fn WS_OP_CONT() int
pub fn WS_OP_TEXT() int
pub fn WS_OP_BINARY() int
pub fn WS_OP_CLOSE() int
pub fn WS_OP_PING() int
pub fn WS_OP_PONG() int
pub fn ws_accept_key(client_key Str) Str
pub fn ws_encode_frame(fin bool, opcode int, masked bool, mask_key List<int>, payload List<int>, out List<int>) int
pub fn ws_decode_frame(buf List<int>, off int, out_meta List<int>, out_payload List<int>) int
pub fn ws_is_valid_close_code(code int) bool
pub fn ws_encode_close(code int, reason Str, out List<int>) int
pub fn ws_close_code(payload List<int>) int
```

### `std.x509` (`stdlib/ace/asm/x509.at`)

> ACE assembled stdlib L3 Pure-Auto PEM / ASN.1 DER / X.509 v3 module (PLAN-1245): - PEM encode/decode (RFC 7468)

```auto
pub fn X509_OK() int
pub fn X509_ERR_INVALID_PEM() int
pub fn X509_ERR_INVALID_DER() int
pub fn X509_ERR_UNSUPPORTED() int
pub fn X509_ERR_VERIFY_FAILED() int
pub fn pem_encode(label Str, der List<int>) Str
pub fn pem_decode(pem_text Str, out_labels List<Str>, out_der List<int>) int
pub fn der_read_tlv(buf List<int>, pos int, out_hdr List<int>) int
pub fn der_decode_oid(buf List<int>, val_off int, val_len int) Str
pub fn der_read_int_hex(buf List<int>, val_off int, val_len int) Str
pub fn der_read_str(buf List<int>, val_off int, val_len int) Str
pub fn x509_parse_der(der List<int>, out_fields List<Str>, out_tbs_bounds List<int>, out_spki_pk List<int>, out_sig List<int>, out_sans List<Str>) int
pub fn x509_parse_pem(pem_text Str, out_fields List<Str>, out_tbs_bounds List<int>, out_spki_pk List<int>, out_sig List<int>, out_sans List<Str>) int
pub fn x509_verify_ed25519_self_signed(der List<int>) int
```

### `std.xml` (`stdlib/ace/asm/xml.at`)

> ACE assembled stdlib L3 module: std.xml (PLAN-1276, Wave 9-A). Streaming XML 1.0 event parser with namespace splitting, entity escape/unescape,

```auto
pub fn XML_OK() int
pub fn XML_ERR_SYNTAX() int
pub fn XML_ERR_UNCLOSED() int
pub fn XML_ERR_MISMATCH() int
pub fn XML_ERR_DEPTH() int
pub fn XML_EV_START() int
pub fn XML_EV_END() int
pub fn XML_EV_TEXT() int
pub fn XML_EV_COMMENT() int
pub fn XML_EV_PI() int
pub fn xml_parse_events(src Str, out_ev List<int>) int
pub fn xml_event_count(ev List<int>) int
pub fn xml_event_kind(ev List<int>, idx int) int
pub fn xml_event_name(ev List<int>, idx int) Str
pub fn xml_event_val(ev List<int>, idx int) Str
pub fn xml_ns_prefix(qname Str) Str
pub fn xml_local_name(qname Str) Str
pub fn xml_escape(s Str) Str
pub fn xml_unescape(s Str) Str
pub fn xml_attr_add(attrs_tbl List<int>, key Str, val Str) int
pub fn xml_format_element(tag_name Str, attrs_tbl List<int>, text Str) Str
```

### `std.yaml` (`stdlib/ace/asm/yaml.at`)

> ACE assembled stdlib L3 module: std.yaml (PLAN-1276, Wave 9-A). YAML 1.2 core subset parser/emitter: mappings, sequences, nested indentation,

```auto
pub fn YAML_OK() int
pub fn YAML_ERR_SYNTAX() int
pub fn YAML_ERR_INDENT() int
pub fn yaml_parse(src Str, out_tbl List<int>) int
pub fn yaml_count(tbl List<int>) int
pub fn yaml_has(tbl List<int>, path Str) bool
pub fn yaml_get(tbl List<int>, path Str) Str
pub fn yaml_get_int(tbl List<int>, path Str, fallback int) int
pub fn yaml_get_bool(tbl List<int>, path Str, fallback bool) bool
pub fn yaml_emit(tbl List<int>) Str
```

### `std.zipwrite` (`stdlib/ace/asm/zipwrite.at`)

> ACE assembled stdlib L3 Pure-Auto ZIP Writer (Method 0 Stored + Method 8 Deflated) (PLAN-1246). Interoperates with std.archive.zip_reader_open_bytes. Zero OS/platform imports.

```auto
pub fn ZIPW_OK() int
pub fn ZIPW_ERR_INVALID_ARG() int
pub fn ZIPW_ERR_UNSAFE_PATH() int
pub fn ZIPW_ERR_TOO_LARGE() int
pub fn zipw_new() List<int>
pub fn zipw_add_stored(zw List<int>, name Str, data List<int>) int
pub fn zipw_add_deflated(zw List<int>, name Str, data List<int>) int
pub fn zipw_finish(zw List<int>, out List<int>) int
```

### `std.zstd` (`stdlib/ace/asm/zstd.at`)

> ACE assembled stdlib L3 module: std.zstd (PLAN-1279, Wave 9-C). RFC 8878 Zstandard frame (`0xFD2FB528`) + Raw Block (type 0) & RLE Block (type 1)

```auto
pub fn ZSTD_OK() int
pub fn ZSTD_ERR_CORRUPT() int
pub fn ZSTD_ERR_UNSUPPORTED() int
pub fn ZSTD_ERR_OVERFLOW() int
pub fn zstd_is_valid_frame(src List<int>) bool
pub fn zstd_compress_frame(src List<int>, out List<int>) int
pub fn zstd_decompress_frame(src List<int>, max_out int, out List<int>) int
```

## 2. L1 系统与宿主服务模块（`stdlib/ace/sys/`）

### `std.atomic` (`stdlib/ace/sys/atomic.at`)

> ACE system library — hardware atomic slots, futex wait/wake & OS mutex (PLAN-1241). Opt-in via stdlib_thread_files(); requires CAP_ATOMIC ("platform.atomic").

```auto
pub fn ATOMIC_WAIT_WOKEN() int
pub fn ATOMIC_WAIT_MISMATCH() int
pub fn ATOMIC_ERR_TIMEOUT() int
pub fn atomic_new(init int) int
pub fn atomic_load(ah int) int
pub fn atomic_store(ah int, val int) int
pub fn atomic_swap(ah int, val int) int
pub fn atomic_cas(ah int, expected int, desired int) int
pub fn atomic_fetch_add(ah int, delta int) int
pub fn atomic_fetch_sub(ah int, delta int) int
pub fn atomic_wait(ah int, expected int, timeout_ms int) int
pub fn atomic_wake_one(ah int) int
pub fn atomic_wake_all(ah int) int
pub fn atomic_release(ah int) int
pub fn os_mutex_new() int
pub fn os_mutex_try_lock(mh int) bool
pub fn os_mutex_lock(mh int) int
pub fn os_mutex_lock_timeout(mh int, timeout_ms int) int
pub fn os_mutex_unlock(mh int) int
pub fn os_mutex_release(mh int) int
```

### `std.buffer` (`stdlib/ace/sys/buffer.at`)

> ACE system library — byte buffer module (PLAN-1147 T-03, ruling 2). Opaque byte-buffer handles over the platform ledger plus GENERATION-CHECKED

```auto
pub fn ERR_INVALID_HANDLE() int
pub fn ERR_WRONG_ORIGIN() int
pub fn ERR_OUT_OF_BOUNDS() int
pub fn ERR_ALREADY_RELEASED() int
pub fn ERR_INVALID_BYTE() int
pub fn ERR_STALE_RANGE() int
pub fn ERR_VARINT_TRUNCATED() int
pub fn ERR_VARINT_OVERFLOW() int
pub fn ERR_VARINT_OVERLONG() int
pub fn create(capacity int) int
pub fn capacity(h int) int
pub fn length(h int) int
pub fn cursor(h int) int
pub fn epoch(h int) int
pub fn set_cursor(h int, pos int) int
pub fn set_length(h int, n int) int
pub fn reset(h int) int
pub fn free(h int) int
pub fn read_u8(h int, off int) int
pub fn write_u8(h int, off int, v int) int
pub fn write_bytes(h int, off int, data List<int>) int
pub fn read_bytes(h int, off int, n int, out List<int>) int
pub fn get_u8(h int) int
pub fn put_u8(h int, v int) int
pub fn get_u16le(h int) int
pub fn get_u16be(h int) int
pub fn put_u16le(h int, v int) int
pub fn put_u16be(h int, v int) int
pub fn get_u32le(h int) i64
pub fn get_u32be(h int) i64
pub fn put_u32le(h int, v i64) int
pub fn put_u32be(h int, v i64) int
pub fn get_u64le(h int) i64
pub fn get_u64be(h int) i64
pub fn put_u64le(h int, v i64) int
pub fn put_u64be(h int, v i64) int
pub fn put_varint(h int, v i64) int
pub fn get_varint(h int) i64
pub fn range_open(h int, off int, n int) int
pub fn range_read_u8(h int, re int, off int, n int, i int) int
pub fn range_write_u8(h int, re int, off int, n int, i int, v int) int
pub fn range_read_bytes(h int, re int, off int, n int, out List<int>) int
pub fn range_write_bytes(h int, re int, off int, n int, data List<int>) int
```

### `std.bytestream` (`stdlib/ace/sys/bytestream.at`)

```auto
pub fn ERR_WOULD() int
pub fn ERR_TIMEOUT() int
pub fn ERR_STALLED() int
pub fn ERR_BAD_ARG() int
pub fn MAX_CHUNK() int
pub fn copy_stream(read_h int, write_h int, region int, chunk int, limit int) int
pub fn copy_stream_deadline(read_h int, write_h int, region int, chunk int, limit int, deadline_lo int, deadline_hi int) int
```

### `std.dl` (`stdlib/ace/sys/dl.at`)

> ACE system library — opt-in capability-gated dynamic library loader (PLAN-1243).

```auto
pub fn dl_open_lib(path Str) int
pub fn dl_find_sym(dh int, name Str) int
pub fn dl_call_0(sh int) int
pub fn dl_call_1(sh int, arg0 int) int
pub fn dl_close_lib(dh int) int
```

### `std.dns` (`stdlib/ace/sys/dns.at`)

> ACE system library — opt-in DNS resolution, socket options & TLS server seam (PLAN-1242).

```auto
pub fn DNS_ANY() int
pub fn DNS_IPV4() int
pub fn DNS_IPV6() int
pub fn SHUT_RD() int
pub fn SHUT_WR() int
pub fn SHUT_BOTH() int
pub fn dns_resolve(host Str, family_hint int) Str
pub fn tcp_set_nodelay(sh int, enable bool) int
pub fn tcp_set_reuseaddr(sh int, enable bool) int
pub fn tcp_shutdown(sh int, how int) int
pub fn tls_server_open(port int, cfg_spec Str) int
pub fn tls_server_port(lh int) int
pub fn tls_server_accept(lh int, timeout_ms int) int
pub fn tls_server_close(h int) int
```

### `std.env` (`stdlib/ace/sys/env.at`)

> ACE system library — env module (PLAN-973 T-02). Legacy contracts: get "" when unset, set/remove 0/-1. Windows is fully live

```auto
pub fn get(key Str) Str
pub fn get_or(key Str, default Str) Str
pub fn home_dir() Str
pub fn local_data_dir() Str
pub fn set(key Str, value Str) int
pub fn remove(key Str) int
```

### `std.file` (`stdlib/ace/sys/file.at`)

> ACE system library — File/path module (PLAN-973 T-02). The public API keeps the legacy sentinel contracts (read_text "" on error, write_text

```auto
pub fn exists(path Str) bool
pub fn is_dir(path Str) bool
pub fn is_read_only(path Str) bool
pub fn read_bytes(path Str) ?List<int>
pub fn read_bytes_or_empty(path Str) List<int>
pub fn read_bytes_len(path Str) int
pub fn read_text(path Str) Str
pub fn read_text_range(path Str, offset int, limit int) Str
pub fn dir_names(path Str) List<Str>
pub fn write_text(path Str, content Str) int
pub fn append_text(path Str, content Str) int
pub fn write_bytes(path Str, bytes List<int>) int
pub fn size(path Str) i64
pub fn mtime_ms(path Str) i64
pub fn delete(path Str) int
pub fn create_dir(path Str) int
pub fn remove_dir(path Str) int
pub fn rename(src Str, dst Str) int
pub fn replace_atomic(src Str, dst Str) int
pub fn copy_file(src Str, dst Str) int
```

### `std.filedigest` (`stdlib/ace/sys/filedigest.at`)

> ACE system library — Streaming file digests (PLAN-1186 T-04). Reads files in bounded 4096-byte chunks over platform file ports and

```auto
pub fn file_sha256_stream(path Str, max_bytes int) FileDigestResult
pub fn file_crc32_stream(path Str, max_bytes int) FileDigestResult
pub fn file_sha256(path Str) Str
```

### `std.fs` (`stdlib/ace/sys/fs.at`)

> ACE system library — Filesystem, path walk/glob, and exclusive temp resources (PLAN-1185). Pure Auto implementation over platform attrs/file/dir/entropy/env primitives.

```auto
pub fn classify_os_err(code int, raw int) Str
pub fn fs_metadata(path Str) FsMetadata
pub fn fs_metadata_json(path Str) Str
pub fn fs_dir_open(path Str) FsDirCursor
pub fn fs_dir_next(cur FsDirCursor) FsDirEntry
pub fn fs_dir_close(cur FsDirCursor) int
pub fn fs_read_dir_json(path Str) Str
pub fn fs_walk(root Str, max_depth int, max_entries int) FsWalkResult
pub fn fs_walk_files(root Str, max_depth int, max_entries int) FsWalkResult
pub fn fs_walk_count(res FsWalkResult) int
pub fn fs_walk_entry_kind(res FsWalkResult, idx int) Str
pub fn fs_walk_entry_rel(res FsWalkResult, idx int) Str
pub fn fs_walk_entry_path(res FsWalkResult, idx int) Str
pub fn fs_walk_json(res FsWalkResult) Str
pub fn fs_glob_validate_pattern(pattern Str) Str
pub fn fs_glob_match(pattern Str, rel_path Str) bool
pub fn fs_glob(root Str, pattern Str, max_depth int, max_entries int) FsWalkResult
pub fn fs_temp_base_dir() Str
pub fn fs_temp_file_create_at(path Str) FsTempFile
pub fn fs_temp_file_in(dir Str, prefix Str, max_retries int) FsTempFile
pub fn fs_temp_file_close(tf FsTempFile, keep bool) FsCloseResult
pub fn fs_temp_dir_create_at(path Str) FsTempDir
pub fn fs_temp_dir_in(dir Str, prefix Str, max_retries int) FsTempDir
pub fn fs_temp_dir_close(td FsTempDir, keep bool) FsCloseResult
pub fn mkdir_all(path Str) int
pub fn list_dir(path Str) List<Str>
pub fn is_binary(path Str) bool
```

### `std.fsx` (`stdlib/ace/sys/fsx.at`)

> ACE system library — opt-in advanced filesystem primitives (PLAN-1243).

```auto
pub fn LSTAT_MISSING() int
pub fn LSTAT_FILE() int
pub fn LSTAT_DIR() int
pub fn LSTAT_SYMLINK() int
pub fn hard_link(existing Str, link_path Str) int
pub fn symlink(target Str, link_path Str, is_dir bool) int
pub fn read_link(path Str) Str
pub fn lstat_kind(path Str) int
pub fn set_readonly(path Str, readonly bool) int
pub fn chmod_mode(path Str, mode int) int
pub fn set_mtime_epoch_ms(path Str, lo int, hi int) int
pub fn file_lock(fh int, exclusive bool, nonblocking bool) int
pub fn file_unlock(fh int) int
pub fn mmap_open_ro(path Str, max_len int) int
pub fn mmap_len(mh int) int
pub fn mmap_read_bytes(mh int, off int, len int, out List<int>) int
pub fn mmap_close(mh int) int
pub fn dir_watch_open(path Str) int
pub fn dir_watch_poll(wh int) Str
pub fn dir_watch_close(wh int) int
```

### `std.gzipfile` (`stdlib/ace/sys/gzipfile.at`)

> ACE system library — atomic gzip file compression & decompression (PLAN-1196). Thin wrapper over std.gzip + std.file:

```auto
pub fn gzip_compress_file(src_path Str, dest_path Str, max_bytes int) int
pub fn gzip_decompress_file(src_path Str, dest_path Str, max_bytes int) int
```

### `std.http` (`stdlib/ace/sys/http.at`)

```auto
pub fn download_deadline(url Str, path Str, timeout_ms int) int
pub fn download(url Str, path Str) bool
pub fn transfer_download(url Str, path Str, receipt int) int
pub fn transfer_wait(receipt int) int
pub fn download_resume(url Str, path Str, offset int) bool
pub fn upload(url Str, path Str, receipt int) int
```

### `std.httpclient` (`stdlib/ace/sys/httpclient.at`)

> ACE system library — Pure-Auto HTTP/1.1 streaming client (PLAN-1184 T-03). Composes `std.url`, `std.httpwire`, and the checked `net_tcp_*` /

```auto
pub fn HTTP_OK() int
pub fn HTTP_ERR_URL() int
pub fn HTTP_ERR_UNSUPPORTED_SCHEME() int
pub fn HTTP_ERR_INVALID_HEADER() int
pub fn HTTP_ERR_BAD_ARG() int
pub fn HTTP_ERR_TRANSPORT() int
pub fn HTTP_ERR_TIMEOUT() int
pub fn HTTP_ERR_PROTOCOL() int
pub fn HTTP_ERR_FRAMING() int
pub fn HTTP_ERR_TRUNCATED() int
pub fn HTTP_ERR_TOO_MANY_REDIRECTS() int
pub fn HTTP_ERR_BAD_REDIRECT() int
pub fn HTTP_ERR_BODY_LIMIT() int
pub fn HTTP_ERR_UPGRADE() int
pub fn HTTP_ERR_TLS_UNTRUSTED() int
pub fn HTTP_ERR_TLS_HOSTNAME() int
pub fn HTTP_ERR_TLS_TRUST() int
pub fn HTTP_ERR_TLS_HANDSHAKE() int
pub fn HTTP_ERR_CANCELLED() int
pub fn HTTP_DEFAULT_MAX_HEAD_BYTES() int
pub fn HTTP_DEFAULT_TIMEOUT_MS() int
pub fn http_request(method Str, url Str) HttpRequest
pub fn http_req_header(req HttpRequest, name Str, value Str) HttpRequest
pub fn http_req_body(req HttpRequest, data List<int>) HttpRequest
pub fn http_req_body_text(req HttpRequest, text Str) HttpRequest
pub fn http_req_timeout(req HttpRequest, ms int) HttpRequest
pub fn http_req_max_redirects(req HttpRequest, limit int) HttpRequest
pub fn http_req_max_head_bytes(req HttpRequest, limit int) HttpRequest
pub fn http_req_trust(req HttpRequest, trust Str) HttpRequest
pub fn http_header_count(headers HttpHeaders) int
pub fn http_header_get(headers HttpHeaders, key Str) ?Str
pub fn http_header_get_all(headers HttpHeaders, key Str) List<Str>
pub fn http_header_join(headers HttpHeaders, key Str) ?Str
pub fn http_body_cancel(body_handle int) int
pub fn http_body_close(body_handle int) int
pub fn http_body_stats(body_handle int) HttpBodyStats
pub fn http_body_read_into(body_handle int, dst_region int, off int, max_len int) int
pub fn http_body_read_all(body_handle int, max_bytes int) HttpBodyBytes
pub fn http_body_read_text(body_handle int, max_bytes int) HttpBodyText
pub fn http_send(req HttpRequest) HttpResponse
pub fn http_get(url Str) HttpResponse
pub fn http_get_bytes(url Str, timeout_ms int, max_bytes int) HttpBodyBytes
pub fn http_sse_next(body_handle int) HttpSseEvent
pub fn http_post_with_key(url Str, body Str, api_key Str, trust Str) HttpSyncResponse
pub fn http_post_bearer(url Str, body Str, token Str, trust Str) HttpSyncResponse
```

### `std.httpfile` (`stdlib/ace/sys/httpfile.at`)

```auto
pub fn ERR_HEAD_WINDOW() int
pub fn ERR_TRUNCATED() int
pub fn ERR_STATUS_NOT_OK() int
pub fn ERR_BODY_WRITE() int
pub fn download_to_staging(host Str, port int, request List<int>, staging Str, receipt int) int
pub fn err_class(code int) int
pub fn ERR_NOT_PARTIAL() int
pub fn ERR_BAD_RANGE() int
pub fn ERR_WEAK_RANGE_VALIDATOR() int
pub fn ERR_NO_RANGE_VALIDATOR() int
pub fn copy_prefix(src Str, dst Str, n int) int
pub fn resume_into_staging(host Str, port int, request List<int>, staging Str, offset int, receipt int) int
pub fn resume_checked(host Str, port int, request List<int>, staging Str, offset int, receipt int) int
pub fn ERR_UPLOAD_HEAD() int
pub fn ERR_UPLOAD_SOURCE() int
pub fn ERR_UPLOAD_STATUS() int
pub fn ERR_UPLOAD_RESPONSE_OVER() int
pub fn ERR_UPLOAD_SIZE() int
pub fn UPLOAD_CHUNK() int
pub fn UPLOAD_RESPONSE_CAP() int
pub fn receipt_finish(receipt int, class int, done int) int
pub fn upload_file(host Str, port int, path Str, head List<int>, part List<int>, tail List<int>, receipt int) int
pub fn download_to_staging_deadline(host Str, port int, request List<int>, staging Str, receipt int, dlo int, dhi int) int
```

### `std.httpserver` (`stdlib/ace/sys/httpserver.at`)

> ACE system library — minimal HTTP/1.1 server (PLAN-1195 T-05 / B3). Selectively assembled ONLY when `std.httpserver` is imported, so client-only

```auto
pub fn http_listen_open(port int) int
pub fn http_listen_port(lid int) int
pub fn http_listen_close(lid int) int
pub fn http_accept_request(lid int, timeout_ms int) HttpServerRequest
pub fn http_send_response(client_sock int, status int, content_type Str, body Str) int
pub fn http_send_keep_alive(client_sock int, status int, content_type Str, body Str) int
pub fn http_send_sse_chunk(client_sock int, event Str, data Str) int
pub fn http_ws_upgrade_response(client_sock int, accept_key Str) int
```

### `std.httpwire` (`stdlib/ace/sys/httpwire.at`)

```auto
pub fn ERR_STATUS() int
pub fn ERR_LENGTH() int
pub fn ERR_HEAD() int
pub fn head_end_of(region int, n int) int
pub fn status_of(region int, n int) int
pub fn content_length_of(region int, n int) int
pub fn chunked_of(region int, n int) int
pub fn if_range_state(region int, n int) int
pub fn content_range_start(region int, n int) int
pub fn ERR_HEADER_SYNTAX() int
pub fn ERR_CONFLICT_FRAMING() int
pub fn is_valid_method(s Str) bool
pub fn is_valid_header_name(s Str) bool
pub fn is_valid_header_value(s Str) bool
pub fn is_valid_request_target(s Str) bool
pub fn is_no_body_status(status int) bool
pub fn head_end_iter(region int, n int) int
pub fn parse_response_head(region int, n int, is_head_req bool) WireHead
```

### `std.info` (`stdlib/ace/sys/info.at`)

> ACE system library — opt-in host system info, exe path, env keys & local tz offset (PLAN-1243).

```auto
pub fn sys_os_name() Str
pub fn sys_arch_name() Str
pub fn sys_hostname() Str
pub fn current_exe_path() Str
pub fn env_list_keys() Str
pub fn sys_cpu_count() int
pub fn sys_page_size() int
pub fn sys_local_tz_offset_sec() int
```

### `std.io` (`stdlib/ace/sys/io.at`)

> ACE system library — io module (PLAN-1195 T-03). Controlled terminal read_line over platform.io.stdin (no platform.process dependency).

```auto
pub fn read_line() Str
```

### `std.ipc` (`stdlib/ace/sys/ipc.at`)

> ACE system library — opt-in local IPC (Unix Domain Socket / Named Pipe) (PLAN-1242). Requires CAP_NET_IPC ("platform.net.ipc").

```auto
pub fn ipc_listen(name Str) int
pub fn ipc_accept(lh int, timeout_ms int) int
pub fn ipc_connect(name Str, timeout_ms int) int
pub fn ipc_write_bytes(ih int, data List<int>) int
pub fn ipc_read_bytes(ih int, max_len int, timeout_ms int, out List<int>) int
pub fn ipc_close(ih int) int
```

### `std.netpoll` (`stdlib/ace/sys/netpoll.at`)

> ACE system library — opt-in OS socket readiness multiplexing (PLAN-1234).

```auto
pub fn POLL_READ() int
pub fn POLL_WRITE() int
pub fn POLL_ERR() int
pub fn POLL_HUP() int
pub fn netpoll_wait_batch(handles List<int>, events List<int>, out_revents List<int>, timeout_ms int) int
pub fn netpoll_wait_one(handle int, events int, timeout_ms int) int
```

### `std.path` (`stdlib/ace/sys/path.at`)

> ACE system library — path module (PLAN-973 T-02 + PLAN-1064 D-04).

```auto
pub fn is_sep(c char) bool
pub fn join(base Str, rest Str) Str
pub fn parent(path Str) Str
pub fn filename(path Str) Str
pub fn extension(path Str) Str
pub fn stem(path Str) Str
pub fn canonicalize(path Str) Str
pub fn canonical(path Str) Str
```

### `std.process` (`stdlib/ace/sys/process.at`)

> ACE system library — process module (PLAN-973 T-02). Legacy contracts: spawn WAITS and returns the child's exit code (-1 on spawn failure);

```auto
pub fn args() List<Str>
pub fn current_dir() Str
pub fn set_current_dir(path Str) int
pub fn spawn_wait_cps(cps List<int>, timeout_ms int) int
pub fn spawn5(prog Str, a1 Str, a2 Str, a3 Str, a4 Str, timeout_ms int) int
pub fn spawn_capture_counts5(prog Str, a1 Str, a2 Str, a3 Str, a4 Str) int
pub fn exit(code int) int
pub fn spawn_with_output(args_json Str) Str
pub fn shell_exec(cmd Str, timeout_ms int) Str
pub fn shell_capture_in_dir(dir Str, cmd Str) Str
pub fn shell_capture(cmd Str) Str
pub fn read_line() Str
pub fn child_spawn_piped_cps(cps List<int>) int
pub fn child_spawn_piped(prog Str, a1 Str, a2 Str, a3 Str, a4 Str) int
pub fn child_write_stdin(ph int, data List<int>) int
pub fn child_close_stdin(ph int) int
pub fn child_read_stdout(ph int, out List<int>, max_n int, timeout_ms int) int
pub fn child_read_stderr(ph int, out List<int>, max_n int, timeout_ms int) int
pub fn child_try_wait(ph int) int
pub fn child_wait(ph int, timeout_ms int) int
pub fn child_kill(ph int) int
pub fn child_release(ph int) int
pub fn child_wait_cancel(ph int, tree List<int>, scope_id int, poll_ms int, total_timeout_ms int) int
```

### `std.rand` (`stdlib/ace/sys/rand.at`)

> ACE system library — rand module (PLAN-973 T-02). The credential-grade surface only: secure_hex(n) = n CSPRNG bytes as 2n lowercase hex (the

```auto
pub fn last_error() Str
pub fn secure_hex(n int) Str
pub fn secure_bytes(n int, out List<int>) int
pub fn secure_u32_pair(out List<int>) int
```

### `std.signal` (`stdlib/ace/sys/signal.at`)

> ACE system library — signal module (PLAN-1233). Calls pf_signal_* via std.sysplat_sig (CAP_SIGNAL = "platform.signal") so

```auto
pub fn SIG_INT() int
pub fn SIG_TERM() int
pub fn signal_install(mask int) int
pub fn signal_poll() int
pub fn signal_has(mask int, sig int) bool
pub fn signal_raise_self(sig int) int
pub fn signal_bind_cancel(tree List<int>, scope_id int) int
```

### `std.sqlite` (`stdlib/ace/sys/sqlite.at`)

> ACE system library — opt-in capability-gated SQLite 3 database client (PLAN-1301). Backed by ace_std_sqlite (via stdlib-native on AV/AC/A2R) and sqlite3 (on A2PY).

```auto
pub fn SQLITE_OK() int
pub fn SQLITE_ROW() int
pub fn SQLITE_DONE() int
pub fn SQLITE_TYPE_INT() int
pub fn SQLITE_TYPE_FLOAT() int
pub fn SQLITE_TYPE_TEXT() int
pub fn SQLITE_TYPE_BLOB() int
pub fn SQLITE_TYPE_NULL() int
pub fn SQLITE_ERR_UNAVAILABLE() int
pub fn sqlite_open(path Str) int
pub fn sqlite_open_memory() int
pub fn sqlite_close(conn int) int
pub fn sqlite_exec(conn int, sql Str) int
pub fn sqlite_prepare(conn int, sql Str) int
pub fn sqlite_bind_int(stmt int, idx int, val int) int
pub fn sqlite_bind_text(stmt int, idx int, val Str) int
pub fn sqlite_bind_null(stmt int, idx int) int
pub fn sqlite_step(stmt int) int
pub fn sqlite_column_count(stmt int) int
pub fn sqlite_column_type(stmt int, col int) int
pub fn sqlite_column_int(stmt int, col int) int
pub fn sqlite_column_text(stmt int, col int) Str
pub fn sqlite_reset(stmt int) int
pub fn sqlite_finalize(stmt int) int
pub fn sqlite_last_error(conn int) Str
```

### `std.storage` (`stdlib/ace/sys/storage.at`)

> ACE system library — persistent atomic KV storage (`ACE-KV/1`, PLAN-1064 D-07 / T-KV). Wire format (`ACE-KV/1\n`):

```auto
pub fn kv_get(path Str, key Str) KVRead
pub fn get(path Str, key Str) KVRead
pub fn kv_set(path Str, key Str, value Str) int
pub fn set(path Str, key Str, value Str) int
pub fn kv_remove(path Str, key Str) int
pub fn remove(path Str, key Str) int
```

### `std.syscommon` (`stdlib/ace/sys/syscommon.at`)

> ACE system-library shared helpers (PLAN-973 T-02): OS-neutral pure-Auto utilities over the frozen platform ops and the 972 std set — UTF-8 byte

```auto
pub fn INNER() int
pub fn MID() int
pub fn min_i(a int, b int) int
pub fn max_i(a int, b int) int
pub fn advance_if(s Str, i int, n int) int
pub fn utf8_len(p int) int
pub fn byte_of(p int, k int) int
pub fn encode_into(s Str, region int, off int) int
pub fn combine64(hi int, lo int) i64
pub fn from_i64(v i64) Str
pub fn escape(s Str) Str
pub fn unescape(s Str) Str
pub fn str_bytes_len(s Str) int
pub fn read_region_bytes(region int, offset int, length int, out List<int>) int
pub fn decode_utf8_region(region int, offset int, length int) ?Str
pub fn ticks16() List<int>
pub fn ticks64() List<int>
pub fn json_escape(s Str) Str
pub fn parse_win32_cmdline(cmd Str) List<Str>
```

### `std.sysplat_atomic` (`stdlib/ace/sys/sysplat_atomic.at`)

> ACE system library — opt-in hardware atomic & futex platform shim (PLAN-1241). Kept in stdlib_thread_files() so CAP_ATOMIC ("platform.atomic") is only

```auto
pub fn pf_atomic_new(init int) int
pub fn pf_atomic_load(ah int) int
pub fn pf_atomic_store(ah int, val int) int
pub fn pf_atomic_swap(ah int, val int) int
pub fn pf_atomic_cas(ah int, expected int, desired int) int
pub fn pf_atomic_fetch_add(ah int, delta int) int
pub fn pf_atomic_wait(ah int, expected int, timeout_ms int) int
pub fn pf_atomic_wake(ah int, all int) int
pub fn pf_atomic_release(ah int) int
```

### `std.sysplat_dl` (`stdlib/ace/sys/sysplat_dl.at`)

> ACE system library — opt-in dynamic library platform shim (PLAN-1243). Isolated in stdlib_dl_files() so CAP_DL = "platform.dl" is NEVER required

```auto
pub fn pf_dl_open(path Str) int
pub fn pf_dl_sym(dh int, name Str) int
pub fn pf_dl_call(sh int, argc int, arg0 int) int
pub fn pf_dl_close(dh int) int
```

### `std.sysplat_fsx` (`stdlib/ace/sys/sysplat_fsx.at`)

> ACE system library — opt-in extended FS platform shim (PLAN-1243). Isolated so only std.fsx consumers inherit platform.file.advanced.

```auto
pub fn pf_fs_link_op(op int, a Str, b Str, reg int, max_len int) int
pub fn pf_fs_attr_op(op int, path Str, arg1 int, arg2 int) int
pub fn pf_fs_lock_op(fh int, op int, flags int) int
pub fn pf_fs_mmap_open(path Str, max_len int) int
pub fn pf_fs_mmap_ctrl(mh int, op int, reg int, off int, len int) int
pub fn pf_fs_watch_op(op int, path Str, wh int, reg int) int
```

### `std.sysplat_info` (`stdlib/ace/sys/sysplat_info.at`)

> ACE system library — opt-in host sys.info platform shim (PLAN-1243). Isolated so only std.info consumers inherit platform.sys.info.

```auto
pub fn pf_sys_info_str(kind int, reg int, max_len int) int
pub fn pf_sys_info_i32(kind int) int
```

### `std.sysplat_lnx` (`stdlib/ace/sys/sysplat_lnx.at`)

> ACE system library — Linux platform module (PLAN-973 T-02). Pure Auto wrappers over the frozen Linux-side platform ops: paths are raw bytes

```auto
pub fn buf_alloc(bytes int) int
pub fn buf_free(region int) int
pub fn OPEN_READ() int
pub fn OPEN_WRITE() int
pub fn OPEN_CREATE() int
pub fn OPEN_TRUNCATE() int
pub fn OPEN_EXCLUSIVE() int
pub fn OPEN_APPEND() int
pub fn pf_open(path Str, flags int) int
pub fn pf_read_some(h int, region int, off int, len int) int
pub fn pf_write_some(h int, region int, off int, len int) int
pub fn pf_read_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_write_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_deadline_add_lo(lo int, delta_ms int) int
pub fn pf_deadline_add_hi(lo int, hi int, delta_ms int) int
pub fn pf_seek_set(h int, pos i64) int
pub fn pf_seek_cur(h int, delta i64) int
pub fn pf_seek_end(h int, delta i64) int
pub fn pf_tell(h int) i64
pub fn pf_size(h int) i64
pub fn pf_size32(h int) int
pub fn pf_mtime_ms(h int) i64
pub fn pf_size_lo(h int) int
pub fn pf_size_hi(h int) int
pub fn pf_mtime_lo(h int) int
pub fn pf_mtime_hi(h int) int
pub fn pf_flush(h int) int
pub fn pf_close(h int) int
pub fn pf_stdin() int
pub fn pf_stdin_read_some(region int, off int, len int) int
pub fn pf_shell_prog() Str
pub fn pf_shell_flag() Str
pub fn pf_attrs(path Str) int
pub fn pf_delete(path Str) int
pub fn pf_mkdir(path Str) int
pub fn pf_rmdir(path Str) int
pub fn pf_replace(src Str, dst Str) int
pub fn utf16_len(cp int) int
pub fn stage_w16(s Str, region int, off int) int
pub fn pf_stage_register(path Str) int
pub fn pf_publish(src Str, dst Str, mode int) int
pub fn pf_env_set(name Str, value Str) int
pub fn pf_env_remove(name Str) int
pub fn pf_now_ms() i64
pub fn pf_mono_ms() i64
pub fn pf_sleep_ms(ms int) int
pub fn pf_rand_fill(region int, off int, len int) int
pub fn cps_to_argv_blob(cps List<int>) ?Str
pub fn pf_spawn_cps(cps List<int>, capture int) int
pub fn pf_spawn_in_dir_cps(cps List<int>, dir Str, capture int) int
pub fn pf_spawn(argv_blob Str, capture int) int
pub fn pf_pipe_read(ph int, which int, region int, off int, cap int, timeout_ms int) int
pub fn pf_wait(ph int, timeout_ms int) int
pub fn pf_release(ph int) int
pub fn pf_exit(code int) int
pub fn pf_chdir(path Str) int
pub fn pf_dir_names(path Str) List<Str>
pub fn pf_env_get_opt(key Str) ?Str
pub fn pf_home_dir() Str
pub fn pf_local_data_dir() Str
pub fn pf_canonical(path Str) Str
pub fn pf_current_dir() Str
pub fn pf_args() List<Str>
pub fn pf_dir_open(path Str) int
pub fn pf_dir_next_w16(dh int, nreg int, cap int) int
pub fn pf_dir_close(dh int) int
pub fn decode_w16_region(region int, off int, n_units int) ?Str
pub fn pf_decode_w16(reg int, off int, n int) ?Str
pub fn pf_temp_base_dir() Str
```

### `std.sysplat_lnx_proc` (`stdlib/ace/sys/sysplat_lnx_proc.at`)

> ACE system library — Linux piped-process spawn helper (PLAN-1233). Kept separate from sysplat_lnx.at to stay within MAX_TOTAL_HOST_IMPORTS = 64.

```auto
pub fn pf_spawn_piped_cps(cps List<int>) int
```

### `std.sysplat_mac` (`stdlib/ace/sys/sysplat_mac.at`)

> ACE system library — macOS (Darwin) platform module (PLAN-1257 T-02). Selected by `#in sys is current { Mac -> ... }` at assembly time.

```auto
pub fn buf_alloc(bytes int) int
pub fn buf_free(region int) int
pub fn OPEN_READ() int
pub fn OPEN_WRITE() int
pub fn OPEN_CREATE() int
pub fn OPEN_TRUNCATE() int
pub fn OPEN_EXCLUSIVE() int
pub fn OPEN_APPEND() int
pub fn pf_open(path Str, flags int) int
pub fn pf_read_some(h int, region int, off int, len int) int
pub fn pf_write_some(h int, region int, off int, len int) int
pub fn pf_read_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_write_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_deadline_add_lo(lo int, delta_ms int) int
pub fn pf_deadline_add_hi(lo int, hi int, delta_ms int) int
pub fn pf_seek_set(h int, pos i64) int
pub fn pf_seek_cur(h int, delta i64) int
pub fn pf_seek_end(h int, delta i64) int
pub fn pf_tell(h int) i64
pub fn pf_size(h int) i64
pub fn pf_size32(h int) int
pub fn pf_mtime_ms(h int) i64
pub fn pf_size_lo(h int) int
pub fn pf_size_hi(h int) int
pub fn pf_mtime_lo(h int) int
pub fn pf_mtime_hi(h int) int
pub fn pf_flush(h int) int
pub fn pf_close(h int) int
pub fn pf_stdin() int
pub fn pf_stdin_read_some(region int, off int, len int) int
pub fn pf_shell_prog() Str
pub fn pf_shell_flag() Str
pub fn pf_attrs(path Str) int
pub fn pf_delete(path Str) int
pub fn pf_mkdir(path Str) int
pub fn pf_rmdir(path Str) int
pub fn pf_replace(src Str, dst Str) int
pub fn utf16_len(cp int) int
pub fn stage_w16(s Str, region int, off int) int
pub fn pf_stage_register(path Str) int
pub fn pf_publish(src Str, dst Str, mode int) int
pub fn pf_env_set(name Str, value Str) int
pub fn pf_env_remove(name Str) int
pub fn pf_now_ms() i64
pub fn pf_mono_ms() i64
pub fn pf_sleep_ms(ms int) int
pub fn pf_rand_fill(region int, off int, len int) int
pub fn cps_to_argv_blob(cps List<int>) ?Str
pub fn pf_spawn_cps(cps List<int>, capture int) int
pub fn pf_spawn_in_dir_cps(cps List<int>, dir Str, capture int) int
pub fn pf_spawn(argv_blob Str, capture int) int
pub fn pf_pipe_read(ph int, which int, region int, off int, cap int, timeout_ms int) int
pub fn pf_wait(ph int, timeout_ms int) int
pub fn pf_release(ph int) int
pub fn pf_exit(code int) int
pub fn pf_chdir(path Str) int
pub fn pf_dir_names(path Str) List<Str>
pub fn pf_env_get_opt(key Str) ?Str
pub fn pf_home_dir() Str
pub fn pf_local_data_dir() Str
pub fn pf_canonical(path Str) Str
pub fn pf_current_dir() Str
pub fn pf_args() List<Str>
pub fn pf_dir_open(path Str) int
pub fn pf_dir_next_w16(dh int, nreg int, cap int) int
pub fn pf_dir_close(dh int) int
pub fn decode_w16_region(region int, off int, n_units int) ?Str
pub fn pf_decode_w16(reg int, off int, n int) ?Str
pub fn pf_temp_base_dir() Str
pub fn MAC_ERRNO_EINTR() int
pub fn MAC_ERRNO_EAGAIN() int
pub fn MAC_ERRNO_EPIPE() int
pub fn MAC_ERRNO_ECONNRESET() int
pub fn MAC_ERRNO_ETIMEDOUT() int
pub fn MAC_O_CREAT() int
pub fn MAC_O_TRUNC() int
pub fn MAC_O_APPEND() int
pub fn MAC_O_NONBLOCK() int
pub fn MAC_CLOCK_REALTIME() int
pub fn MAC_CLOCK_MONOTONIC() int
pub fn MAC_AF_INET() int
pub fn MAC_AF_INET6() int
pub fn MAC_SOCK_STREAM() int
pub fn MAC_SOCK_DGRAM() int
pub fn MAC_SOL_SOCKET() int
pub fn MAC_SO_REUSEADDR() int
pub fn MAC_EVFILT_READ() int
pub fn MAC_EVFILT_WRITE() int
pub fn MAC_EV_ADD() int
pub fn MAC_EV_DELETE() int
```

### `std.sysplat_mac_proc` (`stdlib/ace/sys/sysplat_mac_proc.at`)

> ACE system library — macOS (Darwin) piped-process & signal helper (PLAN-1257 T-02). Kept separate from sysplat_mac.at to stay within MAX_TOTAL_HOST_IMPORTS = 64.

```auto
pub fn pf_spawn_piped_cps(cps List<int>) int
pub fn MAC_SIGHUP() int
pub fn MAC_SIGINT() int
pub fn MAC_SIGQUIT() int
pub fn MAC_SIGKILL() int
pub fn MAC_SIGPIPE() int
pub fn MAC_SIGTERM() int
pub fn MAC_SIGCHLD() int
pub fn MAC_SIGUSR1() int
pub fn MAC_SIGUSR2() int
pub fn mac_wifexited(status int) bool
pub fn mac_wexitstatus(status int) int
pub fn mac_wifsignaled(status int) bool
pub fn mac_wtermsig(status int) int
```

### `std.sysplat_netpoll` (`stdlib/ace/sys/sysplat_netpoll.at`)

> ACE system library — opt-in network poll platform shim (PLAN-1234). Kept in stdlib_netpoll_files() so CAP_NET_READ ("platform.net.read") is

```auto
pub fn pf_net_poll_ready(region int, count int, timeout_ms int) int
```

### `std.sysplat_netx` (`stdlib/ace/sys/sysplat_netx.at`)

> ACE system library — opt-in extended network platform shim (PLAN-1242). Kept in stdlib_netx_files() so CAP_NET_UDP / CAP_NET_IPC / CAP_NET_DNS /

```auto
pub fn pf_net_udp_bind(addr Str, port int) int
pub fn pf_net_udp_send_to(uh int, peer Str, reg int, len int) int
pub fn pf_net_udp_recv_from(uh int, reg int, max_len int, timeout_ms int) int
pub fn pf_net_udp_ctrl(uh int, op int, val int) int
pub fn pf_net_ipc_open(mode int, name Str, timeout_ms int, flags int) int
pub fn pf_net_ipc_accept(lh int, timeout_ms int) int
pub fn pf_net_ipc_io(ih int, op int, reg int, off int, len int, timeout_ms int) int
pub fn pf_net_dns_resolve(family_hint int, host Str, reg int, max_len int) int
pub fn pf_net_sock_opt(sh int, op int, val int) int
pub fn pf_net_tls_srv_open(port int, cfg_spec Str, flags int, timeout_ms int) int
pub fn pf_net_tls_srv_io(h int, op int, reg int, off int, len int, timeout_ms int) int
```

### `std.sysplat_sig` (`stdlib/ace/sys/sysplat_sig.at`)

> ACE system library — signal platform shim (PLAN-1233). Kept in stdlib_signal_files() so CAP_SIGNAL ("platform.signal") is only

```auto
pub fn pf_signal_install(mask int) int
pub fn pf_signal_poll() int
pub fn pf_signal_raise_self(sig int) int
```

### `std.sysplat_sqlite` (`stdlib/ace/sys/sysplat_sqlite.at`)

> ACE system library — opt-in SQLite 3 platform shim (PLAN-1301). Isolated in stdlib_sqlite_files() so CAP_SQLITE = "platform.sqlite"

```auto
pub fn pf_sqlite_open(path Str) int
pub fn pf_sqlite_close(conn int) int
pub fn pf_sqlite_exec(conn int, sql Str) int
pub fn pf_sqlite_prepare(conn int, sql Str) int
pub fn pf_sqlite_bind_int(stmt int, idx int, val int) int
pub fn pf_sqlite_bind_text(val Str, stmt int, idx int) int
pub fn pf_sqlite_bind_null(stmt int, idx int) int
pub fn pf_sqlite_step(stmt int) int
pub fn pf_sqlite_column_count(stmt int) int
pub fn pf_sqlite_column_type(stmt int, col int) int
pub fn pf_sqlite_column_int(stmt int, col int) int
pub fn pf_sqlite_column_text_into(stmt int, col int, region int, off int, cap int) int
pub fn pf_sqlite_reset(stmt int) int
pub fn pf_sqlite_finalize(stmt int) int
pub fn pf_sqlite_last_error_into(conn int, region int, off int, cap int) int
```

### `std.sysplat_thread` (`stdlib/ace/sys/sysplat_thread.at`)

> ACE system library — opt-in OS thread platform shim (PLAN-1241). Kept in stdlib_thread_files() so CAP_THREAD ("platform.thread") is only

```auto
pub fn pf_thread_query(kind int) int
pub fn pf_thread_park_timeout(ms int) int
pub fn pf_thread_unpark(tid int) int
pub fn pf_thread_spawn_work(op_kind int, ah int, arg0 int, arg1 int) int
pub fn pf_thread_join(th int, timeout_ms int) int
pub fn pf_thread_is_finished(th int) int
pub fn pf_thread_release(th int) int
```

### `std.sysplat_win` (`stdlib/ace/sys/sysplat_win.at`)

> ACE system library — Windows platform module (PLAN-973 T-02). Pure Auto wrappers over the frozen Windows-side platform ops: paths/values stage

```auto
pub fn utf16_len(cp int) int
pub fn stage_w16(s Str, region int, off int) int
pub fn buf_alloc(bytes int) int
pub fn buf_free(region int) int
pub fn OPEN_READ() int
pub fn OPEN_WRITE() int
pub fn OPEN_CREATE() int
pub fn OPEN_TRUNCATE() int
pub fn OPEN_EXCLUSIVE() int
pub fn OPEN_APPEND() int
pub fn pf_open(path Str, flags int) int
pub fn pf_read_some(h int, region int, off int, len int) int
pub fn pf_write_some(h int, region int, off int, len int) int
pub fn pf_read_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_write_some_deadline(h int, region int, off int, len int, deadline_lo int, deadline_hi int) int
pub fn pf_deadline_add_lo(lo int, delta_ms int) int
pub fn pf_deadline_add_hi(lo int, hi int, delta_ms int) int
pub fn pf_seek_set(h int, pos i64) int
pub fn pf_seek_cur(h int, delta i64) int
pub fn pf_seek_end(h int, delta i64) int
pub fn pf_tell(h int) i64
pub fn pf_size(h int) i64
pub fn pf_size32(h int) int
pub fn pf_mtime_ms(h int) i64
pub fn pf_size_lo(h int) int
pub fn pf_size_hi(h int) int
pub fn pf_mtime_lo(h int) int
pub fn pf_mtime_hi(h int) int
pub fn pf_flush(h int) int
pub fn pf_close(h int) int
pub fn pf_stdin() int
pub fn pf_stdin_read_some(region int, off int, len int) int
pub fn pf_shell_prog() Str
pub fn pf_shell_flag() Str
pub fn pf_attrs(path Str) int
pub fn pf_delete(path Str) int
pub fn pf_mkdir(path Str) int
pub fn pf_rmdir(path Str) int
pub fn pf_stage_register(path Str) int
pub fn pf_publish(src Str, dst Str, mode int) int
pub fn pf_replace(src Str, dst Str) int
pub fn pf_env_set(name Str, value Str) int
pub fn pf_env_remove(name Str) int
pub fn pf_now_ms() i64
pub fn pf_mono_ms() i64
pub fn pf_sleep_ms(ms int) int
pub fn pf_rand_fill(region int, off int, len int) int
pub fn pf_spawn_cps(cps List<int>, capture int) int
pub fn pf_spawn_in_dir_cps(cps List<int>, dir Str, capture int) int
pub fn stage_cps(cps List<int>, i int, region int, units int) int
pub fn pf_pipe_read(ph int, which int, region int, off int, cap int, timeout_ms int) int
pub fn pf_wait(ph int, timeout_ms int) int
pub fn pf_release(ph int) int
pub fn pf_exit(code int) int
pub fn pf_chdir(path Str) int
pub fn decode_w16_region(region int, off int, n_units int) ?Str
pub fn pf_dir_open(path Str) int
pub fn pf_dir_next_w16(dh int, nreg int, cap int) int
pub fn pf_dir_close(dh int) int
pub fn pf_decode_w16(reg int, off int, n int) ?Str
pub fn pf_temp_base_dir() Str
pub fn pf_dir_names(path Str) List<Str>
pub fn pf_env_get_opt(key Str) ?Str
pub fn pf_home_dir() Str
pub fn pf_local_data_dir() Str
pub fn pf_canonical(path Str) Str
pub fn pf_current_dir() Str
pub fn pf_args() List<Str>
```

### `std.sysplat_win_proc` (`stdlib/ace/sys/sysplat_win_proc.at`)

> ACE system library — Windows piped-process spawn helper (PLAN-1233). Kept separate from sysplat_win.at to stay within MAX_TOTAL_HOST_IMPORTS = 64.

```auto
pub fn pf_spawn_piped_cps(cps List<int>) int
```

### `std.thread` (`stdlib/ace/sys/thread.at`)

> ACE system library — OS threads, park/unpark & bounded worker handles (PLAN-1241). Opt-in via stdlib_thread_files(); requires CAP_THREAD ("platform.thread").

```auto
pub fn WORK_ATOMIC_INC() int
pub fn WORK_ATOMIC_DELAY_WAKE_ONE() int
pub fn WORK_ATOMIC_DELAY_WAKE_ALL() int
pub fn WORK_UNPARK_TID() int
pub fn WORK_MUTEX_INC() int
pub fn current_id() int
pub fn available_parallelism() int
pub fn yield_now() int
pub fn park_timeout(ms int) int
pub fn unpark(tid int) int
pub fn spawn_atomic_inc(ah int, count int, yield_every int) int
pub fn spawn_atomic_wake(ah int, new_val int, delay_ms int, wake_all bool) int
pub fn spawn_unpark(tid int, delay_ms int) int
pub fn spawn_mutex_inc(mh int, counter_ah int, count int) int
pub fn join(th int, timeout_ms int) int
pub fn is_finished(th int) bool
pub fn release(th int) int
pub fn join_cancel(th int, tree List<int>, scope_id int, poll_ms int, total_timeout_ms int) int
```

### `std.time` (`stdlib/ace/sys/time.at`)

> ACE system library — time module (PLAN-973 T-02). now_ms/now_sec are i64 epoch values (the lo/hi platform pair composed in Auto); sleep_ms

```auto
pub fn now_ms() i64
pub fn now_sec() i64
pub fn mono_ms() i64
pub fn sleep_ms(ms int) int
pub fn now() Str
pub fn now_rfc3339_utc() Str
```

### `std.tty` (`stdlib/ace/sys/tty.at`)

> ACE system library — TTY inspection & raw-mode module (PLAN-1233).

```auto
pub fn STREAM_STDIN() int
pub fn STREAM_STDOUT() int
pub fn STREAM_STDERR() int
pub fn TTY_ERR_NOT_A_TTY() int
pub fn is_tty(stream int) bool
pub fn tty_cols(stream int) int
pub fn tty_rows(stream int) int
pub fn tty_enter_raw() int
pub fn tty_exit_raw() int
pub fn tty_supports_color(stream int) bool
```

### `std.udp` (`stdlib/ace/sys/udp.at`)

> ACE system library — opt-in IPv4/IPv6 UDP sockets (PLAN-1242). Requires CAP_NET_UDP ("platform.net.udp").

```auto
pub fn udp_bind(addr Str, port int) int
pub fn udp_local_port(uh int) int
pub fn udp_set_reuseaddr(uh int, enable bool) int
pub fn udp_set_broadcast(uh int, enable bool) int
pub fn udp_close(uh int) int
pub fn udp_send_bytes(uh int, peer Str, data List<int>) int
pub fn udp_recv_bytes(uh int, max_len int, timeout_ms int, out_data List<int>, out_peer_port List<int>) Str
```

### `std.zip` (`stdlib/ace/sys/zip.at`)

> ACE system library — pure-Auto ZIP container (PLAN-1064 D-08 / T-04). Supported formats:

```auto
pub fn list_json(zip_path Str) Str
pub fn read_text(zip_path Str, entry_name Str, max_bytes int) Str
pub fn extract_entry(zip_path Str, entry_name Str, dest_path Str, max_bytes int) int
pub fn zip_writer_new() List<int>
pub fn zip_writer_add_stored_bytes(w List<int>, entry_name Str, data List<int>) int
pub fn zip_writer_add_stored_text(w List<int>, entry_name Str, text Str) int
pub fn zip_writer_finish_bytes(w List<int>, out List<int>) int
pub fn zip_writer_write_file(w List<int>, dest_path Str) int
```

## 3. L1 AV/C 原生 Provider 骨架（`stdlib/ace/avc/`）

### `avc/atomic` (`stdlib/ace/avc/atomic.at`)

> PLAN-1289 T-02: AV/C stdlib `atomic` contract face (public API record).

_（无公开导出函数）_

### `avc/atomic` (`stdlib/ace/avc/atomic.c.at`)

> PLAN-1289 T-02: AV/C `atomic` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_atomic_new(const uint8_t* data, uint64_t len, int32_t init)
int avc_atomic_load(const uint8_t* data, uint64_t len, int32_t slot)
int avc_atomic_store(const uint8_t* data, uint64_t len, int32_t val)
int avc_atomic_fetch_add(const uint8_t* data, uint64_t len, int32_t delta)
int avc_atomic_cas(const uint8_t* data, uint64_t len, int32_t desired)
int avc_atomic_release(const uint8_t* data, uint64_t len, int32_t slot)
```

### `avc/dl` (`stdlib/ace/avc/dl.at`)

> PLAN-1257 T-03: AV/C `dl` contract face (self dynamic library handle probe).

_（无公开导出函数）_

### `avc/dl` (`stdlib/ace/avc/dl.c.at`)

> PLAN-1257 T-03: AV/C `dl` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_dl_self_open_ok(const uint8_t* data, uint64_t len)
```

### `avc/dns` (`stdlib/ace/avc/dns.at`)

> PLAN-1257 T-03: AV/C `dns` contract face (getaddrinfo localhost probe).

_（无公开导出函数）_

### `avc/dns` (`stdlib/ace/avc/dns.c.at`)

> PLAN-1257 T-03: AV/C `dns` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_dns_localhost_ok(const uint8_t* data, uint64_t len)
```

### `avc/env` (`stdlib/ace/avc/env.at`)

> PLAN-1247 T-02: AV/C `env` contract face. Sentinels match `stdlib/ace/avrs/env.at`:

_（无公开导出函数）_

### `avc/env` (`stdlib/ace/avc/env.c.at`)

> PLAN-1247 T-02: AV/C `env` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
bool avc_env_has(const uint8_t* data, uint64_t len)
int avc_env_get_len(const uint8_t* data, uint64_t len)
int avc_env_get_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_env_set(const uint8_t* data, uint64_t len)
int avc_env_remove(const uint8_t* data, uint64_t len)
```

### `avc/fs` (`stdlib/ace/avc/fs.at`)

> PLAN-1219 T-03: the AV/C stdlib `fs` contract face (public API record). Sentinels match `std.ffi_frame` / `stdlib/ace/avrs/file.at`:

_（无公开导出函数）_

### `avc/fs` (`stdlib/ace/avc/fs.c.at`)

> PLAN-1219 T-03: AV/C `fs` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_file_write_byte(const uint8_t* data, uint64_t len, int32_t byte)
int avc_file_append_byte(const uint8_t* data, uint64_t len, int32_t byte)
int avc_file_read_len(const uint8_t* data, uint64_t len)
int avc_file_read_byte(const uint8_t* data, uint64_t len, int32_t idx)
bool avc_file_exists(const uint8_t* data, uint64_t len)
int avc_file_remove(const uint8_t* data, uint64_t len)
int avc_file_open(const uint8_t* data, uint64_t len, int32_t mode)
int avc_file_write(const uint8_t* data, uint64_t len, int32_t handle)
int avc_file_read_chunk(const uint8_t* data, uint64_t len, int32_t handle)
int avc_file_read_buf_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_file_seek(const uint8_t* data, uint64_t len, int32_t handle)
int avc_file_flush(const uint8_t* data, uint64_t len, int32_t handle)
int avc_file_close(const uint8_t* data, uint64_t len, int32_t handle)
int avc_file_rename(const uint8_t* data, uint64_t len)
int avc_file_rename2(const uint8_t* src_data, uint64_t src_len, const uint8_t* dst_data, uint64_t dst_len)
int32_t avc_file_read_str(const uint8_t* data, uint64_t len, AceOwnedBuf* out)
int avc_file_write_bytes(const uint8_t* path_data, uint64_t path_len, const ace_byte_t* bytes_data, uint64_t bytes_len)
int32_t avc_file_read_bytes(const uint8_t* data, uint64_t len, AceOwnedBuf* out)
```

### `avc/fsx` (`stdlib/ace/avc/fsx.at`)

> PLAN-1289 T-02: AV/C stdlib `fsx` contract face (public API record). Sentinels: 0=missing, 1=file, 2=dir, 3=symlink; -2=empty, -7=NUL, -8=OS error, -9=overlong.

_（无公开导出函数）_

### `avc/fsx` (`stdlib/ace/avc/fsx.c.at`)

> PLAN-1289 T-02: AV/C `fsx` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_fsx_lstat_kind(const uint8_t* data, uint64_t len)
int avc_fsx_set_readonly(const uint8_t* data, uint64_t len, int32_t ro)
int avc_fsx_hard_link(const uint8_t* data, uint64_t len)
```

### `avc/http` (`stdlib/ace/avc/http.at`)

> PLAN-1291 T-02: AV/C stdlib `http` contract face.

_（无公开导出函数）_

### `avc/http` (`stdlib/ace/avc/http.c.at`)

> PLAN-1291 T-02: AV/C `http` C provider fragment (loopback HTTP/1.1 Server + Client). --- HEADER ---

```auto
int avc_http_loopback_get_status(const uint8_t* data, uint64_t len)
```

### `avc/info` (`stdlib/ace/avc/info.at`)

> PLAN-1289 T-02: AV/C stdlib `info` contract face (public API record).

_（无公开导出函数）_

### `avc/info` (`stdlib/ace/avc/info.c.at`)

> PLAN-1289 T-02: AV/C `info` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_info_cpu_count(const uint8_t* data, uint64_t len)
int avc_info_page_size(const uint8_t* data, uint64_t len)
int avc_info_os_kind(const uint8_t* data, uint64_t len)
```

### `avc/io` (`stdlib/ace/avc/io.at`)

> PLAN-1247 T-02: AV/C `io` contract face (directory & path inspection). PLAN-1302 T-02: Directory entry count (excluding '.' and '..').

_（无公开导出函数）_

### `avc/io` (`stdlib/ace/avc/io.c.at`)

> PLAN-1247 T-02: AV/C `io` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_io_mkdir(const uint8_t* data, uint64_t len)
int avc_io_rmdir(const uint8_t* data, uint64_t len)
bool avc_io_is_dir(const uint8_t* data, uint64_t len)
int avc_io_dir_count(const uint8_t* data, uint64_t len)
```

### `avc/ipc` (`stdlib/ace/avc/ipc.at`)

> PLAN-1257 T-03: AV/C `ipc` contract face (anonymous pipe roundtrip).

_（无公开导出函数）_

### `avc/ipc` (`stdlib/ace/avc/ipc.c.at`)

> PLAN-1257 T-03: AV/C `ipc` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_ipc_pipe_roundtrip(const uint8_t* data, uint64_t len, int32_t val)
```

### `avc/net` (`stdlib/ace/avc/net.at`)

> PLAN-1247 T-02: AV/C `net` contract face (IPv4 parsing & OS socket connect probe). PLAN-1302 T-02: Practical handle-based TCP sockets.

_（无公开导出函数）_

### `avc/net` (`stdlib/ace/avc/net.c.at`)

> PLAN-1247 T-02: AV/C `net` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
bool avc_net_parse_ipv4_ok(const uint8_t* data, uint64_t len)
int avc_net_ipv4_octet(const uint8_t* data, uint64_t len, int32_t idx)
int avc_net_tcp_probe_closed(const uint8_t* data, uint64_t len, int32_t port)
int avc_net_tcp_listen(const uint8_t* data, uint64_t len)
int avc_net_tcp_local_port(const uint8_t* data, uint64_t len, int32_t listener_handle)
int avc_net_tcp_connect(const uint8_t* data, uint64_t len, int32_t port)
int avc_net_tcp_accept(const uint8_t* data, uint64_t len, int32_t listener_handle)
int avc_net_tcp_write(const uint8_t* data, uint64_t len, int32_t stream_handle)
int avc_net_tcp_read_chunk(const uint8_t* data, uint64_t len, int32_t stream_handle)
int avc_net_tcp_read_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_net_tcp_close(const uint8_t* data, uint64_t len, int32_t stream_handle)
int avc_net_tcp_listener_close(const uint8_t* data, uint64_t len, int32_t listener_handle)
```

### `avc/netpoll` (`stdlib/ace/avc/netpoll.at`)

> PLAN-1291 T-02: AV/C stdlib `netpoll` contract face.

_（无公开导出函数）_

### `avc/netpoll` (`stdlib/ace/avc/netpoll.c.at`)

> PLAN-1291 T-02: AV/C `netpoll` C provider fragment (Windows WSAPoll + POSIX poll). --- HEADER ---

```auto
int avc_netpoll_flag_read(const uint8_t* data, uint64_t len)
int avc_netpoll_flag_write(const uint8_t* data, uint64_t len)
int avc_netpoll_loopback_ready(const uint8_t* data, uint64_t len, int32_t timeout_ms)
```

### `avc/process` (`stdlib/ace/avc/process.at`)

> PLAN-1219 T-03: the AV/C stdlib `process` contract face (public API record). Sentinels: -2 = empty name, -7 = invalid env name (NUL or '='), -9 = overlong,

_（无公开导出函数）_

### `avc/process` (`stdlib/ace/avc/process.c.at`)

> PLAN-1219 T-03: AV/C `process` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_proc_pid(const uint8_t* data, uint64_t len)
int avc_proc_env_len(const uint8_t* data, uint64_t len)
bool avc_proc_env_has(const uint8_t* data, uint64_t len)
int avc_proc_cwd_len(const uint8_t* data, uint64_t len)
int avc_proc_exit_normalize(const uint8_t* data, uint64_t len, int32_t code)
int avc_proc_pipe_capture_len(const uint8_t* data, uint64_t len)
int avc_proc_cwd_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_proc_run_capture(const uint8_t* data, uint64_t len)
int avc_proc_capture_len(const uint8_t* data, uint64_t len)
int avc_proc_capture_byte(const uint8_t* data, uint64_t len, int32_t idx)
```

### `avc/rand` (`stdlib/ace/avc/rand.at`)

> PLAN-1247 T-02: AV/C `rand` contract face (OS entropy / CSPRNG).

_（无公开导出函数）_

### `avc/rand` (`stdlib/ace/avc/rand.c.at`)

> PLAN-1247 T-02: AV/C `rand` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_rand_u31(const uint8_t* data, uint64_t len)
int avc_rand_range(const uint8_t* data, uint64_t len, int32_t bound)
```

### `avc/signal` (`stdlib/ace/avc/signal.at`)

> PLAN-1289 T-02: AV/C stdlib `signal` contract face (public API record).

_（无公开导出函数）_

### `avc/signal` (`stdlib/ace/avc/signal.c.at`)

> PLAN-1289 T-02: AV/C `signal` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_signal_install_sigint(const uint8_t* data, uint64_t len)
int avc_signal_pending_sigint(const uint8_t* data, uint64_t len)
int avc_signal_reset_sigint(const uint8_t* data, uint64_t len)
```

### `avc/sqlite_c` (`stdlib/ace/avc/sqlite_c.at`)

> PLAN-1285 / PLAN-1301: AV/C SQLite C-FFI contract face backed by real `ace_std_sqlite.dll`. Legacy single-handle compat + multi-handle parameterized API.

_（无公开导出函数）_

### `avc/sqlite_c` (`stdlib/ace/avc/sqlite_c.c.at`)

> PLAN-1301: AV/C SQLite C-FFI provider fragment backed by real `ace_std_sqlite` via stdlib-native. --- HEADER ---

```auto
int avc_sqlite_open(const uint8_t* data, uint64_t len)
int avc_sqlite_exec(const uint8_t* data, uint64_t len)
int avc_sqlite_query_i32(const uint8_t* data, uint64_t len)
int avc_sqlite_close(const uint8_t* data, uint64_t len)
int avc_sqlite_abi_version(const uint8_t* data, uint64_t len)
int avc_sqlite_open_handle(const uint8_t* data, uint64_t len)
int avc_sqlite_close_handle(const uint8_t* data, uint64_t len, int32_t conn)
int avc_sqlite_exec_on(const uint8_t* data, uint64_t len, int32_t conn)
int avc_sqlite_prepare(const uint8_t* data, uint64_t len, int32_t conn)
int avc_sqlite_bind_int(const uint8_t* data, uint64_t len, int32_t stmt)
int avc_sqlite_bind_text(const uint8_t* data, uint64_t len, int32_t stmt)
int avc_sqlite_step(const uint8_t* data, uint64_t len, int32_t stmt)
int avc_sqlite_column_int(const uint8_t* data, uint64_t len, int32_t stmt)
int avc_sqlite_column_text_len(const uint8_t* data, uint64_t len, int32_t stmt)
int avc_sqlite_column_text_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_sqlite_finalize(const uint8_t* data, uint64_t len, int32_t stmt)
```

### `avc/thread` (`stdlib/ace/avc/thread.at`)

> PLAN-1257 T-03: AV/C `thread` contract face (CPU count, yield, sleep).

_（无公开导出函数）_

### `avc/thread` (`stdlib/ace/avc/thread.c.at`)

> PLAN-1257 T-03: AV/C `thread` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_thread_cpu_count(const uint8_t* data, uint64_t len)
int avc_thread_yield_now(const uint8_t* data, uint64_t len)
int avc_thread_sleep_ms(const uint8_t* data, uint64_t len, int32_t ms)
```

### `avc/time` (`stdlib/ace/avc/time.at`)

> PLAN-1219 T-03: the AV/C stdlib `time` contract face (public API record). Monotonic and Unix-epoch millisecond timestamps split into (lo, hi) 32-bit

_（无公开导出函数）_

### `avc/time` (`stdlib/ace/avc/time.c.at`)

> PLAN-1219 T-03: AV/C `time` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_time_mono_ms_lo(const uint8_t* data, uint64_t len)
int avc_time_mono_ms_hi(const uint8_t* data, uint64_t len)
int avc_time_unix_ms_lo(const uint8_t* data, uint64_t len)
int avc_time_unix_ms_hi(const uint8_t* data, uint64_t len)
```

### `avc/tls` (`stdlib/ace/avc/tls.at`)

> PLAN-1301: AV/C TLS C-FFI contract face backed by `ace_tls_stream_provider` via stdlib-native.

_（无公开导出函数）_

### `avc/tls` (`stdlib/ace/avc/tls.c.at`)

> PLAN-1301: AV/C TLS C-FFI provider fragment backed by `ace_tls_stream_provider` via stdlib-native. --- HEADER ---

```auto
int avc_tls_abi_version(const uint8_t* data, uint64_t len)
int avc_tls_connect(const uint8_t* data, uint64_t len, int32_t deadline_ms)
int avc_tls_write(const uint8_t* data, uint64_t len, int32_t sid)
int avc_tls_read_len(const uint8_t* data, uint64_t len, int32_t sid)
int avc_tls_read_byte(const uint8_t* data, uint64_t len, int32_t idx)
int avc_tls_close(const uint8_t* data, uint64_t len, int32_t sid)
```

### `avc/tty` (`stdlib/ace/avc/tty.at`)

> PLAN-1289 T-02: AV/C stdlib `tty` contract face (public API record).

_（无公开导出函数）_

### `avc/tty` (`stdlib/ace/avc/tty.c.at`)

> PLAN-1289 T-02: AV/C `tty` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_tty_is_tty(const uint8_t* data, uint64_t len, int32_t fd)
int avc_tty_cols(const uint8_t* data, uint64_t len, int32_t fd)
```

### `avc/udp` (`stdlib/ace/avc/udp.at`)

> PLAN-1257 T-03: AV/C `udp` contract face (loopback datagram probe).

_（无公开导出函数）_

### `avc/udp` (`stdlib/ace/avc/udp.c.at`)

> PLAN-1257 T-03: AV/C `udp` C provider fragment (Windows + POSIX). --- HEADER ---

```auto
int avc_udp_loopback_probe(const uint8_t* data, uint64_t len, int32_t port)
```
