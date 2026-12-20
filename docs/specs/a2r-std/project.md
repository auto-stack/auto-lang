# a2r-std

> **Status**: active
> 路径：`crates/a2r-std`  | 技术栈：Rust（serde_json / reqwest async / rusqlite / redis；PLAN-727 起 ureq 退役——文件传输并入共享核心）

a2r（Auto→Rust）转译产物的运行时标准库：让转译出的 Rust 代码有与 Auto 语义对齐的 std 实现。

## 目标与范围

- 提供转译代码依赖的运行时类型与函数：list、hashmap、string_builder、str、json、http、fs、env、math、time、sqlite、redis、rand。
- 行为对齐 AutoVM 后端的标准库语义（parity 检查的对照对象之一）。
- 不做：不实现转译器本身（在 auto-lang）；只覆盖转译产物实际用到的 std 子集。

## 模块清单

| 模块 | 职责 | 状态 |
|---|---|---|
| list / hashmap / string_builder | 集合与字符串构建 | active |
| str | 字符串函数 | active |
| json | JSON 读写（serde_json） | active |
| http | HTTP 客户端（**共享 async 内核** `http::client`：reqwest async + 固定 runtime + 有界准入 + typed 结果 + 真取消；PLAN-724。设计契约见 [http-client-runtime](design/http-client-runtime.md)）+ **文件传输共享核心** `http::transfer`（增量/staging 原子提交/严格续传/可取消；PLAN-727，契约见 stdlib [http-file-transfer](../../stdlib/design/http-file-transfer.md)）；legacy download/upload/download_resume 已迁移共享核心（ ureq 依赖退役） | active |
| fs / env / math / time | 文件系统、环境、数学、时间 | active |

## str 模块契约（PLAN-885 固化）

`str_find(s, needle) -> i64` 与 `str_find_from(s, needle, start) -> i64`（`start` 为字符偏移）：

- **返回字符偏移**（非字节）：a2r 发射的 `.slice(j, j+1)` 为 `chars().take(j+1).skip(j)`（字符语义），故 `find` 必须返回字符偏移才能与 slice 配套（UTF-8 多字节下字节偏移错位，真实消费者 JSON/字段提取曾读错字符）。VM 轨 find/slice 均为字节语义，双轨各自自洽，不以字节数跨轨互换。
- **返回类型 `i64`**：`.at int` 在 a2r 中映射为 `i64`（Plan 399 Phase 11.1），历史 `i32` 返回使生成代码 `let hit: i64 = str_find(..)` 触发 E0308。
- **签名双参/三参**：单参 `s.find(needle)` → `str_find`，带 start 的 `s.find(needle, start)` → `str_find_from`；内嵌 facade 与独立 crate 签名一致（此前内嵌 3 参而发射 2 参 → E0061）。
- 调用方不得把返回值与 `String::len()`（字节）混用于同一索引运算（字符偏移 + 字节长度会错位）。
| sqlite | 嵌入式 SQL 数据库（rusqlite 0.30 bundled，Plan 415-B1） | active |
| redis | Redis 客户端（redis 0.27 纯 Rust 同步 API，Plan 415-B2） | active |
| rand | 安全随机（getrandom 0.2 OS CSPRNG，Plan 907） | active |

## rand 模块契约（PLAN-907）

`secure_hex(n: i32) -> String`（n 字节 OS CSPRNG → 2n 位小写 hex）与 `last_error() -> String`：

- **熵源是 OS CSPRNG**（getrandom crate：Windows ProcessPrng / Unix getrandom(2)）。凭据/会话 token 一律用 `secure_hex`；**禁止**用 `uuid()`（epoch 纳秒）或 SQLite `randomblob()`（bundled build 在 Windows 上种子仅时间+PID，`SQLITE_WIN32_USE_UUID` 未定义）生成秘密——二者可预测，消费者审计（auto-chat CHAT-002 T-00）实证排除。
- **失败哨兵**：绝不 panic；熵失败返回 `""` 并记录 `last_error()`（sqlite 先例同款）。`n <= 0` 返回 `""`。
- **轨边界**：仅后端（a2r/rust）轨。VM 轨的 `auto.random` natives（rand_int 等）是时间种子 Xorshift，非凭据级，勿混用。
- 分发：`use auto.rand` + 裸 `rand.secure_hex(n)`（Dot 臂）与 `auto.rand.secure_hex(n)`（Bina 臂）双路径；stdlib 模块白名单含 `rand`；签名 parity 由 `a2r_std_signature_parity` 钉（全空 allowlist，零漂移）。

## 浮点数学 helper（PLAN-813）

`math` 提供 `abs_f(f64) -> f64`、`powf(f64, f64) -> f64`、`sin(f64) -> f64` 和 `cos(f64) -> f64`。`a2r_std_signature_parity` 检查 `.rs.at` 与 Rust 副本的函数名称和元数；Rust 行为单测核对 helper 对应的标准数学操作，parity harness 不比较类型。

## http 模块约定（PLAN-724 收口）

- 两条 facade（本 crate `a2r_std::http` 与 `auto_lang::a2r_std::http`）的
  全部网络执行单源化到共享内核；历史签名（认证 tuple、Response/HTTPStream
  形状、last_status TLS）保留，`HTTPStream.close` 为真取消（原占位退役）。
- 调用矩阵/同步边界/限额/错误分层/SSE 解码单源详见
  [http-client-runtime](design/http-client-runtime.md)。
- VM 的 `sse_open/sse_poll` 等 int id 族不在 a2r 支持集（a2r 用流手柄 +
  for-in 表达同等消费）。

## sqlite 模块约定（Plan 415-B1）

- Auto 面三文件配对：`stdlib/auto/sqlite.at`（接口层，编译期类型检查用）+
  `sqlite.rs.at`（#[rs] 示意层，手抄源）+ `crates/a2r-std/src/sqlite.rs`（真实现）。
- 类型名 `SqliteDb`（刻意非 `Db`，避免转译器全局名映射劫持用户同名结构体）；
  RAII 关闭，无显式 close。
- **连接共享语义（Plan 742 D7）**：a2r 侧 `SqliteDb` 为
  `Arc<Mutex<Connection>>`——`clone` 共享同一连接与事务状态（跨 clone 的
  BEGIN/COMMIT 相互可见，事务中 clone 不复制快照），最后一个 clone drop
  时关闭连接；`open`/`exec`/`query` 接受 `AsRef<str>` 输入（owned String
  可直传）。015-notes Phase-1 升级的运行时依赖面。
- **fs.dir_names（Plan 742 D9）**：返回排序的直接子项名（仅一层、非递归），
  点名跳过，目录缺失/失败返回空表；不限定普通文件（目录子项同样列出）。
  VM 侧同签名 shim 复用同一实现（Plan 744 parity）。
- 哨兵错误约定（与 fs/http 一致）：不 panic——`open` 失败回退内存库并记
  `last_error()`；`exec` 失败返 -1（批脚本/行返回语句经 `execute_batch` 回退
  报 0）；`query` 失败返空表；所有单元格字符串化（NULL→""、BLOB→"<N bytes>"）。
- a2r 侧 `SqliteDb` 是 RAII 值，drop 时关闭连接，无显式 close。VM 侧由
  `stdlib/auto/sqlite.vm.at` 声明并用 native shim 调用同一 a2r-std 实现；opaque
  int handle 存于所属 `AutoVM`，连接寿命绑定到打开它的 task。`AutoVM::remove_task`
  删除该 task 时关闭其连接，VM 句柄不会跨 VM 共享；两端均没有显式 close。
- VM shim（Plan 744）只是句柄/值转换层——SQL 执行**复用同一 a2r-std 引擎**，
  不重写；`query` 的 `List<List<str>>` 由 shim 转换入口构建（外层
  `ListData<Value>` 持 VmRef 指向内层 `ListData<i32>` 负哨兵字符串行），
  单元格字符串化与哨兵约定与 a2r 侧逐格一致；回归锚
  `vm::ffi::stdlib::sqlite_vm_tests`（roundtrip / 任务寿命 / VM 栈嵌套列表
  逐格三测）。初版进程级句柄注册表已由 Plan 775 的 task-local 注册表
  取代，不回写。
- 3 段式 `auto.sqlite.*` 调用受 Plan 223 预存死臂限制（`auto.env.get` 同病，
  KNOWN-DEBT 415-B1 条目），Auto 侧统一用 2 段式 `sqlite.open(...)`。

## redis 模块约定（Plan 415-B2）

- 同 sqlite 三文件配对形态；类型名 `RedisClient`；RAII 关闭、无自动重连。
- `open` 失败保留无连接态（后续操作全部返回失败哨兵并记 `last_error()`）；
  连接操作取 `&mut self`——Auto 侧绑定必须用 `var`（发射为 `let mut`）。
- 活体契约测试挂 `AUTO_TEST_REDIS_URL` 守卫（CI 不依赖运行中的 Redis）；
  无服务器失败哨兵测试无条件执行。
- **发射器碰撞名守卫模式**：模块方法名与既有 match 臂碰撞（如 `get`/`set`
  撞 List 索引化/Map::insert 改写）时，类型守卫必须**嵌入既有臂体顶部**，
  不得新建前置臂（match 首个命中臂胜出，前置臂会遮蔽既有逻辑——
  `12_specs/008_arc_dyn_spec` 回归实证）。无碰撞名（如 ping/del/exists/
  exec/query）可仿 SqliteDb 用独立守卫臂。

## rust 发射器语句发射规则（Plan 634 T-03）

发射器在 `crates/auto-lang/src/ui_gen/rust.rs`（`ast_stmt_to_rust` /
`join_stmt_block`）。

- **语句位置块尾恒补 `;`，仅表达式位置（值块）可省**：Aura 源无分号惯例，
  join 后块尾语句天然成为 Rust 块的尾表达式——值返回调用落进语句位置块尾
  （handler 臂 / if 分支 / for 体 / 裸块）即 rustc E0308（auto-term DEBTS
  #18 实证：`if cond { api.fn() }`）。`join_stmt_block` 统一在块尾补一枚
  `;`（Comment/EmptyLine 除外），取代旧"仅 let 补分号"特判。
- 值消费位置不受影响：`ast_expr_to_rust` 的 If/Block 臂（style 条件值、
  computed 块的尾表达式）保持无分号尾值发射。
- 语料：`src/plan634_block_tail_semi_tests.rs`（发射文本断言 + `#[ignore]`
  rustc 整件实编）。

## 手抄副本签名比对（KNOWN-DEBT 396 半收偿）

`crates/auto-lang/src/tests/a2r_std_signature_parity.rs`：逐对比较
`stdlib/auto/*.rs.at` 与 `crates/a2r-std/src/*.rs` 的 `pub fn` 名称集与元数
（json 分派改名表 / list 型块隐式 self 归一化；遗留漂移入显式允许清单）。
类型级比对（int↔i32/i64 类映射不可机械反转）与生成路线仍属 396 原始债面。

- SQLite 的 Rust 宿主专用签名例外为 `clear_error()`（AutoUI PLAN-113）。
  宿主桥接在每次操作前清理错误诊断，Auto 接口通过 `last_error()` 读取保留的错误。

- `http::server_file`（PLAN-729）：服务端文件响应的**可移植构造面与纯协议决策**
  （描述符/严格 options/Range/前置条件/If-Range/HTTP 日期/响应头策略）；宿主执行
  （打开/发送/收口）在消费端 `auto_lang::http_file_service`——本 crate 不启动服务器。
  契约见 stdlib [http-server-files](../stdlib/design/http-server-files.md)。

## 服务端上传 owned 类型与宿主 hook（PLAN-730）

- `a2r_std::http::server_upload`：`UploadRequest`（宿主构造：`upload_request_from_parts`
  + 版本无关 `UploadBodyStream`）、`UploadSession`/`UploadReceipt`（owned 快照，
  拷贝不复制资源）、严格 options 与限额表（`AUTO_HTTP_UPLOAD_*`）、错误种类→status
  纯映射、async facade（`upload_receive/commit/reject` + 同步 `upload_metadata/
  upload_error`）。
- 执行经 `install_upload_executor` 注入的宿主 hook（`auto_lang::http_upload_service`），
  a2r-std 不反向依赖 auto-lang、不自行监听网络；executor 未安装 → facade 返回确定性
  诊断失败（非 HTTP 形态滥用不假成功）。契约见
  [stdlib/design/http-server-uploads.md](../stdlib/design/http-server-uploads.md)。

## fs / env / json / http 宿主单源化子集（PLAN-1413）

- **单源导出**：`crates/auto-host-runtime/src/a2r_std.rs` 直接重导出
  `a2r_std::{fs,env,json,http}` 实现（移除局部重复 `copy_recursive` 与 `remove_dir`）。
- **`fs` 可用面**：`canonical`、`parent`、`join`、`read_dir`、`metadata`、`mtime`、
  `rename`、`copy_recursive`、`remove_dir`、`remove_dir_all`。
  - `read_dir(path)` 返回**含点文件**的排序 JSON 数组字符串（空目录 `"[]"`，缺失/错误 `""`），
    与跳过点文件的 `Vec<String>` 助手 `dir_names` 语义区分。
  - `metadata(path)` 返回 `i64` 字节数（失败 `0`）；`mtime(path)` 返回 `i64` epoch 秒。
  - `copy_recursive(src, dst)` 与 `remove_dir_all(path)` 均通过 `symlink_metadata`
    拒绝符号链接（`copy_recursive` 顶层与子项均拒，`remove_dir_all` 拒绝符号链接目标）。
- **`env`**：`local_data_dir()`（Unix 优先 `XDG_DATA_HOME`，回落 `$HOME/.local/share`；
  Windows 优先 `LOCALAPPDATA`，回落 `APPDATA`）。
- **`json`**：`type_of_str`、`get_frag_str`、`get_at_frag_str`、`keys_str`、`stringify`
  （保留 `len_str`、`has_key`、`has_key_str`、`keys`）。
- **`http`**：`post_json_reply`、`post_json`、`Response::{status,body}` 与宿主层
  `post_response(url, body) -> Response`（既有 3 参 `post`/`post_sync` 不变）。
