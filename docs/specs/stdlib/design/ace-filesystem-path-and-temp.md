# ACE M2 纯 Auto 文件系统、路径遍历、Glob 与独占临时资源规范

> Status: verified Windows (PLAN-1185)；Linux 代码臂 deferred → [PLAN-1063](../../plans/1063-ace-stdlib-linux-deferred-validation.md) (`NOT_RUN`)。
> 依据：[PLAN-1185](../../plans/1185-m2-filesystem-path-and-temp.md)、[M2 系统库规范](../../ace-migration/m2-stdlib-io.md)。

## 1. 模块与装配身份

- **公共模块**：`std.fs`（源码 `stdlib/ace/sys/fs.at`），随 `stdlib_sys_files()` 与 `is_frozen_std_sys_module` 冻结装配。
- **平台薄适配**：
  - `path_attrs_w16` / `path_attrs_bytes` 保持原位（bit 0 = directory `1`，bit 1 = read-only `2`），并在四端（`av-core`、`native`、`a2x-rust`、`a2x-python`）扩展 bit 2 = reparse/symlink (`4`) 且统一采用 no-follow 查询（`GetFileAttributesW` / `symlink_metadata` / `os.lstat`），不增加任何 Win32 DLL 导入。
  - `sysplat_win.at` / `sysplat_lnx.at` 新增 `pf_dir_open`、`pf_dir_next_w16`、`pf_dir_close`、`pf_decode_w16`、`pf_temp_base_dir`、`pf_size_lo`、`pf_size_hi`、`pf_mtime_lo`、`pf_mtime_hi`。

## 2. 公开类型与合同

- **类型化元数据（F-01）**：`FsMetadata { ok, err, os_err, kind, size_lo, size_hi, mtime_lo, mtime_hi, read_only, is_link }`（纯 `i32`/`bool`/`Str`，满足 AV / AC PE / A2R / A2PY 共享记录字段集）。
  - `fs_metadata(path Str) FsMetadata`：先通过 `pf_attrs` 区分 `file` / `dir` / `symlink` / `dir_symlink`；常规文件以单次 `OPEN_READ` 句柄同源读取 `pf_size_{lo,hi}` 与 `pf_mtime_{lo,hi}` 并立即关闭句柄。
  - 错误分态（`classify_os_err`）：`not_found`、`permission_denied`、`already_exists`、`not_empty`、`not_a_dir`、`invalid_encoding`、`invalid_path`、`unsupported`、`timeout`、`invalid_handle`、`resource_limit`、`os_error`。
  - 兼容 JSON 包装：`fs_metadata_json(path Str) Str`。
- **目录游标（F-01）**：`FsDirCursor` / `FsDirEntry`、`fs_dir_open`、`fs_dir_next`、`fs_dir_close`、`fs_read_dir_json`。跳过 `.` 与 `..`，明确区分 `eof: true` 与 `ok: false` 错误，`fs_dir_close` 释放目录句柄与临时名称缓冲。
- **有界目录遍历（F-02）**：`FsWalkResult { ok, err, os_err, count, truncated, entries }`、`fs_walk`、`fs_walk_files`、`fs_walk_count`、`fs_walk_entry_{kind,rel,path}`、`fs_walk_json`。
  - 默认深度上限 `64`、条目上限 `4096`（`<= 0` 时取默认值）。
  - **默认不跟随目录符号链接与 Windows Junction**（`is_link == true` 仅输出条目，永不递归进入）。
  - 预算耗尽、报错或提前退出时保证关闭已打开的目录游标；缺失根或中途权限错误返回 `ok: false`（不冒充 EOF）。
- **纯 Auto 相对 Glob（F-03）**：`fs_glob_validate_pattern`、`fs_glob_match`、`fs_glob`。
  - 支持 `*`、`?`、字符类 `[...]`/`[!...]`/`[a-z]` 与整段 `**`，按精确 Unicode 标量匹配并将 `\` 与 `/` 词法归一化。
  - 拒绝空模式、NUL、前导 `/` 或 `\`、Windows 盘符 `X:`、UNC `\\`（`pattern_absolute`）及 `..` 段（`pattern_traversal`）。
- **独占临时资源（F-04）**：`FsTempFile`、`FsTempDir`、`FsCloseResult`、`fs_temp_base_dir`、`fs_temp_file_{in,create_at,close}`、`fs_temp_dir_{in,create_at,close}`。
  - 结合 `std.rand.secure_hex(8)` 与 `OPEN_CREATE + OPEN_EXCLUSIVE` / `pf_mkdir`，冲突不覆盖已有目标，按 `max_retries` 有限重试。
  - `fs_temp_file_close(tf, keep)` 先关句柄再按 `!keep && !tf.keep` 删除文件并报告 `removed`；`fs_temp_dir_close(td, keep)` 仅删除空目录，非空时具名返回 `ok: false, err: "not_empty", removed: false, path: td.path`。

## 3. 覆盖与验证

- Windows AV / 原生 AC PE / 真实 `rustc` A2R / 真实 Python A2PY 同源运行验证通过（`fs_1185` 7/7 用例，均 `<= 9.1s`）。
- 既有 `stdlib_sys_973`、`sys_d01_d06_1064`、`publish_1147`、`v05_escape_billing_1180` 保持兼容通过。
