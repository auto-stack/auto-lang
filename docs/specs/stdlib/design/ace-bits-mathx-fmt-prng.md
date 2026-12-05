# ACE L0 位运算、扩展数学、浮点格式化与零 OS PRNG/UUID 规范（PLAN-1236）

> 路径：共享纯 Auto `stdlib/ace/asm/{bits,mathx,fmt,prng}.at`（零 OS 导入）
> 状态：active（PLAN-1236 交付）

## 1. `std.bits`（`stdlib/ace/asm/bits.at`）

- **16/32 位位运算**：`bit_and16`/`bit_or16`/`bit_xor16`/`bit_not16`/`shl16`/`shr16`/`popcount16`/`popcount_u32`/`clz16`/`clz_u32`/`ctz16`/`ctz_u32`/`rotl_u32_{hi,lo}`/`rotr_u32_{hi,lo}`（纯 `i32` `(hi16, lo16)` 无符号算术）。
- **溢出与饱和算术**：`checked_{add,sub,mul}_i32`（返回 `?int`）、`saturating_{add,sub}_i32`、`clamp_i32`。
- **大小端与变长编解码**：`read_u16_{le,be}`、`write_u16_{le,be}`、`read_u32_{le,be}_pair`、`write_u32_{le,be}`、`encode_uleb128`/`decode_uleb128`、`zigzag_{encode,decode}_i32`。

## 2. `std.mathx`（`stdlib/ace/asm/mathx.at`）

正交扩展数学模块（不修改冻结的 `stdlib/ace/asm/math.at`）：
- **常量与舍入**：`MATH_{PI,TAU,E,LN2,LN10,SQRT2}`、`min_f`/`max_f`/`clamp_f`/`lerp_f`/`trunc_f`/`floor_f`/`ceil_f`/`round_f`/`fract_f`/`fmod_f`/`hypot_f`。
- **初等超越函数**：`exp_f`/`exp2_f`/`ln_f`/`log2_f`/`log10_f`/`tan_f`/`atan_f`/`atan2_f`/`asin_f`/`acos_f`/`sinh_f`/`cosh_f`/`tanh_f`（受检除零保护，不构造 NaN）。
- **整数辅助**：`gcd_i32`、`lcm_i32`（`?int`）、`isqrt_i32`、`ipow_i32`（`?int`）。

## 3. `std.fmt`（`stdlib/ace/asm/fmt.at`）

- **浮点文本互转**：`format_f64(x, prec)`（`0 <= prec <= 9` 四舍五入）、`parse_f64(s) ?double`（支持符号、小数点与 `e`/`E` 科学计数法）。
- **进制、填充与模板**：`format_hex_u16`/`format_hex_u32`/`format_bin_u16`/`pad_left`/`pad_right`/`format_template`（支持 `{0}`..`{n}` 与 `{{`/`}}` 转义）。

## 4. `std.prng`（`stdlib/ace/asm/prng.at`）

- **零 OS 确定性 PRNG**：`prng_new(seed_hi, seed_lo)`（`[hi16, lo16]` Xorshift32）、`prng_next_u32`/`prng_next_u31`/`prng_next_range`/`prng_next_bool`/`prng_fill_bytes`/`prng_shuffle_i32`。
- **RFC 9562 UUID v4/v7**：`uuid_v4_from_bytes`/`uuid_v7_from_ms_and_bytes`/`uuid_format`/`uuid_parse`/`uuid_is_valid`/`uuid_version`（同时兼容 `std.prng` 确定性字节与 `std.rand.secure_bytes` OS 熵字节）。

## 5. 验证指针

- `experimental/ace/crates/av/tests/cases/bits_mathx_fmt_prng_1236.rs`
- `cargo t ace-stdlib ace-a2x`
