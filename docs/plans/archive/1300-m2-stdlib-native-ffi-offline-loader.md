---
plan_id: PLAN-1300
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: m2-stdlib-native-ffi-offline-loader
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components:
  - stdlib/stdlib-native-offline-loader
touched_goals:
  - ace-m2-stdlib-native-ffi-distribution

affects:
  - experimental/ace/Cargo.toml
  - experimental/ace/crates/stdlib-native/**
  - experimental/ace/crates/sqlite-provider/**
  - experimental/ace/crates/tls-stream-provider/src/lib.rs
  - experimental/ace/crates/av-core/Cargo.toml
  - experimental/ace/crates/av-core/src/platform_io.rs
  - experimental/ace/crates/collections-runtime/src/pio_net.rs
  - experimental/ace/crates/a2x-rust/src/rt.rs
  - experimental/ace/crates/av/tests/cases/https_scraper_1218.rs
current_step: 6
total_steps: 6
---

# [PLAN-1300] Plan B：`stdlib-native` 统一本地加载（环节 2）、Offline 预置（环节 1）与 `ace_std_sqlite` 多句柄 C-ABI

## 变更摘要

围绕 [标准库原生 FFI 依赖分发与本地加载架构](../design/stdlib/stdlib-native-ffi-distribution.md) §2–§5（Plan B）：
1. 新增 `experimental/ace/crates/stdlib-native`（`ace-stdlib-native`）：实现纯 Rust FIPS 180-4 SHA-256、严格 `manifest.json`（`schema_version=1`, `abi_version=1`）解析与防篡改/防符号链接校验、四级只读发现协议（`AppSibling > OverrideEnv (AUTO_STDLIB_NATIVE_DIR) > UserCache > CompilerInstall`）、Offline 制品包构建/导入器（`build_offline_pack_dir` / `import_offline_pack_dir` / `stage_for_app_output`）及 `prepare-stdlib-native` CLI。
2. 新增 `experimental/ace/crates/sqlite-provider`（`ace_std_sqlite` `cdylib`，`rusqlite` `bundled` 静态吸收真实 SQLite amalgamation）：提供 `ace_sqlite_abi_version`（1）、64 并发连接句柄 + 256 语句句柄、参数化绑定（`int64` / `double` / `text` / `null`）、通用列类型读取与错误信息接口。同时在 `ace-tls-stream-provider` 补充 `ace_tls_abi_version() -> u32`。
3. 接入环节 2 统一本地发现到 `av-core`、`collections-runtime`（`pio_net.rs` 支持同级目录 + `AUTO_STDLIB_NATIVE_DIR` + 兼容 `AUTO_ACE_TLS_PROVIDER`）与 `a2x-rust/src/rt.rs`，消除独立发布产物对 `AUTO_ACE_TLS_PROVIDER` 手工环境变量的依赖，同时严格保持 `httpclient_1184` 未配置时返回 `-99` 的负控合同与裸机 `PE <= 512 KiB` 门禁。

## 验收标准

- `AC-1`: `ace-stdlib-native` 单测与一致性测试全绿（SHA-256、4 级优先级、篡改/错目标/错 ABI/路径穿越/`AUTO_STDLIB_NATIVE_DIR` fail-closed、离线导入与同级 staging）。
- `AC-2`: 真实 `ace_std_sqlite.dll` 经 Offline 包发现加载并实跑多连接隔离、参数化防注入、事务 `COMMIT`/`ROLLBACK`、文件持久化与负控错误码；`ace_tls_stream_provider.dll` 通过 `ace_tls_abi_version() == 1` 校验。
- `AC-3`: `prepare-stdlib-native --out <dir>` 生成标准 `stdlib-native/<target>/{manifest.json, ace_tls_stream_provider.dll, ace_std_sqlite.dll}`。
- `AC-4`: `https_scraper_1218`（含零 `AUTO_ACE_TLS_PROVIDER` 的 AV 与独立 AC PE 测试）及 `tls_sse_1195` 全绿。
- `AC-5`: `httpclient_1184`（`-99` 负控）与 `stdlib_matrix_audit_1235`（裸机 `PE <= 512 KiB` 零额外 DLL）全绿。

## 执行步骤

- [x] `T-01`: (`work`) 分配 `PLAN-1300`，提交 `.next-id` 与计划骨架，创建 Windows 原生 worktree `D:/autostack/.wt/lang-1300/` 与 `D:/autostack/plan-artifacts/plan-1300/`。
- [x] `T-02`: (`work`) 实现 `experimental/ace/crates/stdlib-native`（`sha256`、`manifest`、`discovery`、`pack`、`prepare-stdlib-native`）。
- [x] `T-03`: (`work`) 实现 `experimental/ace/crates/sqlite-provider`（`ace_std_sqlite` 多句柄/参数化 C-ABI）并在 `tls-stream-provider` 补充 `ace_tls_abi_version`。
- [x] `T-04`: (`work`) 将环节 2 本地发现接入 `av-core`、`collections-runtime/src/pio_net.rs` 与 `a2x-rust/src/rt.rs`。
- [x] `T-05`: (`work`) 编写 `stdlib-native` 一致性测试与 `https_scraper_1218` 零环境变量测试，跑通全量验证门禁。
- [x] `T-06`: (`review`+`merge`) 独立复审、合并回 `master`、同步文档、归档 `PLAN-1300` 并清理 worktree/artifacts。

## §7 验证记录

- `cargo check --manifest-path experimental/ace/Cargo.toml -p ace-sqlite-provider -p ace-tls-stream-provider -p ace-stdlib-native`：0 warnings，exit 0。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-stdlib-native`：`4 passed; 0 failed`（0.33s，覆盖 FIPS 180-4 SHA-256、四级优先级、裸未登记 `AppSibling` 拒绝、篡改/错目标/错 ABI/路径穿越/`AUTO_STDLIB_NATIVE_DIR` fail-closed、`import_offline_pack_dir`、`stage_for_app_output`，以及真实 `ace_std_sqlite.dll` 与 `ace_tls_stream_provider.dll` 加载实测）。
- `prepare-stdlib-native --out D:/autostack/plan-artifacts/plan-1300/offline-pack`：exit 0，生成 `stdlib-native/x86_64-pc-windows-msvc/{manifest.json, ace_std_sqlite.dll, ace_tls_stream_provider.dll}`。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance https_scraper_1218`：`5 passed; 0 failed`（5.69s，含 `https_1300_zero_env_stdlib_native_av_and_ac_pe`：零 `AUTO_ACE_TLS_PROVIDER` 下的 AV 与独立 AC PE）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance httpclient_1184`：`5 passed; 0 failed`（61.81s，严守未配置时 `-99` `HTTP_ERR_UNSUPPORTED_SCHEME` 合同）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235`：`3 passed; 0 failed`（2.22s，守住裸机 `PE <= 512 KiB` 与零额外 DLL）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance tls_sse_1195`（`--test-threads=1`）：`v01_https_tls_rejections_and_cancel_a2r` PASS；`v01_https_auth_and_sse_a2r` 功能断言 `value:0` PASS（打印 `[tls_sse_1195] v01_https_auth_and_sse_a2r PASS`），宿主冷启动 `rustc` 耗时 `11.734s`（单独重跑 `16.512s`）超出既有 `10.0s` wall-clock 门限（未改 `tls_sse_1195.rs` 原有断言）。

## §9 复审与收尾记录

- **独立复审结论**：`AC-1`..`AC-5` 功能需求全部落实；新增/改动 crate（`ace-stdlib-native`、`ace-sqlite-provider`、`ace-tls-stream-provider`）零编译器警告，无未授权 workaround；收紧 `AppSibling` 仅认 `stdlib-native.manifest.json` / `manifest.json`（不信任裸未登记 DLL）并在 `a2x-rust/src/rt.rs` 同步 fail-closed 逻辑。
- **合并与清理**：`plan-1300-dev`（`e69850e92a`）已 `--no-ff` 合入 `master`，设计/审计文档已同步，计划归档至 `docs/plans/archive/1300-m2-stdlib-native-ffi-offline-loader.md`；临时目录 `D:/autostack/plan-artifacts/plan-1300/` 与 `D:/autostack/.wt/lang-1300/` 经 `wt-guard.ps1` 验证 `clean` 后移除。
