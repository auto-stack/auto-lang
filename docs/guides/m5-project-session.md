# M5 工程检查会话入口 `m5-project-session`

[PLAN-1458](../plans/archive/1458-m5-aace-project-session.md) · [M5 路线](../design/strategy/v06-m5-delivery-roadmap.md#second) · [1440 单次入口](m4-project-check.md) · [1431 接收门](../specs/auto-ac/aac-service-boundary.md#plan-1443-aace-工程检查会话与结果持有期研发线-aace-dev) · 仅研发范围（Spark Linux ARM64）

一个长驻宿主进程处理**多次**工程检查会话请求：同一份未保存的多文件工程经单次入口（`m4-project-check`）和本入口得到相同的逐文件诊断与清空集合；请求代、取消、迟到、持有、重置、关闭、末次释放与槽复用沿用 1443 的 `aac/driver/check_session.at`。本页是交给 [1462](../plans/1462-m5-aace-host-session-integration.md) 的可复建命令、帧与持有规则。

## 分工与源码

- **Auto 连接模块**（`aac/driver/project_session.at`，会话前端闭包的 `main.at`）：
  - 复用 `app.project_diagnostics.project_check`（与 1440 `project_check.at` 同一个真实检查函数，含 PLAN-1454 的事件声明门/实参类型检查）和 `app.check_response.check_response` 的字段投影；
  - 复用 `aac/driver/check_session.at` 的全部会话与结果持有期操作，不另写一份状态表；
  - 在每次提交/完成时逐项复核：入口名/入口状态、配置、前端、每份文件的内容版本与打开代、请求代、完整请求身份（request/package/entry/config/frontend/inventory/versions/epochs），以及**工程全量字节**（按清单顺序逐文件 blake3：结果快照 vs 已提交请求 vs 当前打开文档）；
  - 只有检查通过才原子发布或清空；被检用户程序**从不执行**（只有 parse/bind/typecheck）。
- **Rust 宿主**（`tests/aac-syntax/examples/m5-project-session.rs`）：只负责 `M5PS/1` 帧读写、私有快照目录、为每个请求启动已制备的 Auto 驱动一次，以及见证（真实检查次数 `executed`、请求代 `seq`、资源计数 `stats`）。同一进程的会话状态经该进程私有工作目录里的状态文件跨请求保留，进程退出即删除。
- **单次入口**：`tests/aac-syntax/examples/m4-project-check.rs` 继续作为独立基线与回退入口；它已按 PLAN-1454 扩展配置表、`MANIFEST` 的 `config` 行与组件事件检查，本入口沿用同一 `M4PC/1` 请求记录与配置表。两入口只差在各自已制备包的身份（`frontend` 回显与派生的 `snapshot` 键）；诊断字段、影响集、结果状态与逐文件发布计数逐字段相同。

## 构建与制备（显式预测试阶段）

在仓库根目录执行；`$WT` 为本案专树，`$P` 为材料目录（如 `~/autostack/plan-artifacts/plan-1458`）。`prepare` 会把生成版编译/生成一次并落盘；每日测试体内**不编译**，缺少或陈旧输入会报具名 `PREPARATION MISSING` / `PREPARATION STALE`。

```bash
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver \
  --bin prepare-m4-project --example m4-project-check --example m5-project-session
"$WT/target/debug/examples/m5-project-session" prepare --out "$P/m5ps-frontend" --config rules-v1
"$WT/target/debug/examples/m4-project-check" prepare --out "$P/m4pc-frontend" --config rules-v1
# 组件配置（PLAN-1454 同一张配置表；本会话入口按需单独 prepare）
"$WT/target/debug/examples/m5-project-session" prepare --out "$P/m5ps-frontend-component" --config rules-age-component-v1
"$WT/target/debug/examples/m4-project-check" prepare --out "$P/m4pc-frontend-component" --config rules-age-component-v1
```

- `m5ps-frontend` 包含 `session-driver`（原生 Auto 会话驱动可执行件）、`MANIFEST`、`IDENTITY`（blake3）。`MANIFEST` 绑定闭包源码身份、`config`（1429 锁定 profile：`rules-v1`→`aac`、`rules-age-component-v1`→`age-component`、`rules-age-package-v1`→`age-package`）与可执行件摘要；加载时重新核对可执行件字节、`IDENTITY`、配置标识与**本工具内嵌源码**。由别处源码构建的包报 `frontend-stale`，被改动的可执行件或清单报 `frontend-corrupt`，缺件报 `frontend-missing`。
| 配置标识 | 1429 锁定 profile | 用途 |
|---|---|---|
| `rules-v1`（默认） | `aac` | 普通 Auto 工程诊断 |
| `rules-age-component-v1` | `age-component` | AGE 组件工程诊断与事件实参检查 |
| `rules-age-package-v1` | `age-package` | AGE 包工程诊断与事件实参检查 |

- `m4pc-frontend` 是 1440 单次入口的既有制备目录（`units.bin`、`MANIFEST`、`IDENTITY`）。

## 长驻服务命令与帧

```bash
"$WT/target/debug/examples/m5-project-session" serve \
  --frontend "$P/m5ps-frontend" [--snap-root <目录>]
```

- 标准输入连续读 `M5PS/1 request <n>\n` + 恰好 `n` 字节请求体，直到 EOF；标准输出对每个请求**恰好写一帧**；日志只写标准错误。正常 EOF 退出码 `0`；启动时前端不可用等致命错误退出码 `3`。
- 快照目录按请求创建在 `--snap-root`（缺省 `AUTO_PLAN_ARTIFACTS`，再退到系统临时目录）下的进程私有工作目录内，检查结束无论成败都删除；服务退出时整份工作目录（含会话状态文件）删除。
- 帧格式（与 `M4PC/1` 同一语法，magic 不同）：

```
请求：M5PS/1 request <n>\n
      <n 字节记录体>
响应：M5PS/1 <ok|rejected|failed> <代码> <n> <blake3>\n
      <n 字节载荷>
M5PS/1 end <摘要前 16 位>\n
```

- `ok`：Auto 驱动已执行；会话层的接受/拒绝在载荷的 `rc` 中（正/负代码见下）。`rejected`：请求体在物化或执行任何会话操作**之前**按名称拒绝（含 `config-unknown`：配置标识不在上表；`config-mismatch`：请求 `config` 与本包 `MANIFEST` 的 `config` 不符；`frontend-unknown`：不是本包身份），服务继续处理下一个请求（坏帧头使服务发出该帧后结束）。`failed`：驱动自身失败（`driver-*`、`frontend-*` 等）。
- 请求体记录：一行一条，字段以 TAB 分隔，值转义 `\\`、`\t`、`\n`、`\r`（与 1440 完全一致）。重复字段、未知字段、非纯文件名、编号越界、坏转义、越界文件大小/总量、未知前端都在物化前拒绝。

### 操作（`op`）

| `op` | 必需字段 | 含义 |
|---|---|---|
| `open` | `key`, `impl` | 打开/取得会话令牌；同键异实现 `-1`，重复同实现 `-2` |
| `submit` | `token`, `impl` + 请求记录 | 复核请求快照字节并登记请求代（返回 `seq`），不运行检查 |
| `check` | `token`, `impl` + 请求记录 | 一次完成 `submit` → 真实 `project_check` → `complete`（结果快照与当前快照都是本请求） |
| `complete` | `token`, `impl`, `seq`, 请求记录 + `cur-*` 记录，可选 `cancel 1` | 用**结果快照**跑真实检查，并对 `cur-*` 当前打开文档做完整准入；通过才发布或清空 |
| `cancel` | `token`, `impl` | 取消待处理请求；之后完成返回 `5` 且不改发布 |
| `hold` | `token`, `impl` | 为当前已发布结果签发独立只读持有凭据（检查中/关闭/无结果时为 `-7`/`-6`/`-7`） |
| `read_current` | `token`, `impl` | 读取会话当前发布结果（`result` 与 `current` 同值） |
| `read_hold` | `hold`, `impl` | 经持有凭据读取结果（关闭/重置/末次释放后按 1443 规则拒绝） |
| `release` | `token`, `impl`, `hold` | 释放一份凭据；重复 `22`、跨会话 `21`、陈旧/未知 `20`；末次释放清槽 |
| `reset` | `token`, `impl` | 丢弃待处理请求与会话发布引用；显式持有存活 |
| `close` | `token`, `impl` | 关闭会话并阻止新持有/发布；显式持有存活至末次释放 |
| `stats` | 无 | 读取 `session_stats` 资源计数 |
| `world_reset` | 无 | 清空活动存储，保留单调令牌/代次计数器 |

请求记录（与 `M4PC/1` 相同，`submit`/`check`/`complete` 的结果快照）：

```
version 1
request <id>
package <包名>
entry <入口文档>
config <配置标识>
frontend <64 位十六进制，必须等于本服务已制备的身份>
config 必须为本包 MANIFEST `config` 的一致性标识（见上表）
probe <none|shift|owner|utf8|past|file|row>   # 可选，缺省 none
files <数量>
file <文件名> <内容版本≥1> <打开代≥1> <原文字节>   # 每个文档一行，顺序即 inventory
```

`complete` 的当前打开文档记录统一加 `cur-` 前缀：

```
cur-version 1
cur-entry <当前入口名>
cur-config <当前配置；可与本包 config 不同，用于配置切换反例，完成时返回 rc 3>
cur-frontend <64 位十六进制（可以与本包不同，用于前端切换反例）>
cur-files <数量>
cur-file <文件名> <内容版本> <打开代> <原文字节>
```

`complete` 携带的 `seq` 是先前 `submit` 返回的请求代。`cancel 1` 表示宿主取消本次完成；会话层与 `cancel` 操作任一为取消时都返回 `5`，不发布不清空。

### 响应载荷

`ok` 帧载荷从 `M5PS-AUTO/1` 开始，先列 Auto 记录，再列宿主观测记录：

| 记录 | 含义 |
|---|---|
| `op <op>` | 回显操作 |
| `rc <int>` | 本操作的会话层返回码（见下表） |
| `seq <int>` | `check`/`complete` 的请求代；`submit` 成功时的代号；否则 `0` |
| `token <int>` / `hold <int>` | `open` 成功签发的会话令牌；`hold` 成功签发的持有令牌；否则 `0` |
| `checked <0\|1>` | 本请求是否真的运行了一次 `project_check` |
| `applied <0\|1>` | 本请求是否实际发布了结果（`1` 时逐文件计数有效；`0` 时上一版保持） |
| `stats <escaped session_stats>` | `STATS sessions=… results=… holds=… refs=… rows=… bytes=… next_session=… next_hold=… next_gen=…` |
| `current <escaped render_result 或 ->` | 本请求结束后会话当前发布结果的回读（含 `RESULT slot= gen= rows= files= bytes= refs=` 与 `ROW i stage= code= 文件 起..止 [原文切片]`） |
| `result <escaped render_result 或 ->` | `read_current`/`read_hold` 的读取结果（拒绝为 `REFUSED <码>`）；其他操作为 `-` |
| `publish <序号> <文件> <版本> <计数>` | 仅在 `applied 1` 时出现；每个 inventory 文件一行，计数 `0` 即**清空**该文件 |
| `---check---` … `---end---` | `check`/`complete` 的完整 `M4PC-AUTO/1` 投影文本（`request/package/entry/config/frontend/documents/snapshot/status/outcome/files/affect/diagnostics/diag/unloc`，与 1440 逐字段同义） |
| 宿主：`tool-sources <hex>` · `frontend <hex>` · `elapsed-ms <n>` · `snapshot-dir removed` · `executed <累计真实检查数>` | 见证与身份回显 |

### 返回码

会话与持有操作沿用 1443；连接模块增加两项字节复核拒绝：

| `rc` | 含义 |
|---|---|
| `0` | 接受/完成（`check`/`complete` 且 `applied 1` 表示已原子发布或清空） |
| `1` | 入口文档版本/重开变化，或入口名切换（同版本同打开代也拒绝） |
| `2` | 其他打开文档集合/版本/打开代变化（依赖编辑、关闭、同名重开） |
| `3` / `4` | 配置切换 / 前端切换 |
| `5` | 已取消 |
| `6` | 空/未知身份分量 |
| `10`–`13` | 未知会话 / 已关闭 / 错实现 / 过期请求代（后完成的旧代） |
| `14` | 无待处理请求 |
| `15` | 工具失败（结果不是 `PUBLISH` 也不是 `CHECK syntax|bind|typecheck|event`，如 `MODULE_ERR`；组件配置的 `CHECK event` 是**可发布诊断**，与单次入口相同） |
| `16` | 非法结果（诊断零行/行定位不合法/干净结果带行） |
| `17` | 结果槽耗尽（不截断） |
| `18` | **同版本同打开代但当前工程字节不同**（结果/已提交请求与当前打开文档逐文件字节摘要不一致） |
| `19` | **请求/字节复核不匹配**（结果帧的 request/package/entry/config/frontend/inventory/versions/epochs 身份与已提交请求不一致；或结果快照、请求帧字节、当前快照与声明摘要不一致） |
| `20` / `21` / `22` / `24` | 陈旧/未知持有 / 跨会话持有 / 重复释放或已释放读取 / 无当前结果 |
| `-1` … `-7` | 错实现 / 已打开 / 无效身份 / 容量（会话、持有槽） / 未知会话 / 已关闭 / 持有受阻 |

**复核顺序**：会话令牌/实现/关闭/过期代先由 `check_session` 检查；字节摘要不符时通过一次“取消清除待处理”调用校验所有权与请求代后返回 `18`/`19`，上一版发布保持不动；`cancel` 标记优先返回 `5`。真实工具失败 `15` 在准入通过且 `outcome` 为硬失败时返回。所有拒绝都不改写最后成功发布。

## 发布与持有规则

1. **原子发布/清空**：一次通过全部准入的 `check`/`complete` 才分配新结果并替换会话发布引用；只有干净的零诊断 `PUBLISH` 才把受影响文件的计数置 `0`（清空）。诊断结果零行、非法行、工具失败、取消、过期代、字节不符都**保留上一版**。
2. **逐文件发布集**：`applied 1` 后 `publish` 记录列出每个 inventory 文件的计数；`0` 即该文件被清空。`current` 同步可回读新结果原文切片与引用计数。
3. **独立持有**：`hold` 为当前发布结果签发互不相同、单调且不复用的凭据；持有期间重检被阻止新持有（`-7`）但已有持有仍可读；关闭/重置只释放会话发布引用，显式持有存活至末次释放；末次释放清除结果槽并永久失效旧凭据；槽复用以新代次隔离旧句柄。
4. **限制**：4 会话、4 活动结果、8 持有；单结果 32 诊断行、8 文件、4096 源字节；超限返回具名代码（会话/持有槽 `-4`，结果槽 `17`，内容 `16`），不截断。
5. **关闭后**：仅已获准的持有者可读旧结果；读取当前结果为 `11`，新持有为 `-6`；末次释放后旧句柄读/释放分别按 1443 返回 `20`/`22`；新会话/新结果槽复用后旧会话令牌 `10`。

## 验证命令与判据

已制备两个前端后，定向运行新专测（每例均 ≤10s；真实单次入口基线进程并行运行）：

```bash
M5PS_TOOL="$WT/target/debug/examples/m5-project-session" M5PS_FRONTEND="$P/m5ps-frontend" \
M4PC_TOOL="$WT/target/debug/examples/m4-project-check" M4PC_FRONTEND="$P/m4pc-frontend" \
AUTO_PLAN_ARTIFACTS="$P" \
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver \
  --example m5-project-session -- --test-threads=4
```

- **V-01** `v01_single_and_session_entries_match_across_bad_fix_bad`：坏→修复→再坏，同一会话请求代 `1,2,3`；两入口逐字段比较（忽略各自 `frontend`/`snapshot` 身份），独立预期 `util.at 28..34 bind.unresolved`、`main.at` 第二次诊断及发布/清空计数 `[0,1] → [0,0] → [1,0]`。
- **V-02** `v02_interleaved_sessions_late_cancel_and_wrong_identity_keep_last`、`v02_bytes_and_tool_failures_keep_last_publication`：交错两工程、迟到旧代 `13` 保旧、取消 `5`、错入口名 `1`、配置 `3`、前端 `4`、同版本异字节 `18`、结果帧请求身份与提交请求不符 `19`（含请求号与元数据）、工具失败 `15`、坏结果 `16`、物化前 `rejected frontend-unknown`/`config-unknown`/`config-mismatch`、恢复后发布清空；真实执行次数逐项吻合。
- **V-03** `v03_holds_reset_close_last_release_and_slot_reuse`、`v03_capacity_contiguous_generations_and_world_reset`：持有/重置/关闭/末次释放/槽复用与旧句柄拒绝、资源归零、容量边界、同一会话连续代号、世界重置令牌严格递增。
- **V-05** `v05_component_config_publishes_event_diagnostics`（需另备 `M5PS_COMPONENT_FRONTEND`）：组件配置 `SelectDay` 实参互换给出 `CHECK event 2`，会话入口 `rc 0`、发布计数 `2`、两行 `source.type-mismatch` 落在 `.d`/`.s` 原文切片上（与单次入口 `v06_component_config_locates_swapped_event_args` 钉住的同一样本、同一预期一致）。
- **V-04** `v04_single_entry_and_session_agree_and_never_run_user_program`、`v04_independent_process_reproduces_the_documented_publication_set`：单次成功/拒绝（exit 2）/工具失败（exit 3）；带副作用样本（写标记文件）在两入口都只做检查、**标记文件始终不存在**；两个独立服务进程对同一坏→修复输入复现相同发布集。原有 7 例由 `m4::editor_diagnostics` 重放（见下）。

原有单次协议与 1443 七例的回归：

```bash
M4PC_TOOL="$WT/target/debug/examples/m4-project-check" M4PC_FRONTEND="$P/m4pc-frontend" \
  AUTO_PLAN_ARTIFACTS="$P" \
  cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver \
  --example m4-project-check -- --test-threads=4
AUTO_PLAN_ARTIFACTS="$P" \
  cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend \
  --test portable_frontend m4::editor_diagnostics
```

## 交 1462 的接入说明与边界

- **命令与帧**：按上节 `serve --frontend` 启动长驻进程，按 `M5PS/1` 帧交互；`open` 取得令牌后，用 `submit`/`complete` 区分工具调度与结果到达，迟到/取消/字节不符/错身份都经具名 `rc` 返回且 `applied 0`、`current` 仍是上一版。`check` 是 `submit`+真实检查+`complete` 的便捷同义路径。所有诊断来自 `---check---` 内的 `M4PC-AUTO/1` 投影，不解析 `diagnostic_report`、不从消息猜位置。
- **持有规则**：宿主只保存 `token`/`hold` 数值与请求代；调用方不得把检查结果当成执行授权。跨进程/重启后旧的数值令牌不可复用为有效身份（本服务每次启动新状态；若要持久化会话须重新识别并重跑所有权与准入，属 1462/M6 范围）。
- **重建**：使用本页命令从源码重新 `prepare` 两个前端并运行专测，即可独立复现发布集；`prepare` 的可执行件由闭包源码、`Cargo.lock` 与 rustc 身份决定，`MANIFEST` 绑定其摘要与源码身份。
- **未验与范围**：仅 Spark Linux ARM64、研发入口；未接入 LSP/AGE/组件宿主（交 [1462](../plans/1462-m5-aace-host-session-integration.md)），沿用 1440 `M4PC/1` 与 PLAN-1454 配置表（本入口按需为组件配置单独 `prepare`），未改 UI 或工具选择，未重建两种 Gen1 构建模式，未在 Windows/Aunix 运行。产品默认保持 RACE。
