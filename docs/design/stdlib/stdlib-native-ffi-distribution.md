# 专题设计：标准库原生 FFI 依赖分发与本地加载架构

> **状态**：`Draft 0.1`（2026-12-08，核心方向已由用户裁定，待拆 Plan 实施）
> **关联文档**：
> - [ACE/Native 标准库自研与 FFI 边界审计](../../specs/stdlib/design/ace-native-vs-ffi-audit.md)
> - [标准库后端覆盖与单 AV 多 provider](backend-provider-coverage.md)
> - [ACE 原生平台 I/O：Windows/Linux 无 libc 基础库](native-platform-io.md)
> - [Design 75：ACE 标准库三期演进（Wave 8 – Wave 11 / 14）](../75-ace-stdlib-phase3-wave8-to-wave11.md)
> - [AutoMan：统一 Package / Install 体系](../strategy/unified-package-install-strategy.md)

---

## 1. 核心决策与分期原则

1. **每模块先固定单一最优默认实现（暂缓 `pac.at` 灵活配置）**：
   - 短期内不铺开 `pac.at` 多 provider 切换语法与联合求解，但编译器/装配层内部保留统一的默认映射表，未来需要开放 `pac.at` 覆写时可零返工叠加：
     - `std.json`：统一收口为纯 Auto / 自研 `#![no_std]` 实现，剥离标准库对 `serde_json` 的依赖（`avrs/json.rs.at` 仅保留为 `auto-ffi dep` 外库构建回归样例）。
     - `HTTPS / TLS`：默认 Rust/FFI（`ace_tls_stream_provider`，基于 `rustls + ring + rustls-native-certs`）。
     - `std.sqlite`：默认 C/FFI（`ace_std_sqlite`，基于真实 `sqlite3` amalgamation，升级为多连接句柄 + 参数化绑定 + 通用行列读取 C-ABI）。
     - `std.zstd`：先保持纯 Auto 默认实现（Raw/RLE）；待分发闭环跑通后再评估是否默认切 `libzstd` 或开放 `pac.at` 可选 FFI 切换。
2. **“环节 1（供给）”与“环节 2（消费）”彻底解耦**：
   - **环节 1（供给层）**：负责把预编译好的外部 FFI 依赖库送到本地约定位置。**第一期先做 Offline 方案**（随安装包预置本机包 + `--from-file` 离线导入），**第二期扩展 Online 方案**（由 `auto-man` 从云端/镜像自动下载）。
   - **环节 2（消费层）**：编译器、AV 与 AC 运行时只面向本地约定目录与 `manifest.json` 做发现、校验与加载，完全不感知库来自 Offline 预置还是 Online 下载。

---

## 2. 统一制品包规范（`stdlib-native` Pack）

Offline 预置与 Online 下载使用**完全相同的制品包格式、目录布局与校验逻辑**：

- **制品包命名**：`stdlib-native-<toolchain_ver>-<target_triple>.tar.zst`（或 `.zip`）
- **本地目录布局**（严禁 symlink / junction，遵守仓内无重解析点红线）：
  ```text
  <root>/stdlib-native/<target_triple>/
    ├── manifest.json
    ├── ace_tls_stream_provider.{dll,so,dylib}
    └── ace_std_sqlite.{dll,so,dylib}
  ```
- **`manifest.json` 最小字段**：
  - `schema_version`（固定 `1`）
  - `toolchain_version`（绑定的 Auto 工具链版本）
  - `target_triple`（如 `x86_64-pc-windows-msvc`、`x86_64-unknown-linux-musl`、`aarch64-apple-darwin`）
  - `abi_version`（C-ABI 契约代际号）
  - `libraries[]`：每项含 `id`（`tls` / `sqlite`）、`filename`、`sha256`、`size_bytes`、`exports_contract`
- **自包含 C-ABI 动态库纪律**：
  - 所有预编译库内部静态吸收自身 CRT/依赖（Windows `/MT`，Linux `musl` 自包含 `.so`），对外仅暴露纯净 C-ABI 函数；
  - 避免把 MSVC CRT / `libc` 符号拖入 `AC/Native` 主 PE/ELF 的零 libc 链接管线。

---

## 3. 环节 2：统一本地发现、校验与加载协议（第一期核心）

`AV`、`AC` 与构建打包器（`ace-m2-build` / `link_driver`）共用同一套只读查找序（按优先级从高到低）：

1. **产物同级目录** `<app_exe_dir>/`：独立发布后的用户程序零配置直接加载，彻底取代手工设置 `AUTO_ACE_TLS_PROVIDER` 环境变量的方式；
2. **显式覆写目录** `AUTO_STDLIB_NATIVE_DIR`：仅用于开发调试与自动化测试注入；
3. **用户级工具链缓存** `~/.auto/toolchains/<auto-ver>/stdlib-native/<target>/`：二期 `auto-man` Online 下载包及 `--from-file` 离线导入包的落盘位置；
4. **编译器安装目录自带** `<auto_exe_dir>/stdlib-native/<target>/`：一期 Offline 方案默认命中位置。

**关键安全与体积门禁**：
- **Fail-Closed 校验**：命中文件必须核对 `target_triple`、`abi_version` 与 `manifest.json` 中的 `sha256`；校验失败或缺失时具名报错拒绝加载，绝不静默降级。
- **按需随产物拷贝**：仅当编译单元可达 `tls` 或 `sqlite` 能力时，构建器才将对应库复制到输出可执行文件同级目录；纯 Auto / 裸机程序不拷贝、不引用，继续守住 `PE <= 512 KiB` 与零额外 OS DLL 门禁。

---

## 4. 环节 1：Offline 与 Online 双供给演进

| 阶段 | 模式 | 供给方式 | 解决的问题 |
|---|---|---|---|
| **Phase 1（优先落地）** | **Offline** | 随各平台 Auto 安装包预置本机 `stdlib-native/<host_target>/`（TLS + SQLite 压缩增量约 1.5–2 MB）；同时提供 `auto stdlib import --from-file <pack>` 导入到第 3 级用户级缓存 | 开箱离线可用、内网环境就绪，并彻底解决 `auto-man` 自身走 HTTPS/SQLite 的冷启动“鸡生蛋”问题 |
| **Phase 2（二期扩展）** | **Online (`auto-man`)** | CI 矩阵为各平台构建制品包上传 GitHub Releases；`auto-man` 按 `(toolchain_ver, target)` 自动下载并支持 `AUTO_STDLIB_MIRROR` 镜像与内置 SHA-256 校验，落盘第 3 级用户缓存后长期复用直至编译器升级；提供 `--offline` / `--frozen` 门禁 | 零冗余支持交叉编译目标库、可选 FFI 库（如 `libzstd`）及未来第三方原生依赖 |

---

## 5. 推荐拆解 Plan 路线（待正式取号）

1. **Plan A（快赢，[PLAN-1298](../../plans/archive/1298-m2-json-self-implemented-convergence.md) 已归档完成）**：JSON 统一收口自研，`stdlib/ace/avrs/json.rs.at` 已剥离 `serde_json` 依赖，改为零外部 crate 的纯 Rust RFC 8259 解析器。
2. **Plan B（环节 2 + 环节 1 Offline 闭环，[PLAN-1300](../../plans/archive/1300-m2-stdlib-native-ffi-offline-loader.md) 已归档完成）**：已落地 `ace-stdlib-native`（`resolve_library` 四级只读发现与 SHA-256 校验、`build_offline_pack_dir` / `import_offline_pack_dir` / `stage_for_app_output`、`prepare-stdlib-native`）、`ace-sqlite-provider`（`ace_std_sqlite` 多句柄参数化 C-ABI）与 `ace_tls_abi_version`，并接入 `av-core`、`collections-runtime/src/pio_net.rs`、`a2x-rust/src/rt.rs`，消除独立产物对 `AUTO_ACE_TLS_PROVIDER` 的依赖。
3. **Plan C（二期 Online 扩展）**：接入 `auto-man` 云端拉取/镜像/离线导入与多平台交叉制品分发，随后再评估 `libzstd` 默认化与 `pac.at` 可选 FFI 配置。
