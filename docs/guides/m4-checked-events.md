# M4 受检事件导出与外部调用

PLAN-1450 的生产方交付说明。`m4-checked-events` 把一个受检事件检查变成 v1 请求/响应协议，供测试工程外的进程按命令和输入文件消费；应用会话切换与组件发射分别由 UI-290、UI-291 实施，本指南不代签它们。

## 1. 版本与准备

- 平台：仅在 Spark Linux ARM64 研发线验证。Windows 与 Aunix 迁移不在此案范围。
- 生产方由已准备的 Gen1 编译入口提供：先用 [1406 §9](../plans/archive/1406-m35-spark-aac-native.md) 或 1449 交件准备 `AAC1053_GEN1_DIR`（本 Plan 材料目录为 `plan-artifacts/plan-1450/`，不得借用其他在案的制备目录）。设置 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`。
- 工具与消费样例在同一 `ace-aac-syntax-conformance` 包内构建（均不依赖语言测试模块）：

```bash
cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events
cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events-consumer
```

- 从制备目录生成身份文件。`package` 是 `compile.manifest` 首行的编译器源码闭包指纹，`compiler` 是第二行（可执行件 BLAKE3），`checker` 是 `m4ce-event/1`；工具会重算可执行件摘要并拒绝被篡改的清单或二进制：

```bash
P=~/autostack/plan-artifacts/plan-1450
target/debug/examples/m4-checked-events prepare --gen1 "$AAC1053_GEN1_DIR" --out "$P/identity.json"
```

`prepare` 成功退出 0；清单或入口缺失/损坏时退出 3，不写入身份文件。生产方目录还经与进程内消费者相同的准入：`compile.manifest` 须为 `gen1-compile-manifest/3` 且模式为公开的 `debug` 或 `release`，路径/后端/作用/目标/ABI 须与模式一致；对照专用的 `baseline-a2r` 与旧两行清单以 `producer-manifest-refused` 退出 3（PLAN-1454）。

## 2. 请求与响应协议

协议名 `M4CE/1`。一次 `check` 只处理一个请求：

```bash
target/debug/examples/m4-checked-events check \
  --gen1 "$AAC1053_GEN1_DIR" \
  --request "$P/counter.request.json" \
  --state "$P/state" \
  > "$P/counter.response.json"
```

请求 JSON（`request_id`、`package`、`entry`、`component`、`instance` 为不透明非空 token，不带路径）：

```json
{
  "protocol": "M4CE/1",
  "request_id": "counter-g1",
  "package": "app",
  "entry": "main",
  "component": "Counter",
  "instance": "counter-1",
  "module_generation": 1,
  "files": [
    {"name": "main.at", "version": 1, "epoch": 1, "content": "<source bytes>"}
  ],
  "expected": {
    "compiler": "<identity.compiler>",
    "package": "<identity.package>",
    "checker": "m4ce-event/1"
  }
}
```

- 文件名只允许 `*.at` 或一层 `<包>/<模块>.at`，每段只能是字母/数字/`_`/`-`；绝对路径、`..`、重复文件、越界路径与缺失入口在启动生产方前拒绝。
- `files[].epoch` 必须等于 `module_generation`，混代请求直接拒绝；`entry` 必须命名文件集中的一个模块。源码先物化到本次请求的私有快照目录，退出或取消后回收。
- `expected.compiler`、`expected.package`、`expected.checker` 必须与从实际制备目录重算的身份一致；错编译器、错包或错检查版本分别拒绝。
- 响应把 `request_id`、条目的文件和 `snapshot`（文件名/版本/代次/字节的 BLAKE3）回显，调用方不得把旧响应当作当前请求的结果。

响应字段：`protocol`、`status`、`code`、`stage`、`message`、`request_id`、`package`、`entry`、`component`、`instance`、`module_generation`、`files`、`identity`、`gen1`、`snapshot`。成功另有 `result` 和 `publication`；拒绝或失败时可有 `diagnostic`。成功 `result` 按生产方实际输出分组：

- `node`：所选组件声明及作者文件字节范围、原文。
- `messages` / `slots`：消息变体、槽位顺序、声明类型、声明跨度。
- `handlers` / `params`：处理器行、消息绑定、形参绑定与共享类型 lane。
- `closures`：内联闭包行与原文范围。
- `sends`：每个发送点的 `kind`（`event-call`、`event-binding`、`child-event`、`input-event`、`direct-message`、`closure-call`）、消息、变体行、处理器行、闭包行、发送跨度，以及按顺序排列的 `args`。每个实参带 `type`/`lane`、作者范围与原文、`bindings`（使用点到声明点、目标种类、原始范围、是否遮蔽模型字段）、`fields`、`indices`、`branches`（条件、then、else）和 `placeholder`（`$event`/`$0`，按声明槽类型标注）。
- `publication`：`ok`/`failed` 以及 HIR 文本、全局单元和已发布 `abc_hex`。组件样例可能含有待 UI 侧发射的直接消息，其事件检查成功但 Gen1 受检发布拒绝；两者分开报告，UI-291 负责发射和最终编译运行。AGE Counter 样例发布成功，可据此执行真实处理器。

状态与退出码：

| status | 退出码 | 含义 |
|---|---:|---|
| `ok` | 0 | 完整检查，结果绑定当前请求 |
| `rejected` | 2 | 语义或请求拒绝（错类型、缺参、未知名、错身份、混代等），无新效果 |
| `failed` | 3 | 传输/生产方失败（禁用、崩溃、取消、超时、截断、响应不完整、状态损坏） |
| `stale` | 4 | 请求/结果代次早于已接受代次 |

拒绝记录保留 `stage`（`domain`、`bind`、`typecheck` 等）和 `code`；定位到时给出 `module` 与文件内半开字节范围，定位不到时 `module`/`range` 为 null 并 `located=false`，不从消息文本猜位置。`publication` 为 `failed` 时不得把 `result` 当作可运行程序，但仍可作为受检事件事实阅读。

## 3. 两份可独立重放的样本

样本在 `tests/aac-syntax/examples/m4-checked-events/samples/`：

- `age-counter.json` + `age-counter/main.at`：1430 的 AGE `Counter`。已验证处理器、两条 `.Add` 派发经发布 ABC 实际执行后状态为 `(7, 7)`、`(12, 5)`。
- `component-selectday.json` + `component-selectday/main.at`：组件 `Calendar`，覆盖 `SelectDay(cell.date, cell.ymd)` 的两个字段实参、顺序与 `str`/`int` 类型、直接消息、闭包内外发送、`$event` 占位、条件两支、索引、模型字段同名遮蔽及处理器循环变量遮蔽。

消费样例只通过子进程调用工具和读写输入文件（不引用测试模块）。它把样本身份变成请求文件，再在 AGE 样本中用 `result.handlers` 的已检处理器行和 `publication.abc_hex` 实际派发：

```bash
D=tests/aac-syntax/examples/m4-checked-events
target/debug/examples/m4-checked-events-consumer replay \
  --tool target/debug/examples/m4-checked-events \
  --gen1 "$AAC1053_GEN1_DIR" \
  --identity "$P/identity.json" \
  --sample "$D/samples/age-counter.json" \
  --state "$P/age-state"
```

成功时消费端退出 0，输出核对摘要（含 `states: [[7,7],[12,5]]`）；组件样本同理：

```bash
target/debug/examples/m4-checked-events-consumer replay \
  --tool target/debug/examples/m4-checked-events \
  --gen1 "$AAC1053_GEN1_DIR" \
  --identity "$P/identity.json" \
  --sample "$D/samples/component-selectday.json" \
  --state "$P/component-state"
```

组件样本返回 `status=ok`，其 `sends` 按受检顺序列出条件 `SelectDay`、`$event` 占位、闭包内直接发送、模型字段事件、处理器字段/索引发送和循环变量发送；`publication` 视 Gen1 是否支持相应处理器降层而定，不改变事件检查结论。

## 4. 失败与恢复用法

`--state <目录>` 维护上次成功结果与代次：成功时原子发布 `result.json` 和 `accepted.json`；失败写 `error.json`/`last-response.json`，**不改写 `result.json`**。新请求的 `module_generation` 小于已接受代次时返回 `stale/stale-generation`（退出 4）；生产方运行期间有更高代次被接受，则旧结果以 `stale/stale-result` 丢弃。

常见失败重放：

```bash
# 改错类型/交换实参、少参/多参、未绑定名、坏编辑：退出 2，保留旧 result.json
# 替换 compiler/package/checker 的预期身份：退出 2，stage=identity
# 文件代次与 module_generation 不同、重复文件、越界路径：退出 2，stage=request
# 截断（有界输出）：--max-report-bytes <小值>，退出 3，code=truncated
# 取消：--cancel-file <已存在文件>；超时：--timeout-ms 0；均 kill 并 wait 子进程，退出 3
# 禁用生产方：--gen1 <不存在目录>，或篡改 compile.manifest/可执行件，退出 3
```

独立复验脚本只用命令和输入文件覆盖上面的正反例、旧良品保留、代次推进与恢复：

```bash
python3 tests/aac-syntax/examples/m4-checked-events/verify_external.py \
  --tool target/debug/examples/m4-checked-events \
  --consumer target/debug/examples/m4-checked-events-consumer \
  --gen1 "$AAC1053_GEN1_DIR" \
  --state-root "$P/external-state"
```

## 5. 适用范围与边界

- 受检事实全部来自生产方 `aac/hir/checked_event.at` 的真实声明、绑定、类型和 `checked_event_dispatch` 检查；旧 `AAC1430_PROBES` 行为保留，调用方不能借探针自报类型、范围或成功。
- 组件最终 Rust 发射、条件分支求值次数、真实组件编译运行由 UI-291 实施；AGE 会话的生命周期、发送前拒绝与热更新由 UI-290 实施。本交付只提供可绑定的检查结果、身份、代次、原文范围和可重放的 AGE 命令行对照。
- 不包含 Windows/Aunix、生成器重锁、M7 自举或 M8.5 产品切换；这些问题与差额在 1454 联合冻结时按最终组合复验。
