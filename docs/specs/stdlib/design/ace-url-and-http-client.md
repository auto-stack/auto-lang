# ace-url-and-http-client — 纯 Auto URL 解析编码与流式 HTTP/1.1 客户端

> Status: **PLAN-1184 交付**（2026-12-02，Windows AV／AC PE／A2R／A2PY 四端同源实证；Linux 实跑归 PLAN-1063）。
> 本文档定义 `std.url`（`stdlib/ace/asm/url.at`）与 `std.httpclient`（`stdlib/ace/sys/httpclient.at`）的公开契约、所有权边界、错误语义、重定向策略与 TLS 传输接缝。

---

## 1. `std.url` 公开契约（`stdlib/ace/asm/url.at`）

### 1.1 类型

- `Url`：`ok bool`, `err int`, `scheme Str`, `has_authority bool`, `userinfo Str`, `has_userinfo bool`, `host Str`, `is_ipv6 bool`, `port int`, `path Str`, `query Str`, `has_query bool`, `fragment Str`, `has_fragment bool`
  - `port`：显式端口为 `0..=65535`，省略为 `-1`。
  - `host`：IPv6 字面量在 `host` 中**不带方括号**（如 `"::1"`）且 `is_ipv6 = true`，以便直接传给 `net_tcp_connect`；`url_authority` / `url_format` 自动补回 `[...]`。
  - 空 vs 缺省：`?` 与 `#` 通过 `has_query` / `has_fragment` 区分空串与省略。
- `UrlQuery`：`raw Str`（有序、保留重复键的规范化查询串）。
- `UrlDecodeResult`：`ok bool`, `err int`, `value Str`。
- `UrlDecodeBytesResult`：`ok bool`, `err int`, `bytes List<int>`。

### 1.2 错误码

| 常量 | 值 | 含义 |
|---|---|---|
| `URL_OK()` | `0` | 成功 |
| `URL_ERR_SYNTAX()` | `-1` | 一般语法错误 / 控制字符 |
| `URL_ERR_SCHEME()` | `-2` | 非法或缺失 scheme |
| `URL_ERR_HOST()` | `-3` | 非法 host / 未闭合 IPv6 |
| `URL_ERR_PORT()` | `-4` | 非法或越界端口（`> 65535` 或非数字） |
| `URL_ERR_PERCENT()` | `-5` | 畸形 `%XX` 转义 |
| `URL_ERR_UTF8()` | `-6` | `url_decode` / `url_decode_form` 遇到无效 UTF-8 字节序列 |

### 1.3 操作

- 解析与格式化：`url_parse(input)`、`url_parse_absolute(input)`、`url_format(u)`、`url_authority(u)`、`url_request_target(u)`、`url_effective_port(u)`、`url_same_origin(a, b)`。
- 相对引用解算（RFC 3986 §5.2）：`url_resolve(base, rel_str)`，执行 `remove_dot_segments` 时**不提前解码 `%2F`**。
- 百分号编解码：
  - `url_encode` / `url_encode_path_segment` / `url_encode_query_component`（空格 → `%20`）/ `url_encode_form_component`（空格 → `+`）。
  - `url_decode_bytes(s, plus_as_space)`（保留原始字节）；`url_decode`（`+` 字面保留，拒绝无效 UTF-8）；`url_decode_form`（`+` → 空格，拒绝无效 UTF-8）。
- 有序查询与表单：`url_query_new`、`url_query_add`、`url_query_count`、`url_parse_query`、`url_parse_form`、`url_query_get`、`url_query_get_all`、`url_encode_query_pairs`、`url_encode_form_pairs`、`url_join_path`。

---

## 2. `std.httpclient` 公开契约（`stdlib/ace/sys/httpclient.at`）

### 2.1 类型与默认预算

- `HttpHeaders`：`raw Str`（保留顺序、原始大小写与重复头）。
- `HttpRequest`：`method`, `url`, `headers`, `body_hex`, `has_body`, `timeout_ms`, `max_redirects`, `max_head_bytes`。
  - 默认：`HTTP_DEFAULT_TIMEOUT_MS() = 5000`、`max_redirects = 0`（默认关闭重定向）、`HTTP_DEFAULT_MAX_HEAD_BYTES() = 32768`（32 KiB）。
- `HttpResponse`：`ok`, `err`, `status`, `headers`, `body_handle`, `final_url`, `redirects_followed`。
- `HttpBodyBytes` / `HttpBodyText` / `HttpBodyStats { requested, received, closed }`。

### 2.2 协议与所有权规则

- **发送前预检**：在打开任何 socket 前验证 method、URL、scheme（`https://` 返回 `HTTP_ERR_UNSUPPORTED_SCHEME = -2`）、request-target 与请求头（含 CR/LF/NUL 拒绝，返回 `HTTP_ERR_INVALID_HEADER = -3`），非法输入零网络派发。
- **单调绝对期限**：`http_send` 在首跳前通过 `clock_mono_ms()` / `clock_hi()` + `pf_deadline_add_{lo,hi}` 计算单一绝对期限 `(dlo, dhi)`，跨所有重定向跳、请求写入、头部读取与流式 body 读取共享，到期返回 `HTTP_ERR_TIMEOUT (-6)`。
- **分帧与无体状态**：复用 `std.httpwire.parse_response_head`，跳过 `1xx` 临时响应（`101` 拒绝为 `HTTP_ERR_UPGRADE = -13`）；`HEAD`、`204`、`304` 标记无体并立即关闭 socket；拒绝 `Transfer-Encoding` + `Content-Length` 冲突（`HTTP_ERR_FRAMING = -8`）及截断体（`HTTP_ERR_TRUNCATED = -9`）；支持 `Content-Length`、`Transfer-Encoding: chunked`（含 trailer）与 `Connection: close` EOF 体。
- **单属主 body 句柄**：64 字节 `mem_alloc` 台账句柄承载传输状态与 `requested`/`received` 累计字节计数；`http_body_read_into`、`http_body_close`、`http_body_read_all`、`http_body_read_text`、`http_body_stats` 管理生命周期。台账偏移 `52` 预留 `transport_kind`（`0` = 明文 TCP）作为后续流式 HTTPS TLS 传输接缝。
- **重定向策略**：`max_redirects == 0` 时直接返回 3xx；`301`/`302` 仅对 `GET`/`HEAD` 跟随；`303` 转为 `GET` 并剥离请求体与 `Content-Length`/`Content-Type`/`Transfer-Encoding`；`307`/`308` 保留原方法与可重放请求体；跨源重定向（`!url_same_origin`）剥离 `Authorization`、`Proxy-Authorization`、`Cookie`；跟随前关闭上一跳 `body_handle`。

---

## 3. 旧接口迁移映射

| 旧接口（`stdlib/auto/{url,http}.at`） | 新公共入口（`std.url` / `std.httpclient`） | 说明 |
|---|---|---|
| `auto.url.{parse,encode,decode,encode_query,decode_query,parse_form,join_path}` | `url_parse`、`url_encode*`、`url_decode*`、`url_parse_{query,form}`、`url_query_get*`、`url_join_path` | 新 `UrlQuery` 保留重复键与顺序，拒绝无效 UTF-8/畸形百分号 |
| `auto.http.{get,request,RequestBuilder.*,Response.status_code/header_get/body_bytes}` | `http_get`、`http_request` / `http_req_*` / `http_send`、`resp.status` / `http_header_get` / `http_body_read_all` | 显式拥有型 `body_handle` 与 `max_bytes` 限额，取代旧全局隐式缓冲 |
| `std.http` / `std.httpfile`（1147/1180） | 保持原模块与语义不变 | 共用 `std.httpwire`；原 974/1147/1180 回归全量保留 |

---

## 4. 通用流式 HTTPS 与三端迁移（PLAN-1218）

- **AV 与 AC PE 通用 TLS 传输**:
  - `Win32PlatformIo`（`ace-av-core`）支持显式 `set_tls_provider` 或 `AUTO_ACE_TLS_PROVIDER` 加载 `ace_tls_stream_provider.dll`；未配置时 `net_tls_connect` 保持返回 `-99`（`HTTP_ERR_UNSUPPORTED_SCHEME`），零网络发包。
  - `ace-collections-runtime`（`pio_net.rs`）以 `#![no_std]` `LoadLibraryW` / `GetProcAddress` / `GetEnvironmentVariableW` 对接同一 TLS provider，并以 `KIND_TLS_SOCKET` 纳入 `mn_pio_net_drain` 会话收口。
  - `ace-native` PE 审计将 `LoadLibraryW` / `GetProcAddress` 仅纳入 `ALLOWED_ORDINARY_NET_KERNEL32_IMPORTS`（由 `audit_ordinary_net_pe_imports` 门禁使用）；非网络 PE 的 `audit_ordinary_pe_imports` 保持禁止。
- **HTTPS 重定向与脚本迁移**:
  - `std.httpclient` 允许 `http <-> https` 重定向，跨源/跨协议跳转自动剥离 `Authorization` / `Proxy-Authorization` / `Cookie`。
  - [examples/a2rs/03_image_scraper.at](../../../examples/a2rs/03_image_scraper.at) 已整支迁移至 ACE 标准库，并通过 AV、AC PE、A2R 三端本地环回 HTTPS 图库端到端验收。
  - `ace-a2x-rust`（`print.rs`）修复跨模块 record 的 `a2x_rt_clone_*` 包装函数生成。
