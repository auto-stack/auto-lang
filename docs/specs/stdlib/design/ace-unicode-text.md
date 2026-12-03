---
spec_id: ace-unicode-text
title: ACE 钉版 Unicode 16.0.0 文本核心（std.unicode）
status: active
plan: PLAN-1203
updated_at: 2026-12-03
---

# ACE 钉版 Unicode 16.0.0 文本核心

## 1. 模块与数据来源

- `std.unicode`（`stdlib/ace/asm/unicode.at`，纯 Auto 装配集 `stdlib_assembled_files`）由离线生成器 `scripts/gen_unicode_tables.py` 基于 Python `unicodedata` **`16.0.0`** 确定性生成，纯 `i32` 算术，无 OS 或外部 C/Rust 运行时依赖。
- `std.char`（`stdlib/ace/asm/char.at`）保持既有 ASCII 兼容谓词与 `to_upper_ascii` / `to_lower_ascii` 语义不变。

## 2. 标量与 UTF-8 字节边界

- `unicode_version() Str`：返回钉版版本号 `"16.0.0"`。
- `is_valid_scalar(cp int) bool`：接受 `0..=0x10FFFF` 且排除代理项 `0xD800..=0xDFFF`。
- `scalar_count(s Str) int`：返回 Unicode 标量数（与 `utf8_byte_len(s Str) int` 明确区分）。
- `str_to_codepoints` / `codepoints_to_utf8_bytes` / `codepoints_to_str`：非法标量由 `codepoints_to_utf8_bytes` 返回 `-1` 并清空 `out`。

## 3. 分类与组合类

- `is_unicode_whitespace(cp)`：全 Unicode `White_Space` 区间。
- `is_unicode_digit(cp)`：全 Unicode `Nd` 十进制数字区间。
- `is_unicode_letter(cp)` / `is_unicode_alnum(cp)` / `is_unicode_mark(cp)`。
- `combining_class(cp)`：返回规范组合类（CCC），非组合字符返回 `0`。

## 4. 大小写映射与完整折叠

- `to_lower_cp(cp)` / `to_upper_cp(cp)`：1:1 简单大小写映射（ASCII、Latin-1/Ext-A/Ext-Additional、Greek、Cyrillic）。
- `case_fold_cp(cp, out)` / `case_fold_str(s)` / `case_eq_unicode(a, b)`：支持 `ß`/`ẞ -> "ss"`、`ﬀ/ﬁ/ﬂ/ﬃ/ﬄ` 连字展开、`ς -> σ`、`İ -> i + U+0307` 等多标量折叠。

## 5. UAX #15 NFD / NFC 归一化与边界

- `normalize_nfd_cps` / `normalize_nfc_cps` / `normalize_nfd` / `normalize_nfc` / `is_nfd` / `is_nfc`：
  - 算法 Hangul 音节（`U+AC00..=U+D7A3`）分解与合成；
  - Latin-1 / Ext-A / Ext-B / Ext-Additional 规范递归分解、CCC 稳定重排与规范合成；
  - 兼容归一化 `NFKC` / `NFKD` 与字素簇（Grapheme Cluster）保留为后续独立切片。

## 6. 平台与后端覆盖

- Windows：`std.unicode` 在 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源实跑通过，并与 Python `unicodedata` `16.0.0` 对拍通过。
- Linux：按 `PLAN-1063` 移交专用 Linux 环境执行，当前记为 `NOT_RUN`。
