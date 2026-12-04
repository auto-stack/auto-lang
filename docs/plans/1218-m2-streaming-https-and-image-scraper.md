---
id: 1218
title: "M2 流式 HTTPS 与真实脚本迁移（03_image_scraper.at）"
status: drafting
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

- [ ] `T-01`: 冻结 `sys.tls` L1 端口契约与错误码映射（握手失败、证书不匹配、超时、EOF）。
- [ ] `T-02`: 实现 `AV`（`stdlib/ace/avrs/`）与 `AC` 宿主侧 `sys.tls` provider，并复用/对齐 `1195` 的 `A2R` TLS 能力。
- [ ] `T-03`: 在 `std.http` 接入 `https://` 传输接缝，保持 `1184` 有界响应体与重定向预算不变。
- [ ] `T-04`: 补充纯 Auto 单元测试与本地自签 CA 环回 HTTPS 集成测试（覆盖正常流式下载、大响应体截断、证书主机名不匹配拒绝）。
- [ ] `T-05`: 整支迁移 `examples/a2rs/03_image_scraper.at` 至新版 ACE 标准库并验证 `AV` / `AC` / `A2R` 编译运行。
- [ ] `T-06`: 向 [PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 提交 Windows 三端组合证据（并在 Linux VM 验证可复用路径）。
- [ ] `T-07`: 更新相关 `docs/specs/stdlib/` 契约文档并完成独立复审门禁。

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

_待 `executing` 阶段填写命令、退出码与关键输出摘要。_

---

## 8. 遗留债务与风险（Debt & Risks）

- 风险：不同平台 TLS 根证书库差异较大，需在测试中强制使用显式测试 CA 避免外网依赖与环境漂移。

---

## 9. 复审与规划自检记录

- `stage: new`（2026-12-04）：已核对前置归档 [PLAN-1184](archive/1184-m2-url-and-http-client.md)、[PLAN-1195](archive/1195-ace-a2r-controlled-host-streaming-network.md) 及 [03_image_scraper.at](../../examples/a2rs/03_image_scraper.at)，范围、非目标、三端验证门禁与 Re-plan 条件完整，满足 `drafting` 准入条件。

---

## 10. 归档与合并检查

- [ ] 复审门禁通过（Checklist + Workaround 扫描 + 零告警）
- [ ] Durable knowledge 已沉淀至 `docs/specs/stdlib/`
- [ ] `status: archived` 并移入 `docs/plans/archive/`
