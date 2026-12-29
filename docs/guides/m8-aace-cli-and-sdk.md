# M8 A4 · 净仓 AACE 显式 CLI、脱 `project.rs` 工程模型与离线 Spark ARM64 SDK 指南

[PLAN-1510](../plans/1510-m8-a4-clean-aace-cli-project-and-offline-sdk.md) · [M8 基线与隔离台账](m8-candidate-inventory.md) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)

> **红线声明**：产品默认入口在 M8 全期保持 **RACE**（省略 `--ace-impl` 与 `AUTO_ACE_IMPL` 时，零探测 `--sdk-root`、零启动 AACE 子进程、`aace_invocations = 0`）。仅当显式传入 `--ace-impl=auto`（或 `AUTO_ACE_IMPL=auto`）时，才启用本指南所述的净仓纯 Auto AACE 产品路径，并保证全程 `race_invocations = 0`、`project_rs_invocations = 0`、零依赖 `ace-frontend-autoparser` 与手写语法机。

---

## 1. 离线 Spark ARM64 AACE SDK 目录规范（`m8.aace-sdk/1`）

`scripts/m8_sdk_package.py --build-sdk --out <dir>` 将已显式制备的纯 Auto 静态 ELF64 与生成式前端工件装配为**无源码树、无符号链接、无绝对路径、零手写语法机、零 RACE crate** 的可重定位离线目录：

```text
<sdk-root>/
├── sdk-manifest.json                  # Schema `m8.aace-sdk/1`（含全文件 SHA-256 与 sdk_digest）
├── cache-key.json                     # RACE/AACE 跨轨缓存隔离声明（供 m8_isolation_audit 审计）
├── bin/
│   ├── aac1053-compile.exe            # 纯 Auto Gen2 静态 ELF64（EM_AARCH64, 0 PT_INTERP, 0 PT_DYNAMIC）
│   ├── ace-aac-bridge.exe             # M6 白名单原生后端桥（SVC-05/06, EM_AARCH64）
│   ├── aav                            # 纯 Auto 字节码执行器静态 ELF64（EM_AARCH64, 0 PT_INTERP/DYNAMIC）
│   ├── aa2r                           # 纯 Auto 离线 Rust 发射器静态 ELF64（EM_AARCH64, 0 PT_INTERP/DYNAMIC）
│   └── auto-parser-auto.elf           # 纯 Auto AAC 直编前端生成器静态 ELF64（EM_AARCH64, 0 PT_INTERP/DYNAMIC）
├── frontend/aac/                      # 生成式 5 模块前端（generated-auto-av，0 手写语法机）
│   ├── aace_frontend_rt.at
│   ├── aace_gen_kinds.at
│   ├── aace_gen_lexer.at
│   ├── aace_gen_parser.at
│   └── aace_gen_ast.at
├── stdlib/
│   ├── std/*.at                       # 标准库核心 `.at` 源码
│   └── sys/*.at                       # 系统层 `.at` 源码
├── lib/runtime-dev/
│   ├── libace_collections_runtime.a   # Spark ARM64 静态归档（成员校验 EM_AARCH64）
│   └── libac_text_runtime.a           # Spark ARM64 静态归档（成员校验 EM_AARCH64）
└── grammars/
    └── auto-source.at                 # 离线多 profile 语法源（供 `gen-frontend` 离线重生成）
```

### 1.1 中性校验与跨轨缓存隔离（`auto-host-runtime::aace_cli`）

- 中性宿主 crate `crates/auto-host-runtime/src/aace_cli.rs` 严守 L04 与 `--check-m8-isolation`（零 RACE / 过渡桥依赖）。
- `validate_sdk_manifest(sdk_root)` 在启动任何工具子进程前执行完整 fail-closed 校验：
  1. 扫描整个 SDK 目录树，拒绝任意符号链接（`aace.sdk/symlink-forbidden`）；
  2. 校验 `schema == "m8.aace-sdk/1"`、`target_triple == "aarch64-unknown-linux-gnu"`、`frontend_mode == "generated-auto-av"`、`handwritten_syntax_files == 0`、`race_crates_count == 0`、`default_product_impl == "RACE"`；
  3. 拒绝一切绝对路径（`aace.sdk/absolute-path-forbidden`）与 `..` 路径越界（`aace.sdk/path-traversal-forbidden`）；
  4. 逐文件核对字节长度与 SHA-256（`aace.sdk/digest-mismatch`），核对聚合 `frontend_digest`、`stdlib_digest` 与 `sdk_digest`；
  5. 解析 ELF64 头部与程序头，拒绝 `EM_X86_64` 等错目标二进制与静态归档成员（`aace.sdk/wrong-target`），并对纯 Auto 工具强制验证 0 `PT_INTERP` / 0 `PT_DYNAMIC`（`aace.sdk/non-static-elf`）。
- `AaceCacheNamespace::derive` 强制将 `ace_impl = "auto"`、`sdk_digest`、`frontend_digest`、`target_triple` 编码进缓存路径与 `cache_key`；若调用方传入的 `--cache-dir` 与 `--race-cache-dir` 重叠、嵌套或包含 `race` 路径段，立即以 `aace.cache/race-collision` 拒控。

---

## 2. 显式 `--ace-impl=auto` 产品 CLI（`m8-aace-cli`）

入口：`crates/auto-lang-ace-host/examples/m8-aace-cli.rs`（基于 `auto_host_runtime::parse_ace_impl_with_env`）。

| 子命令 | 底层纯 Auto / 白名单链路 | 产出与实证收据 |
|---|---|---|
| `check` | `aac1053-compile.exe`（`AAC1047_HIR=verify` 多模块工程模式） | 输出 `verdict = "clean"` 或结构化诊断（`diagnostics`），`race_invocations = 0`、`project_rs_invocations = 0` |
| `run` | `aac1053-compile.exe`（`AAC1047_HIR=mir` → `s.abc`）→ `aav` 静态 ELF64 | 返回 `aav_status = "OK"`、`aav_result = "i32:42"`、`aav_live_allocs = 0`（MN-COLL 零泄漏） |
| `build` | `aac1053-compile.exe`（`s.abc`）→ `ace-aac-bridge.exe`（`AQ01`/`AR01`）→ `ld.lld` + `libace_collections_runtime.a` | 产出独立静态 ARM64 ELF64（`EM_AARCH64`，0 `PT_INTERP`/0 `PT_DYNAMIC`），实跑退出码 `42` |
| `emit-rust` | `aac1053-compile.exe`（验证后 `hir(...)`）→ 纯数据格式映射 → `aa2r` 静态 ELF64 → `CARGO_NET_OFFLINE=true cargo build --offline` | 产出零外部依赖离线 Rust 工程（`Cargo.toml` + `src/{main,util,aa2r_rt}.rs`），实跑输出 `value:42` |
| `gen-frontend` | `auto-parser-auto.elf`（`APA_MODE=emit`，支持标准 profile 与自定义方言 overlay） | 离线生成完整 5 模块前端；`aac` profile 与 SDK 锁版 5/5 逐字节一致；`age-component` 方言重生成产出独立摘要 |

### 2.1 默认 RACE 路径证明（零 AACE 探测）

省略 `--ace-impl`（且未设 `AUTO_ACE_IMPL`）时：
```bash
./target/debug/examples/m8-aace-cli check --project "$P/consumer/user-project" --sdk-root /nonexistent/sdk
```
收据返回 `ace_impl = "rust"`、`origin = "default_omitted"`、`sdk_probed = false`、`race_invocations = 1`、`aace_invocations = 0`，证明产品默认仍 100% 走 RACE，且绝不探测磁盘上的 AACE SDK。

---

## 3. 显式制备、离线打包与仓外重定位复验命令

`m8_sdk_package.py` 与 `test_m8_sdk_package.py` **绝不**在测试或打包过程中隐式调用 `cargo build`；缺件时返回 `PREPARATION_REQUIRED` 并给出制备命令。

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1510"
mkdir -p "$P/tmp" "$P/prep/runtime-dev" "$P/prep/aav" "$P/prep/aa2r" "$P/sdk-v1" "$P/consumer" "$P/audit"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 0. 显式制备运行库归档与纯 Auto aav / aa2r（仅首次或工件变更时执行）
cargo build --offline --locked --profile runtime-dev -p ace-collections-runtime -p ace-text-runtime
cp target/runtime-dev/libace_collections_runtime.a target/runtime-dev/libac_text_runtime.a "$P/prep/runtime-dev/"
export ACE_AAC_COLLECTIONS_LIB="$P/prep/runtime-dev/libace_collections_runtime.a"
cargo run --offline --locked -p ace-av --example prepare_m7_aav -- "$P/prep/aav"
cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r -- "$P/prep/aa2r"

# 1. 中性契约单测与 CLI 构建
cargo test --offline --locked -p auto-host-runtime --lib aace_cli
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli

# 2. 离线 SDK 打包 + 隔离审计 + 仓外重定位消费（5 命令 + 方言重建 + v1→v2 升级/回退 + 全部负控 + 默认 RACE）
python3 -B scripts/m8_sdk_package.py --build-sdk --out "$P/sdk-v1"
python3 -B scripts/m8_isolation_audit.py --audit-closure "$P/sdk-v1" --out "$P/audit"
python3 -B scripts/m8_sdk_package.py --verify-relocated --sdk "$P/sdk-v1" --workdir "$P/consumer"

# 3. 快速单元测试（<= 10.000s）与 M8 依赖/隔离门禁
python3 -B scripts/test_m8_sdk_package.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B scripts/test_m8_isolation_audit.py
```

M7 的两个 AA2R 制备命令仍从 `ace-a2x-rust` 的同名 example 进入。显式 `cargo run` 会在相同 target 和 profile 下离线制备 `ace-av` 的原生工具。未指定 `ACE_AAC_COLLECTIONS_LIB` 时，显式制备会同时构建 ARM64 运行库。M8 直接启动 `prepare_m7_aa2r` 时只调用同目录的 `prepare_m7_aa2r_native`，并由调用方提供已制备运行库的绝对路径。若只使用 `cargo build`，在同一专树先制备两者，保留这对工具供后续直接调用。

~~~bash
cargo build --offline --locked -p ace-av --example prepare_m7_aa2r_native --example prepare_m7_aa2r_closure_native
cargo build --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r --example prepare_m7_aa2r_closure
~~~

在 Spark 显式运行 `cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- "$AUTO_PLAN_ARTIFACTS/m7-c2-closure"` 后，保留制备工具直至 `cargo test --offline --locked -p ace-a2x-rust --test m7_aa2r_full_closure_recovery` 完成。工作区锁文件是来源摘要的一部分。更换制备工具、审核源码或锁文件需在新目录重新制备。`aa2r-elf-auditor.txt` 绑定同一原生工具的只读 ELF 校验入口，位于零种子快照外，仅记录版本和摘要。测试默认查找同一 profile 下的 `examples/prepare_m7_aa2r_closure_native`。跨目录运行时用 `M7_AA2R_CLOSURE_AUDITOR` 指定该工具的绝对路径。缺件或摘要不符时测试失败，不调用 Cargo 补建工具。

---

## 4. 版本升级（v1 → v2）与坏包自动回退操作

1. **升级切换（v1 → v2）**：通过 `--sdk-version 0.6.0-m8.2` 生成并部署 `sdk-v2`（拥有独立 `sdk_digest`），`AaceCacheNamespace` 自动推导全新的 `cache_key` 与缓存子目录，与 `v1` 及 RACE 缓存物理隔离；用户工程目录数据保持零改动。
2. **坏包拒控与回退（corrupt v2 → v1）**：若 `sdk-v2` 任一核心二进制（如 `bin/aav`）或 `sdk-manifest.json` 被篡改，`m8-aace-cli --ace-impl=auto` 在启动任何工具之前即以 `aace.sdk/digest-mismatch` 退出（`rc = 2`、`race_invocations = 0`、`aace_invocations = 0`）；随后将 `--sdk-root` 切回已签收的 `sdk-v1` 目录即可无损复跑恢复。

---

## 5. 故障排查速查表

| 报错码 | 根因 | 排查命令 |
|---|---|---|
| `aace.sdk/missing-file` | SDK 缺失核心二进制或清单声明文件 | `python3 -B scripts/m8_sdk_package.py --validate-sdk <sdk>` |
| `aace.sdk/digest-mismatch` | 文件内容或 `sdk-manifest.json` 被篡改/截断 | 重新打包或回退至上一已验 `sdk-v1` |
| `aace.sdk/wrong-target` | 清单目标非 `aarch64-unknown-linux-gnu` 或归档/ELF 含 `EM_X86_64` | `LC_ALL=C readelf -h <file>` 检查 `Machine: AArch64` |
| `aace.sdk/non-static-elf` | 纯 Auto 工具含 `PT_INTERP` 或 `PT_DYNAMIC` | `LC_ALL=C readelf -lW <bin>` 确认静态链接 |
| `aace.sdk/symlink-forbidden` | SDK 目录中混入符号链接 | `find <sdk> -type l` 清理后重新以拷贝方式打包 |
| `aace.cache/race-collision` | AACE `--cache-dir` 与 RACE 缓存重叠/嵌套 | 指定独立 `--cache-dir` 且路径不含 `race` 段 |
| `ace.impl/unknown` / `ace.impl/conflict` | `AUTO_ACE_IMPL` 或 `--ace-impl` 非法或冲突 | 仅接受精确 `rust` 或 `auto`，且命令行与环境变量须一致 |
