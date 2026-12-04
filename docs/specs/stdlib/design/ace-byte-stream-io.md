# ACE 字节缓冲与流式 I/O（buffer / bytestream / 传输预算 / HTTP 文件事务）

> 路径：共享纯 Auto `stdlib/ace/sys/{buffer,bytestream,httpwire,httpfile,http}.at` 与 L2 纯 Auto `stdlib/ace/asm/{streamio,digest_io}.at`；
> 平台端口 `stdlib/ace/sys/sysplat_win.at`、`experimental/ace/crates/av-core/src/platform_io.rs`、
> `experimental/ace/crates/collections-runtime/src/{pio_1147,pio_net}.rs`、`experimental/ace/crates/native/src/platform_io.rs`、
> `experimental/ace/crates/a2x-rust/src/rt.rs`、`experimental/ace/crates/a2x-python/src/{ports,runtime}.rs`
> 状态：active（PLAN-1147 交付 + PLAN-1180 补齐普通 AC 网络体、四端绝对期限与发布提交点取消回收 + PLAN-1220 补齐 L2 纯 Auto 可组合字节流 I/O）

本规范只记录**已验**的公共面、错误与边界；未接替的旧 API 保持原归属（见 §8）。

## 1. 不透明缓冲句柄与受检区间（`std.buffer`）

```text
create(capacity) -> h | 负码          free(h) -> 0 | 负码
capacity(h) length(h) cursor(h) epoch(h)      # 只读事实
set_cursor(h,pos) set_length(h,len) reset(h)  # 受检变更
read_u8/write_u8/read_bytes/write_bytes       # 批量入口，任意字节（NUL 只是字节）
get_u8/put_u8 get_u16le/be put_u16le/be get_u32le/be put_u32le/be
get_u64le/be put_u64le/be get_varint/put_varint
range_open(h,off,len) -> 区间句柄             # 视图绑定 (buffer, epoch)
range_read_u8/range_write_u8/range_read_bytes/range_write_bytes
```

运行期保证（裁定 2）：

- 缓冲是**不透明句柄**；缓冲区释放、句柄复用或换代（`epoch` 变化）后，旧区间访问
  以具名码失败且**零修改**：`-6 已释放`、`-7 错实例`、`-21/-22/-23` 覆盖越界、错区间与
  换代三种情形。
- 区间是受检的 `(buffer, epoch, off, len)`，不是裸指针；读写前检查归属、换代与边界。
- 64 KiB 数据含 NUL、0xFF 与无效 UTF-8 前导/续字节时按字节原样往返；长度显式，NUL 不截断。
- 端序与 varint 符合 B-02（LE/BE 双形；varint 为最小无符号 LEB128，0 编码为单字节 `0x00`）。

## 2. 流复制与单调时钟绝对期限（`std.bytestream`）

```text
copy_stream(read_h, write_h, region, chunk, limit) -> 0 | 负码
copy_stream_deadline(read_h, write_h, region, chunk, limit, deadline_lo, deadline_hi) -> >=0 | 负码
file_{read,write}_some_deadline(h, region, off, len, deadline_lo, deadline_hi) -> >=0 | -10 | -11 | 负码
net_tcp_{read_into,write_region}_deadline(sock, region, off, len, deadline_lo, deadline_hi) -> >=0 | -10 | -11 | 负码
file_stage_register_w16(region, off, units) -> 0 | 负码
```

- 读 0 为 EOF；负状态是该侧的具名码（`-10` 暂未就绪、`-11` 绝对期限到期、`-7` 负期限等非法参数、`-8` OS 错误；短写保留偏移与已确认字节继续）。
- 无期限 `copy_stream` 对 `-10` 有界重试后报 `-24 STALLED`；零进展的写同样报 STALLED，不忙等。
- 带期限入口使用单调时钟绝对毫秒截止点 `(deadline_lo, deadline_hi)`（与 `clock_mono_ms()`/`clock_hi()` 同源，纯 `i32` 拆半，不要求运行态 `i64`）；短读、短写、重试共用同一截止点，逾期重试不得刷新截止点；在四端实际约束等待（TCP 走 `WSAPoll`/非阻塞轮询，Windows 管道文件走 `PeekNamedPipe` 轮询）。
- `chunk`/`limit` 越界报 `-4 BAD_ARG`；`limit` 0 表示读到 EOF。单次块 ≤64 KiB。
- 常驻载荷块不超过两个 64 KiB（读缓冲 + 写缓冲），高水位不随流长增长。

### 发布提交点与取消清理责任（PLAN-1180 / D-1147-03 裁定 B）

- 取消保持宿主运行终态 `Cancelled`；发布事务以 `file_publish_w16` 原子提交点划分前后：
  - **提交前取消 / 期限到期**：停止新派发，等待在途写收口（AV 同步终止并立刻传播 `HostError::Cancelled`；AC/A2R/A2PY 宿主等待子进程退出），先关闭全部打开的文件/socket 句柄，再删除已登记的未提交 staging（`file_stage_register_w16`），保留旧目标字节或缺席状态。清理失败通过可追踪路径与具名错误交付（AV 记于 `Win32PlatformIo.staging_cleanup_errors`，子进程宿主经 `ACE_STAGE_JOURNAL` 核对并报 `staging.cleanup-failed` 与精确路径）。
  - **提交成功后迟到取消**：`file_publish_w16` 成功后立即清除未提交登记并记 `COMMIT`，迟到取消不回滚、保留目标文件和成功发布结果。

## 3. 按传输实例计费（`transfer_begin/stat/end`）

- `transfer_begin(limit)` 打开一笔传输：默认上限 **16 MiB**，`limit` 可为更小值；
  `transfer_stat(0)=limit、1=文件字节、2=网络字节`；`transfer_end()` 关闭。
- 平台层在文件与网络读/写点分别扣减；超限在 I/O 发生前以 `-9 BUDGET` 拒绝。
- **读侧按请求量计费**（保守）：一次 `read` 请求 N 字节而只交付 M<N 时，网络字节仍记 N。
  单次差额不超过该次请求窗口，多次短读或重试的差额可累积（D-1147-02）。协议收据另记实际头、体字节。
- 未打开传输的旧入口保持冻结运行预算：文件读写仍以 **1 MiB** 拒绝。
- 12 MiB 经一笔传输在三端真实通过；1 MiB 低限额三端都在 1,048,576 字节处具名拒绝。

## 4. HTTP/1.x 报文解析（`std.httpwire`）

纯 Auto 在缓冲区域上工作；`Str` 实参会被移动，所以匹配器用显式 ASCII 字节常量。入参为
`(region, n)`，`n` 是有效字节数。

```text
head_end_of(region,n)            # CRLFCRLF 之后的偏移 | -23
status_of(region,n)              # HTTP/1.x ddd -> ddd | -21
content_length_of(region,n)      # 只允许数字、至多 8 位、尾随空格或 CR | -22；缺失 -1
chunked_of(region,n)             # Transfer-Encoding 含 chunked -> 1
content_range_start(region,n)    # Content-Range: bytes S-E/T -> S（跳过 bytes 单位词）
if_range_state(region,n)         # 0 缺失 / 1 强验证器 / 2 弱（W/）
```

## 5. 文件事务（`std.httpfile`）

所有事务都把响应体流式写进**目标同目录**的 staging，再由发布操作原子提交；失败路径删除
staging，已有目标不被触碰。

```text
download_to_staging(host,port,request,staging,receipt) -> 0 | 负码
  # 只接受 200；Content-Length、chunked、无长度（Connection: close 的 EOF）三种分帧
resume_into_staging(host,port,request,staging,offset,receipt) -> 0 | 负码
  # 只接受 206 且 Content-Range 起点 == offset；追加写 staging
resume_checked(host,port,request,staging,offset,receipt) -> 0 | 负码
  # 同上，但请求必须带强 If-Range；缺验证器 -31、弱验证器 -30，均在开 socket 前拒绝
copy_prefix(src,dst,n) -> n | 负码            # 把目标前缀复制进 staging
upload_file(host,port,path,head,part,tail,receipt) -> 0 | 负码
  # Content-Length = part + 文件 + tail；≤16 KiB 块流式发送；响应体上限 64 KiB
receipt_finish(receipt,class,done) err_class(code)
```

协议收据（8×u32 LE，`receipt` 传 0 表示不写）：

| 偏移 | 字段 |
| --- | --- |
| 0 | HTTP 状态（未解析到为 0） |
| 4 | 载荷字节（下载=落盘体；上传=文件字节） |
| 8 | 总量（Content-Length；分帧下载为解帧后长度） |
| 12 | 错误类：0 成功、1 HTTP 状态、2 截断、3 头窗口、4 I/O、5 范围、6 验证器、7 限额 |
| 16 | done 标志 |
| 20 | 请求头字节 |
| 24 | 响应头字节 |
| 28 | 响应体字节 |

“头/体分开”的协议计费由此成立：Auto 层给出头与体的字节数，平台 `transfer_stat(2)` 给出
wire 记账（读侧按请求量，见 §3）。

错误码：`-21..-23` 报文、`-24` 头窗口、`-25` 截断/分帧坏、`-26` 非 200、`-27` 体写失败、
`-28` 非 206（应整体重下）、`-29` 错范围起点、`-30` 弱验证器、`-31` 缺验证器、`-32` 上传头窗口、
`-33` 源文件读失败、`-34` 上传非 2xx、`-35` 响应体超 64 KiB、`-36` 源文件超出 32 位计数。

## 6. 兼容入口（`std.http`，C-01…C-04）

```text
download(url, path) -> bool                   # 2xx 且已发布为 true
download_resume(url, path, offset) -> bool    # 目标必须恰为 offset 字节；206 拼接、200 整体重下
upload(url, path, receipt) -> int             # 默认 file part（基名 filename），返回错误类
transfer_download(url, path, receipt) -> int  # 同步终态，返回错误类
transfer_wait(receipt) -> int                 # 0 成功 / 1 状态 / 2 截断 / 3 未完成 / 4 收据不可用
```

- URL 只接受 `http://host[:port]/path`，host 为 1..256 个 ASCII 字节；缺省端口 80。
- staging 固定为 `<path>.part`（同目录）；发布用 `pf_publish(staging, path, mode)`，交叉目录
  被拒。
- C-02 不带 If-Range（与旧合同同形），带验证器的续传走 `resume_checked`。
- 旧 `http.download`/`upload`/`transfer_*`（legacy `auto.http` 脚本车道）保持原样；本面只
  声明新入口的行为等价与差异（见 `docs/specs/stdlib/design/http-file-transfer.md` §4）。

## 7. 逐端范围（已验）

| 端 | 文件事务 | TCP | 绝对期限与取消回收 | 协议收据 |
| --- | --- | --- | --- | --- |
| AV（AutoVM，进程内） | 全链 | 全链 | 全链（含 `Win32PlatformIo` 清理失败路径） | 全链 |
| AC（普通车道真实 Windows PE） | 全链（同源 `std.http`/`std.httpfile`，受检 PE 审计） | 全链（可达且受权时按 `raw-dylib` 实名导入 13 符号，零序号） | 全链（真实 PE + `ACE_STAGE_JOURNAL` 宿主对账） | 全链 |
| A2R（真实 rustc） | 全链 | 全链 | 全链（真 `rustc` + `ACE_STAGE_JOURNAL` 宿主对账） | 全链 |
| A2PY（真实 Python） | 全链 | 全链 | 全链（真 Python + `ACE_STAGE_JOURNAL` 宿主对账） | 全链 |

Linux 源码按适用域提交，实跑记具名 `NOT_RUN`（归专用 Linux 环境，PLAN-1063）。

## 8. 边界（具名缺口，不静默）

- 传输预算读侧保持按请求量计费（保守上限，D-1147-02；短读与已计费重试差额可累积），协议收据另记精确头/体/载荷字节。
- 分帧下载的收据总量在分帧路径上取解帧后长度；`206 + chunked` 不接受（缺 Content-Length）。
- 旧 `Response` 方法族、builder 链、`options` JSON、异步句柄/进度交付都未接替，保留原归属；
  下载不跟随重定向、不做 TLS/代理/连接池。
- URL 解析不做百分号解码与 IPv6 字面量。

## 9. 验证指针

`experimental/ace/crates/av/tests/cases/{buffer_1147,io_1147,io_seam_1147,xfer_1147,publish_1147,same_1147,httpwire_1147,httpfile_1147,ac_net_1180,ac_http_1180,v05_escape_billing_1180,deadline_cancel_1180,storage_io_1220}.rs`、
`experimental/ace/crates/native/src/platform_io.rs::plan1180_pe_audit_tests`；
`cargo t ace-av`、`cargo t ace-native`（日常）与 `cargo t ace-toolchain`（真实 rustc/Python 腿）。

## 10. L2 纯 Auto 可组合字节流 I/O（`std.streamio` / `std.digest_io`，PLAN-1220）

在零 OS 导入的 `std.memstorage`（见 `docs/specs/stdlib/design/ace-storage-allocation.md`）之上提供纯 Auto 可组合字节流积木，适用于裸机（`FixedStorage`）与通用托管（`HeapStorage`）管线：

- **`ByteReader` + `Seek`**：`reader_new(max_chunk)`、`reader_pos`、`reader_remaining`、`reader_seek(r, src_store, offset, whence)`（`SEEK_START`/`SEEK_CURRENT`/`SEEK_END`，越界返回 `IO_ERR_SEEK_INVALID()` 且不修改游标）、`reader_read_slice`、`reader_close`。支持 `max_chunk > 0` 模拟短读（short read）。
- **`ByteWriter`**：`writer_new(max_chunk)`、`writer_written`、`writer_calls`、`writer_write_some`、`writer_write_all`（循环处理短写，零进展报 `IO_ERR_SHORT_WRITE()`）、`writer_close`。
- **`BufReader` / `BufWriter`**：显式接收调用方提供的 `FixedStorage` 缓冲实例（无隐式大缓冲）；`buf_reader_fill` 原地压缩未读尾字节并拉取下一块，`buf_writer_flush` 处理短写并在错误时保留未刷出尾字节，`buf_writer_close` 先刷出再关闭。
- **`LimitReader` / `TeeReader` / `copy_*`**：`limit_reader_read` 严格截断至 `limit`；`tee_reader_read` / `tee_limit_read` 每次读出 `n` 字节后同步经 `writer_write_all` 旁路写入；`copy_all`、`copy_n`、`copy_exact`（不足 `n` 字节返回 `IO_ERR_UNEXPECTED_EOF()`）。
- **摘要旁路适配（`std.digest` + `std.digest_io`）**：`std.digest` 增量导出 `crc32_writer_write` 与 `sha256_writer_write`；`std.digest_io` 提供 `tee_crc32_read`、`tee_sha256_read` 与 `pipeline_limit_tee_{crc32,sha256}_bufwrite` 组合管线。
