---
plan_id: PLAN-1369
status: archived
feature_name: M3 W3 A07d · 文件、路径与网络的平台行为
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components:
  - SD-01@docs/specs/ace-migration/m2-stdlib-io.md
  - SD-02@docs/specs/ace-migration/m2-stdlib-network.md
touched_goals:
  - M3-W3-A07d
affects: [ace-migration, stdlib, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1369] M3 W3 A07d · 文件、路径与网络的平台行为

## 0. 变更摘要

r2 · 补文件状态表、回环请求与读体分段断言及失败后清理步骤。 保留 T-01～07、V-01～05 和原 AC、SD 的对应关系。

使用独占临时目录和本机回环服务，让同一份普通 Auto 程序从 AV、直接 AC 和 A2R 访问真实文件系统与 HTTP 接口。复核差异、资源清理和错误后的再次调用。

## 1. 目标

区分成功空值与错误，读取字节和文件替换对实际磁盘成立。客户端正确处理分段、截断、超时、提前关闭与重试。按模块和平台分别报告实际支持。

## 2. 架构方案

从 `crates/core/src/source/packages/stdlib.rs` 装配 `stdlib/ace/sys/file.at`、`path.at` 与 `httpclient.at`，核 `crates/core/src/source/platform_io.rs` 的平台操作，按 `crates/av/tests/cases/httpclient_1184.rs` 的 `hc_1184_v04_consumer_*` 追到真实 AV / AC PE / A2R 消费者取证。用磁盘回读、服务端收到的字节及连接终态检查外部效果。

## 3. 技术栈

Auto、Rust conformance、平台操作、独占文件夹、系统分配端口的回环 HTTP/1.1。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07d 分工](../../design/strategy/v06-m3-wave3-language.md#a07d)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-16。专项合同见 [m2-stdlib-io](../../specs/ace-migration/m2-stdlib-io.md)、[m2-stdlib-network](../../specs/ace-migration/m2-stdlib-network.md)、[ace-url-and-http-client](../../specs/stdlib/design/ace-url-and-http-client.md)、[ace-filesystem-path-and-temp](../../specs/stdlib/design/ace-filesystem-path-and-temp.md)。

r1 取材于本仓 `fe9e44d049`。r2 在 `5a6f479f5c` 核过以下文件与入口。`crates/av/tests/cases/sys_d01_d06_1064.rs` 验证真实文件及路径，`platform_io_1039.rs` 有错误与权限恢复对照。1184 已测实际 Windows AV、AC、A2R 及 A2PY。文件读错可返回空串，不能只断言一个空值。HTTP 客户端携带分帧、超时和截断的不同结果。

**并行与授权**　可先准备临时目录和回环测试。接 [PLAN-1368](1368-m3-stdlib-surface-and-json-csv.md) T-01 的文件与网络范围再冻结样本。独占平台实测夹具和对应源文件。注册表变更先交 1368 对账。与 Aunix 桌面 Agent 协调目标与时段，绝不改系统安装。

本轮仅细化计划。实施时先核主检出当前授权和采用提交。1362、1363 已归档，参照 [1363 最终记录](1363-m3-call-defaults-and-closures.md#9-复审记录)，使用本树的实际分母。未获跨仓改动授权。

## 5. 详细设计

1. 核公开入口、实际 provider、目标及句柄归属。按 1064、1184 已承诺的 OS 和后端选择代表输入。保留 A2PY 原有对照。每次调用使用计划目录内的独有子目录及 `127.0.0.1:0`，服务就绪后才启动客户端，禁止外部网络依赖。
2. 同一源输入按实际后端编译运行。文件对比原始字节、路径、状态、错误码和清理。网络对比请求次数、请求路径、实际收到的字节、HTTP 状态和读取终态。全链路记录关闭与回收，不以包装退出码代替实际结果。
3. 失败后在同一进程再使用，核句柄和连接已释放。保留资源串行配置和超时上限。Windows 与专用 Linux 结果分别列出，未有执行环境时标未验并交平台负责人，已承诺而必须重验的项在拿到证据前不得签收。

### 5.1 T-01 · 冻结最小真实消费者

先接 1368 的 `std.file`、`std.path`、`std.httpclient` 三行。若上游只完成清点，先复核下列原测试能否实际进入对应后端。把用例、操作、宿主、后端、允许的 provider、原预期和未验理由列成表。不要按组名推断某个后端已经运行。

| 已有测试文件 | 先读的入口 | 用途 |
|---|---|---|
| [sys_d01_d06_1064.rs](../../../crates/av/tests/cases/sys_d01_d06_1064.rs) | `compile_sys`、`run_av_check`、`v02_d01_d06_a2r_cross_end`、`v02_d01_d06_a2py_cross_end` | 复用真实文件夹、Auto 输入、Rust 或 Python 产物与磁盘回读 |
| [AV platform_io_1039.rs](../../../crates/av/tests/cases/platform_io_1039.rs) 与 [native 同名测试](../../../crates/native/tests/cases/platform_io_1039.rs) | 先看 AV 的 `pio02_av_os_error_last_error_and_per_run_grant_restore`，再找原生真实运行路径 | 核权限恢复与平台错误。旧测试只说明其原操作，新增文件断言要接真实文件 API |
| [httpclient_1184.rs](../../../crates/av/tests/cases/httpclient_1184.rs) | `spawn_consumer_server`、`consumer_source`、`hc_1184_v04_consumer_av`、`_ac_pe`、`_a2r`、`_a2py` | 相同业务输入在不同产物中运行。沿用包选择、原有网络能力及宿主审计 |
| [平台操作](../../../crates/core/src/source/platform_io.rs) | `PLATFORM_SOURCE_OPS` | 只在怀疑派发或参数形态有误时，核公开调用到实际操作的映射 |

### 5.2 T-02 · 文件实验按顺序回读

在本轮独有子目录下准备源、目的和不存在的父目录。每个用例独占子目录。只在本案夹具里创建和替换文件。路径中的空格和中文按原例转义，预期字节由 Rust 端独立给出。

| 次序 | Auto 操作 | 独立观察 |
|---|---|---|
| 1 | 写入 `中文 文件.txt`，内容为 A、中、一个真实 NUL、Z | `write_text` 返回 0，文件长度 6，十六进制为 `41 E4 B8 AD 00 5A`。宿主直接读文件，不能把反斜线和数字 0 当 NUL |
| 2 | 读取上述文件、已存在空文件、缺失文件。复用 1064 的范围读取与非法 UTF-8 对照 | 逐字节核 NUL 后的 Z。空文件与缺文件的 `read_text` 都可能是空串，用 `exists`、`size`、`read_bytes` 区分。缺失文件大小为 -1，读取字节为 None |
| 3 | 对存在、缺失路径各调一次 `std.path.canonicalize`，向未建父目录写文件 | 已存在路径应指向同一文件，失败的公开 canonical 为空串，写失败 -1。平台层错误单列，禁止把底层代码直接当作公开返回值 |
| 4 | 目的内容为 OLD，先用不存在的源替换，再写一个内容为 NEW 的真实源做同卷替换 | 失败后原目的仍为 OLD。成功后独立回读完整 NEW。核 `file.at::replace_atomic` 对应的 `pf_replace` 约定，逐项记录源与目的状态 |
| 5 | 关闭后立即重开、读取，再在夹具内验证改名与清理 | 失败和成功分支均无遗留占用。保留原文件内容对照和资源终态，避免靠进程退出自动释放掩盖错误 |

若仅 Auto 读错而磁盘字节正确，先核读取范围、解码和字符串长度。若磁盘本身错误，从 `stdlib/ace/sys/file.at` 的打开、实际写入量、关闭返回值追下去。若仅一个后端失败，核该端的 provider、桥接长度与错误映射。

### 5.3 T-03 · 网络实验按发送、读体、关闭三段断言

沿 `hc_1184_v02_http_framing_headers_and_ipv6_av` 和 `hc_1184_v03_redirects_and_shared_deadline_av` 的原输入做定向对照。新增样本用 `127.0.0.1:0`，绑定成功后把实际端口传给消费者。按例核服务端看到的请求行、请求数和退出。给服务线程保留有限等待与清理路径，客户端提前拒绝时也能退出，不占用其他进程端口。

| 场景 | 服务端行为 | 客户端应观察到什么 |
|---|---|---|
| 定长与分块 | 独立发送两次同内容，例如 `hello`。一条定长，一条分块。拆开写入报头和正文 | 两次内容均为 5 个字节。不要要求每次 socket 读取恰等于单次写入长度 |
| 无体 | HEAD 给出非零 Content-Length 但不发体，另验 204 | 无正文，不等待不存在的字节，能及时关闭 |
| 冲突分帧 | 复用原 `/conflict` 响应 | `http_send` 失败，`HTTP_ERR_FRAMING() = -8` |
| 短体 | 复用原 `/trunc`，声明长度 10，只发 `abc` 后关闭 | 先确认 `http_send` 成功，再由 `http_body_read_text` 报 `HTTP_ERR_TRUNCATED() = -9`，不能把短体当作完整成功 |
| 超时、提前关闭、重试 | 在监听已就绪且确认请求后按原时间预算延迟响应。另按 `/early` 先读 4 字节再显式关闭。最后正常请求 | 超时为库级 `HTTP_ERR_TIMEOUT() = -6`。提前关闭前读到 4，统计 requested 和 received 均为 4。资源释放后正常请求成功 |

### 5.4 T-04 · 比较结果的顺序

按同一测试业务、不同端口和临时目录分别执行，保存输入模板及每端展开后的实际地址。先看服务器是否收到请求，再核报头、读体、错误码和清理。无请求时查能力、启动和端口，已有请求才检查协议层。区分无权限、用户提前关闭与进程超时。原有 A2PY 消费者保留。Linux 专属项列明所需目标、复现命令和责任方。只把相应平台的实际结果写进结论。

**路线交接**　回填 1368 的模块和平台归属，把宿主差异、最小输入、目标版本及实际结果交 A09 与对应平台负责人。应用窗口和系统镜像仍由 B/D 线验收。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07d) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 文件返回值补实际状态、独占路径和失败后恢复的跨端判据 | 避免混淆空值和读错 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-network.md` | HTTP 既有合同补跨端分段读取、截断和回收的实测入口与平台边界 | 保持平台归属可追踪 | AC-02、AC-03 |

## 6. 测试设计

**读法**　先看 [执行指南](../../guides/m3-wave3-language-execution.md#groups) 和本案 §5。按 T-01～04 分开做对照，T-05 汇总。不要整段无条件运行。下方 `$P` 使用计划材料目录下的示例轮次，执行时换成未占用的新轮次。

以下均为待执行项。下列命令列出主验收组。专测由表中指定文件接入相应 conformance 入口。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 1064 文件程序。独有中文路径写入含 NUL 的 UTF-8 文本、空文件及不存在的文件，交替读文本、字节和范围 | 写成功 0，字节与磁盘一致，NUL 后数据保留。空文件存在且大小为 0，缺文件不存在、大小为 -1。对照相同空文本返回 | AC-01 |
| V-02 | 已有目的文件，先以不存在的源做 `replace_atomic`，再用有效源替换。另测写到不存在父目录 | 失败返回原合同错误且旧目的字节不变。成功读到完整新内容。关闭后可立即重开和清理，无共享文件被修改 | AC-01、AC-03 |
| V-03 | 沿 1184 回环服务发送同一内容的分段 Content-Length、chunked 与无体响应。用服务端日志记录真实请求 | 有体两条路径逐字节相等，HEAD/204 不产出正文。服务端收到预期次数，客户端实际读完并关闭，不访问公网 | AC-02 |
| V-04 | 固定长度声明大于实际发送后关连接，另测冲突分帧及已就绪后延迟响应。以正常请求收尾 | 按现有 HTTP API 读到截断 -9、分帧 -8、超时 -6。区分库错误与测试进程超时。正常请求成功，未遗留服务线程或连接 | AC-02、AC-03 |
| V-05 | 跨 AV、直接 AC、A2R 复用同一来源与预期，保留 1184 的 A2PY 原腿。单列权限拒绝、提前关流、异常路径 | 记录实际 provider、平台、包来源、产物与输出。失败路径也有文件关闭、socket 释放及子进程终态，无长期句柄增长 | AC-03 |

**第一轮定向。** 先执行下方准备和两条原生导航命令，确认目标实际执行。若只排查一个失败，文件用 `v02_d01_d02_file_text_range_and_dir_names_av`，网络用 `hc_1184_v02_http_framing_headers_and_ipv6_av` 或 `hc_1184_v04_consumer_` 替代相应 `--test-name`，换独立的输出子目录。对照路径走完再运行最后一行完整组。应用程序预期的 -6、-8、-9 不允许作为测试驱动的成功退出码。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1369/auto-lang/before-01"
$groups = @('ace-av', 'ace-native', 'ace-stdlib')
cargo t @groups --prepare-only
if ($LASTEXITCODE -ne 0) { throw "prepare failed" }
cargo t ace-av --test-name sys_d01_d06_1064 --out "$P/file"
if ($LASTEXITCODE -ne 0) { throw "record file failure" }
cargo t ace-av --test-name httpclient_1184 --out "$P/http"
if ($LASTEXITCODE -ne 0) { throw "record HTTP failure" }
# T-05 完整原生组。
cargo t @groups --out "$P/verify"
```

**职责组**　准备清单保留在本树默认缓存，便于按组名复用子集。上述两个专测分别对应 `crates/av/tests/conformance.rs` 中的同名模块。先核 `--test-name` 实际选中项。新增用例以对应模块名接入。A2R 适配或源降层改动补 `ace-a2x`，触及 `crates/a2r-std` 才加 `a2r-std`。公共装配改动补 `ace-source ace-stdlib-full`，共享语言语义改变补 `case-av-language-parity case-ac-language-parity case-a2r-language-parity` 及真实下游。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

核对 nextest 逐例结果、子进程和实际产物。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 文件与路径覆盖内容、状态和替换失败保旧。每个适用后端均有磁盘独立回读。
- AC-02 · work · 网络覆盖成功、错误、超时与恢复，对端观测可区分短读、错误分帧和未发请求。
- AC-03 · work · 每条资源归属及终态可查，平台差异逐项说明。原有慢测和并发限制未被移除。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1369/auto-lang`、`plan-1369-dev`，按组补 auto-down。登记计划材料根目录的 owner、用途和状态，`$P` 指向其中的本轮目录。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。核 `sys_d01_d06_1064.rs`、`httpclient_1184.rs` 的夹具、目标和执行入口，接 1368 范围确认 V-01～05 的平台适用表（AC-01～03）。
  - 本步交付　交三行模块来源、测试名、实际产物与平台表。没有准备好相应 OS 时，明确仍能独立完成的部分。
- [x] T-02 · work · 接 T-01。沿 `file.at`、`path.at` 和 `crates/native/tests/cases/platform_io_1039.rs` 实现 V-01/02 的字节回读和失败保旧，补适用产物（AC-01）。
  - 本步交付　交含 NUL 的六字节对照、空与缺失文件的区别、替换失败前后旧目的字节及重开结果。
- [x] T-03 · work · 接 T-01。在 `crates/av/tests/cases/httpclient_1184.rs` 复用现有回环服务和真实应用，补 V-03/04 并查分帧与关闭路径（AC-02）。
  - 本步交付　交请求顺序、响应分段、客户端发送和读取阶段、错误码与线程收尾。
- [x] T-04 · work · 接 T-02/03。按 V-05 对照跨端实物、回收、重试及平台例外，按根因修复并回放原例，回传 1368 清单映射（AC-03）。
  - 本步交付　交实际端与原始退出、服务端次数、最后资源状态和成功重试的对应关系。
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
  - 本步交付　向 1368 和 A09 交本案确认的模块覆盖、原样保留的排除条件及平台未验项。
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
  - 交复审时写明候选提交和改前失败输入，让复审者从实际调用路径重新核验。若未通过，保留问题、修复提交和复验结果。
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。
  - 回读合入后的测试与规范文件，核计划归档链接。确认在途材料已折叠或有具名保留理由，不清理属于其他计划的目录。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1369 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: new · PLAN-1369 r2 · outcome: pass · next: work（确认实施后从 T-01 开始）。补文件状态表、回环请求与读体分段断言及失败后清理步骤。 本次仅核计划与命令，未执行产品测试。

2026-12-17 · stage: T-01 · baseline & platform applicability · inherited_1368_commit: `4b08a0e4a7f5f58ae0830ad772f4fa17c4b453ba`。
- **三行平台适用与实跑入口表**（Windows x64 MSVC 实跑 AV / 直接 AC PE / A2R `rustc` / A2PY；Linux/WSL 按 2026-11-14 用户裁定在本环境排除、交专用 Linux 环境复验）：
  | 公开模块 | 注册与实现 | 允许 provider / 能力门 | 已有实证入口（`before-01` 基线） | 目标与平台适用范围 |
  |---|---|---|---|---|
  | `std.file` | `stdlib_sys_files` → `stdlib/ace/sys/file.at` | Auto (`#in sys is current` 分发 `sysplat_win`/`sysplat_lnx`/`sysplat_mac`)；能力门 `platform.file` | `ace-av::sys_d01_d06_1064` (`v02_d01_d02_file_text_range_and_dir_names_av`、`v02_d01_d06_a2r_cross_end`、`v02_d01_d06_a2py_cross_end`、`plan1337_...`)；`ace_native::platform_io_1039` | AV / AC PE / A2R / A2PY（Windows 本轮四端补齐 NUL 6B、empty vs missing、`replace_atomic` 失败保旧与权限恢复）；Linux 交专用 Linux 环境 |
  | `std.path` | `stdlib_sys_files` → `stdlib/ace/sys/path.at` | Auto (`sysplat_{win,lnx,mac}::pf_canonical`)；能力门 `platform.file.path` | `sys_d01_d06_1064::v02_d03_d06_env_path_process_av`；`stdlib/sys/fs_file_path.case.ad` | AV / AC PE / A2R / A2PY（`canonicalize`/`canonical` 缺失返 `""`，缺失父目录写返 `-1`）；Linux 交专用 Linux 环境 |
  | `std.httpclient` | `stdlib_http_files`（opt-in）→ `stdlib/ace/sys/httpclient.at` | Auto + `net_tcp_*` / `*_deadline`；能力门 `platform.net.*` | `ace-av::httpclient_1184` (`hc_1184_v02_*`、`v03_*`、`hc_1184_v04_consumer_{av,ac_pe,a2r,a2py}`) | AV / AC PE / A2R / A2PY（本轮四端同源补齐定长/分块、HEAD/204、`/conflict -8`、`/trunc -9`、`/slow -6`、`/early` 与回收重试）；Linux 交专用 Linux 环境 |

2026-12-17 · stage: review & merge · PLAN-1369 · outcome: merged & archived。
- **V-01..V-05 实证汇总（交付提交 `b7ee185bbfb737cd9ebd19d601b5bbcc131245c7`，合入提交 `607ec937fafd234a301be0bf4a46cdfe9639b853`）**：
  - `V-01` / `V-02`（文件与路径四端实盘对照 + `replace_atomic` 失败保旧 + 重开清理）：`crates/av/tests/cases/sys_d01_d06_1064.rs::plan1369_v01_v02_file_path_nul_replace_and_reopen_cross_end`（`7.308s`，`PASS`）在 Windows x64 MSVC 下的 **AV**、**直接 AC PE**（`audit_ordinary_pe_imports` 零 `ws2_32.dll`）、**A2R（`rustc`）** 与 **A2PY（Python）** 各独占临时目录实跑同一份源码：`"中文 文件.txt"` `"A中\0Z"` 宿主 `std::fs::read` 均得精确 6 字节 `[0x41, 0xE4, 0xB8, 0xAD, 0x00, 0x5A]`；`empty.txt` vs `missing.txt` 以 `exists`/`size`/`read_bytes` 严格区分；`canonicalize`/`canonical` 缺失返 `""`，无父目录 `write_text` 返 `-1`；`replace_atomic` 缺失源保旧 `"OLD"`，有效源替换后读回 `"NEW"` 且删目录无残留句柄。
  - `V-03` / `V-04`（HTTP 分段定长/分块、HEAD/204、冲突 `-8`/截断 `-9`/超时 `-6`、早关与恢复）：`crates/av/tests/cases/httpclient_1184.rs::plan1369_v03_v04_v05_http_framing_errors_recovery_cross_end`（`PASS`）先遇首败为原 `compile_sys_http_minimal` 静态白名单漏列 `std.datetime`（因 `time.at` 依赖 `std.datetime`）；改由 A2R/A2PY 腿直接走全量 `compile_sys` 后在 **AV**、**直接 AC PE**（`audit_ordinary_net_pe_imports` 合规）、**A2R** 与 **A2PY** 四端各对独占 `127.0.0.1:0` 服务完成全部 9 请求全绿，服务端实录准确请求序列且无残留线程或套接字。
  - `V-05`（权限 fail-closed 与同目标恢复）：`plan1369_v05_file_unauthorized_and_recovery_av`（`1.235s`，`PASS`，无 `platform.file` 拒后不写盘，恢复授权成功写 `"ok-1369"`）与 `plan1369_v05_http_unauthorized_no_request_and_recovery_av`（`1.371s`，`PASS`，无 `platform.net.connect` 拒前服务端连接数 `0`，恢复授权连接数 `1`）。
- **冻结测试并集（`final-01/verify`，`wall_seconds = 311.694s`，`gate_passed = True`）**：
  - `rustfmt --check crates/av/tests/cases/sys_d01_d06_1064.rs crates/av/tests/cases/httpclient_1184.rs` PASS；零 `#ignore` 新增，零核心运行库绕行。
  - `ace-av`：`PASS`（`executed=2600`，`excluded=1`，`prep=7.07s`，`run=222.55s`，`total=229.62s`）。
  - `ace-native`：`PASS`（`executed=540`，`excluded=0`，`prep=14.42s`，`run=61.26s`，`total=75.68s`）。
  - `ace-stdlib`：`PASS`（`executed=2`，`excluded=0`，`prep=1.41s`，`run=3.03s`，`total=4.44s`）。
- **规范落点、A09 交接与收尾对账**：
  - 规范落点：`SD-01`（[m2-stdlib-io.md](../../specs/ace-migration/m2-stdlib-io.md) §6.1）与 `SD-02`（[m2-stdlib-network.md](../../specs/ace-migration/m2-stdlib-network.md)），并同步 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07d) 与 [总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)。
  - 交 A09 与平台负责人：`std.file`/`std.path`/`std.httpclient` Windows x64 MSVC 四端已闭合；Linux/WSL 用例按 2026-11-14 用户裁定在本环境排除，待专用 Linux 环境按 `PLAN-1063` 与平台合同入口复验。
  - 收尾对账：`D:/autostack/.wt/lang-1369/{auto-lang,auto-down}` 经 `wt-guard.ps1` 验证 `clean` 后连同 `plan-1369-dev` 一并移除；`D:/autostack/plan-artifacts/plan-1369`（`110` 个文件 / `333301925` 字节）已整体删除并刷新 `.retention/policy.json`，无外部散落输出目录。

2026-12-17 · stage: merge closeout · PLAN-1369 · outcome: links repaired。归档后复核发现计划正文 `18` 处本地相对链接仍按 `docs/plans/` 旧深度或归档内重复的 `archive/` 前缀解析，且 [v06-m3-wave3.md](../../design/strategy/v06-m3-wave3.md) 的语言线分工行 1369 链接仍指向旧活动路径。本次仅修计划内 `design/specs/guides/scripts/crates` 与同目录 `1363` 相对链接及该路线图链接；复核计划内全部本地链接（含本回执 `24` 处）、`8` 处锚点全部可解析，全仓 `5` 处指向 1369 归档文件的反向链接均可达，不改实现、测试、规范内容或 `archived` 状态。

## 10. 待澄清事项

Linux 侧按现行公开合同和实际改动列明须重验的入口，先由平台负责人确认可用专用目标和窗口。不同 OS 的路径文本不做逐字符等同，比较等价文件行为与已规定的错误语义。
