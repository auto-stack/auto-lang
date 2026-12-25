# M4 工程只检查入口 `m4-project-check`

[PLAN-1440](../plans/1440-m4-aace-project-check.md) · [源码前端规范](../specs/auto-ac/aac-source-frontend.md) · 仅研发线 `aace-dev`

编辑器宿主把一个工程**未保存**的全文交给独立的检查进程，取回带文件与字节区间的诊断。被检查的用户程序不会执行。本页是研发接口与运行说明；接入编辑器由 UI 仓另案验收。

## 分工

- **Auto** 负责诊断。`aac/source/check_response.at` 从真实的 `project_check` 结果（文件表、源码、AST、原始行）投影每一个字段，不解析 `diagnostic_report`，也不从错误文本猜位置。
- **宿主**只负责版本化请求、隔离的快照目录、启动工具和解码响应（`tests/aac-syntax/examples/m4-project-check.rs`）。
- **接收方**重新核对整份快照、取消状态和受影响文件清单，只给有效版本发布或清空。

一个进程处理一个请求，可独立于长寿命会话使用。本入口**不提供**声明索引、测试发现和通用编译，这些仍由既有入口负责；组件事件拒绝（未知消息、实参数量、实参类型、处理器形参类型）随 `project_check` 一起返回（PLAN-1454）。

## 构建与准备

在仓库根目录执行，`$P` 为本轮材料目录（如 `~/autostack/plan-artifacts/plan-1440`）。

```bash
cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-project-check
cargo run --offline --locked -p ace-aac-syntax-conformance --example m4-project-check -- prepare --out "$P/frontend/rules-v1" --config rules-v1
cargo run --offline --locked -p ace-aac-syntax-conformance --example m4-project-check -- prepare --out "$P/frontend/rules-age-component-v1" --config rules-age-component-v1
cargo run --offline --locked -p ace-aac-syntax-conformance --example m4-project-check -- prepare --out "$P/frontend/rules-age-package-v1" --config rules-age-package-v1
```

`prepare` 按配置把对应的 1429 锁定生成包编译一次并落盘（约 16–21 s），目录必须是新的，产物为 `units.bin`、`MANIFEST`、`IDENTITY`，标准输出打印生成包身份（blake3）。`MANIFEST` 记录 `config` 行（省略时视为 `rules-v1`）。身份绑定闭包源码与全部单元字节。

| 配置标识 | 1429 锁定 profile | 用途 |
|---|---|---|
| `rules-v1`（默认） | `aac` | 普通 Auto 工程诊断 |
| `rules-age-component-v1` | `age-component` | AGE 组件工程诊断与事件实参检查 |
| `rules-age-package-v1` | `age-package` | AGE 包工程诊断与事件实参检查 |

`check` 每次启动都重新核对目录身份、单元字节、配置标识和工具自身内嵌的源码。请求中的 `config` 若不在上表则以 `rejected config-unknown`（退出码 2）拒绝，与生成包 `MANIFEST` 的 `config` 不符则以 `rejected config-mismatch`（退出码 2）拒绝，两者均在物化快照前返回。生成包由别的源码构建时拒绝并报 `frontend-stale`，改动过则报 `frontend-corrupt`，所以改过 `aac/` 下源码后要重新 `prepare`。

> **范围边界（PLAN-1454 r3）**：组件配置覆盖 1429/1451 锁定 `age-component` / `age-package` profile 可接受的 AGE 组件写法；仅 Gen1 手写 `aac` 文法接受的写法（如组件旁 `type` 记录声明、`child { onclick: … }`、`if` 表达式作发送实参）仍由 1450 `m4-checked-events` 验收，差异登记为 `D-M4-1454-LOCKED-PROFILE-SUBSET`。

## 发起一次检查

```bash
m4-project-check check --frontend "$P/frontend" [--snap-root <目录>] < 请求 > 响应
```

- 请求从标准输入读入，标准输出**只有一帧**响应，日志只写标准错误。
- 快照目录按请求创建在 `--snap-root`（默认 `AUTO_PLAN_ARTIFACTS`，再退到系统临时目录），检查结束后无论成败都删除。
- 退出码：`0` 成功，`2` 请求被拒，`3` 检查失败或生成包不可用。

### 请求

首行 `M4PC/1 request <n>`，随后恰好 n 字节记录。每行一条记录，字段以制表符分隔，值做转义：`\\`、`\t`、`\n`、`\r`。

| 记录 | 含义 |
|---|---|
| `version 1` | 请求版本 |
| `request <id>` | 请求号，原样回传 |
| `package <包>` | 工程包名 |
| `entry <文件名>` | 入口文档 |
| `config <标识>` | 配置标识，绑定进结果 |
| `frontend <64 位十六进制>` | 调用方认定的生成包身份 |
| `probe <名称>` | 可选，对真实诊断行做故障探针（研发用） |
| `files <数量>` | 文档数 |
| `file <文件名> <版本> <打开代> <原文字节>` | 每个文档一行，顺序即 inventory |

最小请求示例（Python 生成，`$ID` 为 `prepare` 打印的身份）：

```python
import os, sys
esc = lambda b: b.replace(b"\\", b"\\\\").replace(b"\n", b"\\n").replace(b"\r", b"\\r").replace(b"\t", b"\\t")
body = b"".join([
    b"version\t1\n", b"request\treq-1\n", b"package\tws\n", b"entry\tmain.at\n",
    b"config\trules-v1\n", b"frontend\t" + os.environ["ID"].encode() + b"\n", b"files\t2\n",
    b"file\tmain.at\t1\t1\t" + esc(b"use ws.util.hello\nfn main() int { return hello() }\n") + b"\n",
    b"file\tutil.at\t2\t1\t" + esc(b"pub fn hello() int { return nosuch }\n") + b"\n",
])
sys.stdout.buffer.write(b"M4PC/1 request %d\n" % len(body) + body)
```

请求在任何物化之前按名称拒绝：重复的文档或字段、越界的版本号与打开代、非纯文件名、未知字段、坏转义、缺件、入口不在清单里、未知生成包，以及限额（文档数 ≤ 64、单文件 ≤ 512 KiB、总量 ≤ 4 MiB、请求体 ≤ 8 MiB）。

### 响应

```
M4PC/1 <ok|failed|rejected> <代码> <n> <blake3>\n
<n 字节载荷>
M4PC/1 end <摘要前 16 位>\n
```

`ok` 的载荷先列 Auto 记录，再列宿主记录：

| 记录 | 含义 |
|---|---|
| `request` `package` `entry` `config` `frontend` | 回传的请求身份 |
| `documents` `snapshot` | 1431 的文档集与快照键 |
| `status publish\|diagnostics` | 可发布的空结果，或有诊断（含 `CHECK event <n>`，代码 `source.type-mismatch`、`source.age.*`） |
| `outcome <...>` | `project_check` 的原样结果行 |
| `affect <序号> <文件> <版本> <打开代>` | 受影响的每个文档 |
| `diag <序号> <阶段> <代码> <文件> <起>..<止> <来源类> <声明种类> <声明区间> <原文切片>` | 有位置的诊断，区间是文件内半开**字节**区间，文件末尾的空区间合法 |
| `unloc <序号> <阶段> <代码> <原因> <文件或 ?>` | 无位置的诊断，保留阶段与代码，原因为 `UNKNOWN-FILE`、`UNKNOWN-ROW`、`OWNER-MISMATCH`、`BAD-BOUNDARY` |
| `tool-sources` `frontend` `elapsed-ms` `snapshot-dir` | 宿主记录 |

### 三类结果可区分

| 结果 | 表现 |
|---|---|
| 传输错误 | 没有帧、帧头损坏、长度不足、摘要不符、缺尾行、尾行后还有字节、退出码与帧不一致 |
| 检查失败 | `failed` 帧，退出码 3：工具自身出错（`check-error`）、生成版给出硬失败（如关闭了被导入的文档，`check-failed`）、Auto 载荷与请求对不上（`payload-*`） |
| 空结果 | `ok publish`，零诊断，用于清空 |

`rejected` 帧（退出码 2）表示请求被拒，同样不能读成空结果。

### 接收规则

1. 已取消则不发布也不清空。
2. 帧必须完整，且退出码与帧一致。
3. 响应的受影响文档集必须等于当前打开的文档集，逐个核对版本与打开代。入口文档不符为 `StaleEntry`，其余文档不符为 `DocumentsChanged`。
4. 配置与生成包身份必须与当前一致，否则为 `ConfigChanged` / `FrontendChanged`。
5. 通过后，受影响的每个文档都写入新的计数，计数为 0 即清空。

任一步不通过，已发布的内容原样保留。

## 验证

```bash
M4PC_TOOL="$PWD/target/debug/examples/m4-project-check" \
  M4PC_FRONTEND="$P/frontend/rules-v1" \
  M4PC_COMPONENT_FRONTEND="$P/frontend/rules-age-component-v1" \
  cargo test --offline --locked -p ace-aac-syntax-conformance --example m4-project-check -- --test-threads=4
```

测试只运行已构建的真实产物，不在测试函数里编译。缺少或陈旧的输入会报具名的 `PREPARATION MISSING` / `PREPARATION STALE`。`--test-threads=4` 限制同时运行的用例数（一个用例可同时起多个检查进程）；不限制时多个用例同时起进程会互相挤占，单例接近 10 s。

## 实测范围

Spark Linux ARM64。单次 `check` 约 4.1 s，其中加载生成版 0.5 s，其余是生成版在 AV 上的真实检查。

未验证：Windows、Aunix、真实编辑器宿主接入。
