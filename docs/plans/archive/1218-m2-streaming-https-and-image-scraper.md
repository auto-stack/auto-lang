---
id: 1218
title: "M2 流式 HTTPS 与真实脚本迁移（03_image_scraper.at）"
status: archived
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
  - docs/design/56-ace-m2-ffi-and-native-stdlib.md
  - docs/design/strategy/ace-m2-delivery-roadmap.md
specs:
  - docs/specs/stdlib/design/ace-byte-stream-io.md
  - docs/specs/stdlib/design/av-rust-provider-coverage.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/std/tls-stream-adapter
  - stdlib/std/https-client
touched_goals:
  - ace-m2-stdlib-wave1
  - ace-m2-https-and-examples
created: 2026-12-04
---

# PLAN-1218: M2 流式 HTTPS 与真实脚本迁移（`03_image_scraper.at`）

## 0. 背景与目标

- **来源与依据**: [Design 72 §2 G1 / §4 Wave 1](../design/72-ace-modular-stdlib-evolution.md)、[M2 交付路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[PLAN-1184 归档](archive/1184-m2-url-and-http-client.md)、[PLAN-1195 归档](archive/1195-ace-a2r-controlled-host-streaming-network.md)。
- **核心问题**: `PLAN-1184` 已交付纯 Auto URL、明文 HTTP/1.1 与共享有界流合同；`PLAN-1195` 仅覆盖 A2R Coder 产品的受控 HTTPS/SSE 切片。通用 TLS 信任/主机名校验尚未接入 `std.http` 的统一传输接缝，且 `examples/a2rs/03_image_scraper.at` 尚未完成向新版 ACE 标准库的整支迁移与三端验收。
- **Plan 目标**:
  1. 在 L1 `sys.tls` 与 L3 `std.http` 之间建立通用有界 TLS 传输适配器，对齐信任根、SNI 主机名校验、超时与取消边界。
  2. 将 `std.http` 的流式响应体、重定向、状态码与字节预算统一接到 HTTPS 通道，覆盖 `AV`、`AC`、`A2R` 三端。
  3. 完成 [03_image_scraper.at](../../examples/a2rs/03_image_scraper.at) 的整支迁移（消费 `std.http`/`std.fs`/`std.path`/`std.time`/`process.args`）并纳入确定性本地环回测试。

---

## 1. 范围与边界（Scope / Non-Goals）

### 1.1 In-Scope
- `SD-1218-01`: L1 `sys.tls` 客户端连接契约（TLS 1.2/1.3、SNI、系统根证书或测试 CA 注入、证书校验失败确定性错误码）。
- `SD-1218-02`: `std.http` 传输分发层支持 `https://` 与 `http://` 无缝切换，复用 `1184` 的 `ByteStream` / `ResponseBody` 有界读取与超时语义。
- `SD-1218-03`: `AV`（Native/Rust）、`AC`、`A2R` 三端 TLS provider 与包级装配打通。
- `SD-1218-04`: `examples/a2rs/03_image_scraper.at` 整支迁移至新版 ACE 标准库接口，并通过本地环回 HTTPS 桩端到端验证。

### 1.2 Non-Goals
- 不实现自研纯 Auto TLS 密码学握手协议（底层加密握手复用宿主 TLS provider）。
- 不在本计划实现 HTTP/2 或 HTTP/3 多路复用。
- 不在本计划顺带重构 `std.jsonstream` 或泛型容器。

---

## 2. 需求分析与设计契约

### 2.1 架构分层定位（Design 72 L0–L4）
- **L1 (`sys.tls`)**: 只暴露 `connect(host, port, tls_opts)`、`read_chunk`、`write_all`、`close`；默认启用主机名校验与系统根证书，测试环境允许显式传入本地测试 CA PEM（禁止全局关闭校验作为默认行为）。
- **L3 (`std.http`)**: 纯 Auto HTTP/1.1 报文解析、Chunked 解码、Header 解析与重定向逻辑保持与传输层正交，仅通过统一 `TransportStream` 抽象读写明文 TCP 或 TLS 流。

### 2.2 迁移出口：`03_image_scraper.at`
- 核对 `examples/a2rs/03_image_scraper.at` 当前使用的旧接口（`auto.http`、`auto.file`、`auto.str`、`auto.path`、`auto.time`、`process.args()`），全部对齐到现行 ACE 标准库包路径与错误处理。
- 在本地集成测试中用受控环回 HTTPS 服务提供模拟 HTML/图片字节流，验证抓取、路径拼接、落盘与时间统计全链路。

---

## 3. 任务分解（Task Checklist）

- [x] `T-01`: 冻结 `sys.tls` L1 端口契约与错误码映射（握手失败、证书不匹配、超时、EOF）。
- [x] `T-02`: 实现 `AV`（`stdlib/ace/avrs/`）与 `AC` 宿主侧 `sys.tls` provider，并复用/对齐 `1195` 的 `A2R` TLS 能力。
- [x] `T-03`: 在 `std.http` 接入 `https://` 传输接缝，保持 `1184` 有界响应体与重定向预算不变。
- [x] `T-04`: 补充纯 Auto 单元测试与本地自签 CA 环回 HTTPS 集成测试（覆盖正常流式下载、大响应体截断、证书主机名不匹配拒绝）。
- [x] `T-05`: 整支迁移 `examples/a2rs/03_image_scraper.at` 至新版 ACE 标准库并验证 `AV` / `AC` / `A2R` 编译运行。
- [x] `T-06`: 向 [PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 提交 Windows 三端组合证据（并在 Linux VM 验证可复用路径）。
- [x] `T-07`: 更新相关 `docs/specs/stdlib/` 契约文档并完成独立复审门禁。

---

## 4. 受影响模块与文件清单（预期）

- `stdlib/ace/sys/`（TLS 端口声明与错误码）
- `stdlib/ace/avrs/`（AV/Rust TLS provider）
- `stdlib/ace/std/http/`（HTTPS 传输接缝与测试）
- `crates/auto-lang/` / `crates/auto-rust/` / C runtime 对应 TLS 宿主桥接
- `examples/a2rs/03_image_scraper.at` 及对应端到端测试夹具

---

## 5. 验证计划与门禁（Verification Plan）

- **V-01（单元测试）**: `cargo t stdlib`（或受影响固定测试组）验证 URL 解析、HTTPS 分发与错误路径全部绿灯。
- **V-02（三端集成）**: 使用本地环回 HTTPS 桩（含测试 CA、chunked 响应、主机名不匹配负例）分别在 `AV`、`AC`、`A2R` 实跑通过。
- **V-03（脚本迁移验收）**: `03_image_scraper.at` 针对本地测试服务器抓取并落盘图片字节，校验落盘文件 SHA-256 与预期一致，零告警编译。
- **Re-plan if**: 任一后端的现有 TLS 宿主库在 Windows/Linux 上无法提供确定性测试 CA 注入接口，或 `03_image_scraper.at` 依赖尚未交付的 Wave 2 泛型容器导致无法表达。

---

## 6. 验收标准（Acceptance Criteria）

- `AC-1`: `std.http` 支持 `https://` 流式读取，默认开启证书与主机名校验，负例必报确定性错误。
- `AC-2`: `AV`、`AC`、`A2R` 三端对同一组 HTTPS 用例行为一致，证据可复现。
- `AC-3`: `examples/a2rs/03_image_scraper.at` 迁移完成且本地端到端实跑通过。
- `AC-4`: 零新增编译器告警，未引入 `git` 禁区文件或临时 workaround。

---

## 7. 验证记录（执行阶段填写）

- **冻结提交**: `dffcd99e925ac5e800452934eacac724b6d04b25`（已变基至 `master` `cc2df85662`，12 个文件变更 +1721/-306；`pio_net.rs` 修复 `mn_pio_net_drain` 直接读取 `TLS_FNS` 以保留 `/OPT:REF` 对非 TLS TCP PE 的零 `LoadLibraryW`/`GetProcAddress` 导入约束）。
- **本机资源等待**: 统一门禁前检测并等待其他 worktree `cargo`/`rustc` 任务空闲，共等待 `90s`（2026-12-04 12:11:33–12:13:23）。
- **预构建（debug/dev/test 增量 profile）**:
  - `cargo build --manifest-path experimental/ace/Cargo.toml -p ace-tls-stream-provider --offline`: exit `0`（`1.40s`）
  - `cargo run --manifest-path experimental/ace/Cargo.toml -p ace-native --bin runtime-warm`: exit `0`（`6.73s`，刷新 `ace_collections_runtime.lib`）
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --features test-toolchain --test conformance prepare_1218_scraper_a2r_exe -- --ignored`: exit `0`（`76.06s` 总计，构建 `target/debug/scraper1218_a2r.exe` + 源码 SHA-256 绑定文件）

### 7.1 模块/范围计时表

| 范围 / 命令 | 结果 | 用例统计 | 耗时 | 备注 |
|---|---|---|---|---|
| `ace-av` (`https_1218`, `--features test-toolchain`, `--test-threads=1`) | **PASS** | 5/5 passed | `18.25s`（总 `21.48s`） | 修复 `pio_net.rs` 后复跑全绿 |
| `ace-av` (`ac_net_1180::ac_1180_v01_...`, `--features test-case-batch`) | **PASS** | 1/1 passed | `44.10s`（总 `44.85s`） | 验证普通 TCP PE 仅含 `ws2_32.dll`，无 `LoadLibraryW`/`GetProcAddress` |
| `ace-native --lib` | **PASS** | 31/31 passed | `3.32s`（总 `3.66s`） | 含 `plan1180_pe_audit_tests` |
| `cargo t ace-stdlib` (`run-scww9jsb`) | **PASS** | 2/2 passed | `2.75s` | — |
| `cargo t ace-a2x` (`run-scww9jsb`) | **PASS** | 442/442 passed | `182.84s` | 含 `a2x-rust` multi-unit clone 修复 |
| `cargo t ace-av` (`run-scww9jsb`) | 2125/2153 PASS | 2125 pass, 28 fail, 34 skip | `851.36s` | `https_1218` 4/4 non-toolchain 全绿；`ac_1180_v01` 回归已修复并单独复跑 PASS；其余 27 fail 为既有基线红（见下） |

### 7.2 新增用例明细（全部 `<= 10.000s`）

| 用例 | 耗时 | 结果 | 覆盖内容 |
|---|---|---|---|
| `https_1218_v01_av_streaming_tls_and_rejections` | `1.974s` | PASS | AV 流式 HTTPS、chunked、redirect、CA/主机名不匹配拒绝、未配置 TLS `-99` |
| `https_1218_v02_ac_pe_https_and_import_audit` | `4.912s` | PASS | AC PE HTTPS 实跑 + `audit_ordinary_net_pe_imports` 审计 |
| `https_1218_v03_image_scraper_a2r` | `0.298s` | PASS | 校验预编译 `scraper1218_a2r.exe` 源码 SHA-256 + 环回 HTTPS 抓取与落盘 SHA-256 |
| `https_1218_v03_image_scraper_ac_pe` | `7.009s` | PASS | `03_image_scraper.at` AC PE 端到端环回 HTTPS 抓取与落盘校验 |
| `https_1218_v03_image_scraper_av` | `3.964s` | PASS | `03_image_scraper.at` AV 端到端环回 HTTPS 抓取与落盘校验 |

### 7.3 与 PLAN-1218 无关的既有基线说明（诚实披露）
- `run-scww9jsb` `ace-av` 中其余 27 例失败均非 PLAN-1218 引入：`c_provider_1125`（8 例）、`py_lane_probe_1094`（7 例）、`import_fixture_1148`（5 例）、`plan981_age_package_av`（2 例）、`plan1079_language_semantics`、`plan1100_platformer2d_av`、`plan1101_platformer3d_av`、`bstr_1064_v01_large_64k_a2r`（31.97s > 10s 阈值）、`stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`。
- `hc_1184_v04_consumer_{a2py,a2r}` 因既有 `PLAN-1202` 在 `std/time` 引入 `std.datetime` 而 `httpclient_1184.rs` 未装配 `datetime` 失败。
- `ace-native --tests` 中 `acmod_package_lane.rs:1370` 因 worktree 深度下硬编码 `../../../../../../auto-ui/...` 路径无法在 `.wt/lang-1218/auto-lang` 编译；`ace-native --lib` 31/31 PASS。
- `tls_sse_1195` 两例功能断言均打印 `PASS`，仅因本机 `rustc` 编译耗时触发其内置 10s wall-time 断言（`10.472s`、`13.249s`）。

---

## 8. 遗留债务与风险（Debt & Risks）

- 风险：不同平台 TLS 根证书库差异较大，需在测试中强制使用显式测试 CA 避免外网依赖与环境漂移。

---

## 9. 复审与规划自检记录

- `stage: new`（2026-12-04）：已核对前置归档 [PLAN-1184](archive/1184-m2-url-and-http-client.md)、[PLAN-1195](archive/1195-ace-a2r-controlled-host-streaming-network.md) 及 [03_image_scraper.at](../../examples/a2rs/03_image_scraper.at)，范围、非目标、三端验证门禁与 Re-plan 条件完整，满足 `drafting` 准入条件。
- `stage: goal | plan_id: PLAN-1218 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1218/auto-lang | commit: 155c8a265e | next: work` — `/goal` 授权按标准流程在独立 worktree 中端到端交付 PLAN-1218（work、review、bounded repair、Specs 沉淀、merge 与归档清理）；已建 worktree `D:/autostack/.wt/lang-1218/auto-lang`（分支 `plan-1218-dev`）与证据目录 `D:/autostack/plan-artifacts/plan-1218/`。
- `stage: work | plan_id: PLAN-1218 | commit: dffcd99e925ac5e800452934eacac724b6d04b25 | outcome: pass` — 已完成 AV `Win32PlatformIo` 与 AC `collections-runtime/pio_net.rs` 流式 TLS 接缝、`httpclient.at` http<->https 重定向放行、`a2x-rust/print.rs` 跨模块 record `a2x_rt_clone_*` 修复、`03_image_scraper.at` 整支迁移及 `https_1218` 5 项三端验证；修复 `mn_pio_net_drain` 对 `resolve_tls_provider()` 的 COMDAT 引用后，`ac_1180_v01` 回归复跑 PASS。
- `stage: review | plan_id: PLAN-1218 | commit: dffcd99e925ac5e800452934eacac724b6d04b25 | outcome: pass` — 独立复审通过：`T-01..T-07` 与 `AC-1..AC-4` 全部兑现，12 个变更文件无 `docs/plans/attachments/`、无 >5MB 文件、无 workaround、PLAN-1218 新增文件零编译告警；规范 SHA-256：`docs/specs/stdlib/design/ace-url-and-http-client.md`=`91A97C6425EDB6743D0067A9988B6D49F73CE2DA83DDE88688E938C5C51ED57A`，`docs/specs/ace-migration/m2-stdlib-network.md`=`2BB9B1975B369EC0D9F9DB36D0B49E93E8BC469E7D1E26CF4FB570E412121CCE`。
- `stage: merged | plan_id: PLAN-1218 | commit: dffcd99e925ac5e800452934eacac724b6d04b25 | outcome: pass` — 已 `--ff-only` 合入 `master`，两份规范 SHA-256 与 worktree 复核完全一致。
- `stage: archived | plan_id: PLAN-1218 | status: archived | outcome: pass` — 已通过 `git mv` 移入 `docs/plans/archive/` 并更新 Design 72 与交付路线 §43 状态。
- `stage: cleaned | plan_id: PLAN-1218 | outcome: pass` — 路径对账：`wt-guard.ps1` 检查 `clean`，已移除 worktree `D:/autostack/.wt/lang-1218/auto-lang`、分支 `plan-1218-dev`、空组目录 `D:/autostack/.wt/lang-1218` 及 `D:/autostack/plan-artifacts/plan-1218/`（`wt_exists=False`, `artifacts_exists=False`），无散落构建/证据目录。

---

## 10. 归档与合并检查

- [x] 复审门禁通过（Checklist + Workaround 扫描 + 零告警）
- [x] Durable knowledge 已沉淀至 `docs/specs/stdlib/`
- [x] `status: archived` 并移入 `docs/plans/archive/`
