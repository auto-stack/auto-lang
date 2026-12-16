---
plan_id: PLAN-1369
status: drafting
feature_name: M3 W3 A07d · 文件、路径与网络的平台行为
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [ace-migration, stdlib, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1369] M3 W3 A07d · 文件、路径与网络的平台行为

## 0. 变更摘要

使用独占临时目录和本机回环服务，让同一份普通 Auto 程序从 AV、直接 AC 和 A2R 访问真实文件系统与 HTTP 接口。复核差异、资源清理和错误后的再次调用。

## 1. 目标

区分成功空值与错误，读取字节和文件替换对实际磁盘成立。客户端正确处理分段、截断、超时、提前关闭与重试。按模块和平台分别报告实际支持。

## 2. 架构方案

从 `crates/core/src/source/packages/stdlib.rs` 装配 `stdlib/ace/sys/file.at`、`path.at` 与 `httpclient.at`，核 `crates/core/src/source/platform_io.rs` 的平台操作，按 `crates/av/tests/cases/httpclient_1184.rs` 的 `hc_1184_v04_consumer_*` 追到真实 AV / AC PE / A2R 消费者取证。用磁盘回读、服务端收到的字节及连接终态检查外部效果。

## 3. 技术栈

Auto、Rust conformance、平台操作、独占文件夹、系统分配端口的回环 HTTP/1.1。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07d 分工](../design/strategy/v06-m3-wave3-language.md#a07d)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-16。专项合同见 [m2-stdlib-io](../specs/ace-migration/m2-stdlib-io.md)、[m2-stdlib-network](../specs/ace-migration/m2-stdlib-network.md)、[ace-url-and-http-client](../specs/stdlib/design/ace-url-and-http-client.md)、[ace-filesystem-path-and-temp](../specs/stdlib/design/ace-filesystem-path-and-temp.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`crates/av/tests/cases/sys_d01_d06_1064.rs` 验证真实文件及路径，`platform_io_1039.rs` 有错误与权限恢复对照。1184 已测实际 Windows AV、AC、A2R 及 A2PY。文件读错可返回空串，不能只断言一个空值。HTTP 客户端携带分帧、超时和截断的不同结果。

**并行与授权**　可先准备临时目录和回环测试。接 [PLAN-1368](1368-m3-stdlib-surface-and-json-csv.md) T-01 的文件与网络范围再冻结样本。独占平台实测夹具和对应源文件。注册表变更先交 1368 对账。与 Aunix 桌面 Agent 协调目标与时段，绝不改系统安装。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 核公开入口、实际 provider、目标及句柄归属。按 1064、1184 已承诺的 OS 和后端选择代表输入。保留 A2PY 原有对照。每次调用使用计划目录内的独有子目录及 `127.0.0.1:0`，服务就绪后才启动客户端，禁止外部网络依赖。
2. 同一源输入按实际后端编译运行。文件对比原始字节、路径、状态、错误码和清理。网络对比请求次数、请求路径、实际收到的字节、HTTP 状态和读取终态。全链路记录关闭与回收，不以包装退出码代替实际结果。
3. 失败后在同一进程再使用，核句柄和连接已释放。保留资源串行配置和超时上限。Windows 与专用 Linux 结果分别列出，未有执行环境时标未验并交平台负责人，已承诺而必须重验的项在拿到证据前不得签收。

**路线交接**　回填 1368 的模块和平台归属，把宿主差异、最小输入、目标版本及实际结果交 A09 与对应平台负责人。应用窗口和系统镜像仍由 B/D 线验收。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a07d) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 文件返回值补实际状态、独占路径和失败后恢复的跨端判据 | 避免混淆空值和读错 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-network.md` | HTTP 既有合同补跨端分段读取、截断和回收的实测入口与平台边界 | 保持平台归属可追踪 | AC-02、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出主验收组。专测由表中指定文件接入相应 conformance 入口。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 1064 文件程序。独有中文路径写入含 NUL 的 UTF-8 文本、空文件及不存在的文件，交替读文本、字节和范围 | 写成功 0，字节与磁盘一致，NUL 后数据保留。空文件存在且大小为 0，缺文件不存在、大小为 -1。对照相同空文本返回 | AC-01 |
| V-02 | 已有目的文件，先以不存在的源做 `replace_atomic`，再用有效源替换。另测写到不存在父目录 | 失败返回原合同错误且旧目的字节不变。成功读到完整新内容。关闭后可立即重开和清理，无共享文件被修改 | AC-01、AC-03 |
| V-03 | 沿 1184 回环服务发送同一内容的分段 Content-Length、chunked 与无体响应。用服务端日志记录真实请求 | 有体两条路径逐字节相等，HEAD/204 不产出正文。服务端收到预期次数，客户端实际读完并关闭，不访问公网 | AC-02 |
| V-04 | 固定长度声明大于实际发送后关连接，另测冲突分帧及已就绪后延迟响应。以正常请求收尾 | 按现有 HTTP API 读到截断 -9、分帧 -8、超时 -6。区分库错误与测试进程超时。正常请求成功，未遗留服务线程或连接 | AC-02、AC-03 |
| V-05 | 跨 AV、直接 AC、A2R 复用同一来源与预期，保留 1184 的 A2PY 原腿。单列权限拒绝、提前关流、异常路径 | 记录实际 provider、平台、包来源、产物与输出。失败路径也有文件关闭、socket 释放及子进程终态，无长期句柄增长 | AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1369"
$groups = @('ace-av', 'ace-native', 'ace-stdlib')
cargo t @groups --prepare-only
if ($LASTEXITCODE -ne 0) { throw "prepare failed" }
cargo t ace-av --test-name sys_d01_d06_1064 --out "$P/file"
if ($LASTEXITCODE -ne 0) { throw "record file failure" }
cargo t ace-av --test-name httpclient_1184 --out "$P/http"
if ($LASTEXITCODE -ne 0) { throw "record HTTP failure" }
cargo t @groups --out "$P/verify"
```

**职责组**　准备清单保留在本树默认缓存，便于按组名复用子集。上述两个专测分别对应 `crates/av/tests/conformance.rs` 中的同名模块。先核 `--test-name` 实际选中项。新增用例以对应模块名接入。A2R 适配或源降层改动补 `ace-a2x`，触及 `crates/a2r-std` 才加 `a2r-std`。公共装配改动补 `ace-source ace-stdlib-full`，共享语言语义改变补 `case-av-language-parity case-ac-language-parity case-a2r-language-parity` 及真实下游。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

核对 nextest 逐例结果、子进程和实际产物。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 文件与路径覆盖内容、状态和替换失败保旧。每个适用后端均有磁盘独立回读。
- AC-02 · work · 网络覆盖成功、错误、超时与恢复，对端观测可区分短读、错误分帧和未发请求。
- AC-03 · work · 每条资源归属及终态可查，平台差异逐项说明。原有慢测和并发限制未被移除。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1369/auto-lang`、`plan-1369-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。核 `sys_d01_d06_1064.rs`、`httpclient_1184.rs` 的夹具、目标和执行入口，接 1368 范围确认 V-01～05 的平台适用表（AC-01～03）。
- [ ] T-02 · work · 接 T-01。沿 `file.at`、`path.at` 和 `crates/native/tests/cases/platform_io_1039.rs` 实现 V-01/02 的字节回读和失败保旧，补适用产物（AC-01）。
- [ ] T-03 · work · 接 T-01。在 `crates/av/tests/cases/httpclient_1184.rs` 复用现有回环服务和真实应用，补 V-03/04 并查分帧与关闭路径（AC-02）。
- [ ] T-04 · work · 接 T-02/03。按 V-05 对照跨端实物、回收、重试及平台例外，按根因修复并回放原例，回传 1368 清单映射（AC-03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1369 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

Linux 侧按现行公开合同和实际改动列明须重验的入口，先由平台负责人确认可用专用目标和窗口。不同 OS 的路径文本不做逐字符等同，比较等价文件行为与已规定的错误语义。
