---
plan_id: PLAN-1332
status: archived
feature_name: 受检 Rust 后端的同步 Bearer HTTP
author: [codex]
created_at: 2026-12-11
updated_at: 2026-12-11
plan_revision: 1
current_step: 4
total_steps: 4
supersedes_spec_components: [docs/specs/auto-lang/trans/design/http-client-lowering.md, docs/specs/a2r-std/design/http-client-runtime.md]
new_spec_components: []
touched_goals: []
---

# PLAN-1332 受检 Rust 后端的同步 Bearer HTTP

## 0. 变更摘要

通过正确的执行边界在受检 Rust Web 后端调用同步 Bearer HTTP。

## 1. 目标

保留已有公开 ABI、发送顺序、状态码、HTTP 错误和 `last_status`。解除 [AutoUI PLAN-185](../../../../auto-ui/docs/plans/185-checked-merged-rust-backend.md) 与 [OS-062](../../../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) 的实测阻断。

## 2. 架构方案

同步 facade 将 HTTP 工作交给现有独立内核。在多线程 Tokio 调用边界让出当前工作线程的异步调度职责，单线程调用方等待独立内核完成。请求完成后，在原调用线程写入既有 `last_status`。现有严格装配依赖原签名。

## 3. 技术栈

`a2r-std`、Tokio、现有 HTTP 内核和 loopback 对端。

## 4. 需求分析与背景调查

Linux 最小复现的 HTTP 端点调用同步伴生函数。生成的函数真实调用 `post_bearer_sync`，在 Tokio Axum 请求内经 `client::execute_blocking` 嵌套驱动并 panic。环境变量、JSON 真值、SQLite 两连接与回滚、时间、上传和文件均在该请求之前验证。通用内核阻塞入口的异步调用拒绝是原合同。

## 5. 详细设计

`a2r-std` 与 `auto-host-runtime` 的同步 Bearer facade 共用同一个运行时边界。各自保留请求组装与错误映射。保留原内核的请求约束及通用阻塞入口。对已有同步业务体按既有请求类型和返回值执行。失败时在原线程写状态 0。

### 规范增量

SD-01 更新 [发射契约的上下文判定](../../specs/auto-lang/trans/design/http-client-lowering.md#async-上下文判定in_async_ctx)
与 [运行时的调用与兼容矩阵](../../specs/a2r-std/design/http-client-runtime.md#调用与兼容矩阵)。
原条目将同步 helper 的受检宿主调用统一描述为嵌套 panic。新条目按 AC-01 至 AC-03
记录同步 Bearer facade 的执行边界、状态写回及通用内核保护。严格装配规则延续。

## 6. 测试设计

使用同一受检最小 API 和真实 loopback 对端在 Windows、Linux 核对方法、Bearer 头、请求正文及 202 响应。增加当前线程和多线程 Tokio 入口的运行对照及请求失败状态。检查通用阻塞入口旧用例。

## 7. 验收标准

- AC-01 两端同步 Bearer 在受检合并后端请求内成功，无嵌套运行时 panic。
- AC-02 已有参数、返回类型、状态、错误和请求顺序保持一致，严格装配通过。
- AC-03 通用内核有意拒绝嵌套的旧测试仍通过。

## 8. 执行步骤

- [x] T-01 复现并定位同步 Bearer 调用边界。
- [x] T-02 修正 facade 并验证同步及两类异步宿主。
- [x] T-03 跑 Windows/Linux 受检最小复现，记录上游提交。
- [x] T-04 独立复审并交回 PLAN-185 与 OS-062。

## 9. 复审记录

- `stage: new` · `PLAN-1332 r1` · `outcome: pass` · `next: work`。实际 A2R 产物的同步调用触发 Tokio 嵌套保护，现有受检标准库修复授权涵盖此阻断。

- Linux 原生复现确认生成体调用 `auto_host_runtime::a2r_std::http` 的嵌入 facade。直接 facade 的修复尚未覆盖该消费者，因此两处接到同一执行边界。

- Linux 最终候选 `5a793455e7` 在直接 facade 测试通过多线程和单线程 Tokio、真实请求、传输失败及调用线程状态回读（5.05 秒）。既有同步调用测试与通用阻塞内核的故意 panic 对照均通过。Linux 受检合并后端最小复现实际收到 202，并同时通过 JSON、SQLite、时间、上传、文件及非法装配负例。

- Windows 最终候选与 Linux 运行同一最小 API。Windows 工具编译 15.369 秒，准备共享库及运行复现合计 12.595 秒，退出码 0。两端真实请求均通过，故意失效的标准库导入回到严格装配拒绝。Windows 首次 SDK 覆盖保留旧时间戳，Cargo 复用了旧的嵌入库。核对四份修改文件的 SHA256 后刷新测试用 SDK 的文件时间，重新编译两侧产物，再验证当前提交。

- `stage: review` · `outcome: pass`。独立复审绑定实现 `5a793455e7`，规范增量 `906efdb877`，Plan 链接 `be96b5f58a`。 [最终复审](../../reviews/1332-synchronous-bearer-runtime-boundary-review.md)

- 合入门在复审等价变基后的冻结树执行 `cargo t a2r-std http auto-host-runtime`。三个固定组最终均通过，32.207 秒。首轮已有 PLAN-727 raw upload 测试在 Windows 提前关 socket 后读响应失败。测试桩现在完整读取并断言 300 字节请求再回包，保留状态和长度判据。独立补复审通过 `d02397a214` 与 `312a00f936`，等价变基对应 `29846c1ae2` 与 `0835fcd1fa`。

- `stage: merge` · `landed` · `canonical_verified`。本地 master 已快进并核验两份规范，生产实现 `5fa646694e` 可追溯至复审实现。 [交付报告](../reports/1332-synchronous-bearer-runtime-boundary.md)

## 10. 待澄清事项

无。
