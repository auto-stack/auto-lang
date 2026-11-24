# AutoWeb 服务与访问协议

> 2026-11-20 · v1 草案，待评审。面向 AutoScape、AutoFrame 和 CLI，定义如何寻址、下载并验证 Auto 原生内容，以及如何绑定其服务。沿用 [Design 31 §9、§16](../31-autoscape-autoweb.md) 的域边界。
> [PLAN-1119](../../plans/archive/1119-autoweb-https-readonly-navigation.md) 已于 2026-11-23 归档 8/8。Windows 真窗已接入受控 HTTPS、`autoweb://` 别名、只读 AutoDown、同源校验、条件缓存和导航取消。实际媒体类型、取消边界和文档支持范围见 [HTTPS 只读导航规范](../../specs/ase/autoweb-https-readonly.md)。下文仍包含尚未实施的远程制品与服务设计。

## 1. 地址和传输

AutoWeb v1 定义服务端如何描述和交付 Auto 应用、AutoDown 文档、资源和逻辑服务。服务器使用 HTTPS。AutoScape 通过 HTTP 内容协商决定请求何种表示，沿用已有的域名、证书、反向代理和缓存机制。HTTP 请求方法、状态码和默认端口由 HTTP 层处理。[HTTP 语义 RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html)、[HTTP 缓存 RFC 9111](https://www.rfc-editor.org/rfc/rfc9111.html)。

| 地址 | 语义与处理 |
|---|---|
| `https://demo.example/gallery/` | 正式发布、分享和导航用的服务器地址。AutoScape 请求 AutoWeb 表示；站点若也提供 HTML，可供原有 Web 客户端访问。 |
| `autoweb://demo.example/gallery/` | 可选的 Auto 原生专用地址写法，待评审。客户端先解析并校验，再映射到同一 host、有效 port、路径与查询的 `https://` 地址；省略端口使用 HTTPS 默认端口。只接受 AutoWeb 表示，服务器未提供时显示明确错误。 |
| `app://auto.demo.clock/` | 稳定的应用身份，由本地 Registry/Resolver 查找。网络端返回相同 app ID 时仍是一个独立的网络来源。 |
| `auto://settings/display` | AutoOS 内部路由和资源，按系统授权 Resolver 处理。 |

发布者只在 HTTPS 配置监听。可选别名使用与 HTTPS 地址相同的网络来源、缓存隔离和 TLS 校验，规范地址用于复制链接；如果用户明确选了「原生专用」，历史和收藏另保存该打开方式。别名应由解析后的 URL 构造，而不是对用户输入做全局字符串替换。域名、端口与重定向沿标准 URL 解析；拒绝带 userinfo 的地址。片段仅用于已打开内容内部跳转，不发给资源或服务端点。[URL Standard](https://url.spec.whatwg.org/)。

## 2. 发布与发现

导航请求发往用户输入的 URL，首选版本化的部署描述。服务器通过明确的 `Content-Type` 声明响应；若同一 URL 还提供传统 HTML 或其他表示，响应带 `Vary: Accept`。普通 HTTPS 导航若具备 HTML 转交能力，可在 `Accept` 中加入优先级较低的 `text/html`。下例为原生专用请求，媒体类型和字段是拟定合同。

```http
GET /gallery/guide/ HTTP/1.1
Host: demo.example
Accept: application/vnd.autoweb.deployment+json
```

```http
HTTP/1.1 200 OK
Content-Type: application/vnd.autoweb.deployment+json
Vary: Accept
Cache-Control: max-age=60
ETag: "guide-v1"
```

```json
{
  "protocolVersion": 1,
  "appId": "auto.demo.guide",
  "release": "1.0.0",
  "title": "Gallery 指南",
  "entry": {
    "kind": "autodown",
    "href": "./guide.ad",
    "sha256": "<64 hex characters for the resource bytes>"
  },
  "assets": [],
  "services": []
}
```

- `protocolVersion` 是描述格式版本，`release` 是发行版本。v1 以 UTF-8 JSON 传递，检查必需字段、重复字段名、媒体类型和支持的版本。入口与资源声明 URI、种类和 SHA-256，以最终匹配的描述 URL 为相对解析基准。资源验证包含 HTTP 媒体类型与声明种类的匹配。摘要覆盖 HTTP 内容编码解码后交给应用验证的字节。客户端按明确的读取上限约束解码后大小、资源数量和请求期限。
- 第一阶段只接同源的只读 AutoDown 表示或受信测试用的可检查资源。HTTPS 明确返回 HTML 时，普通 HTTPS 导航可提示交给已有 Web handler；原生专用地址报告不支持。未知类型、错误描述版本、完整性失败或网络错误各有状态，不按扩展名猜测，也不把错误的内容交执行器。
- AutoUI 应用激活阶段使用 `kind: autoui`，描述必须附目标、ACE profile、ABI、AGE Schema 与所需能力，并喂给公开制品验证/装载入口。真实网络执行须同时具备发布者/签名验证、权限及沙箱边界、可校验回收和明确缓存更新策略。哈希确认下载内容与描述相符；发布者校验和隔离负责能否运行该内容。制品表示单独按 ACE/AGE 已交格式冻结。

HTTP `404` 表示该地址没有目标，`406` 表示该服务器未提供客户端可接受的表示，`5xx` 表示服务端失败。状态栏把它们分别显示为目标不存在、该内容类型不可用、服务器错误；成功的 HTTP 状态后仍须完成描述和资源验证。网络状态到浏览器状态的映射沿 [HTTP 状态码语义](https://www.rfc-editor.org/rfc/rfc9110.html#name-status-codes)。

## 3. 服务绑定

应用声明服务逻辑名与版本/接口身份，比如 Todo；前端调用业务操作，运行时由已验证的部署描述选择物理绑定。首版服务候选使用 AutoWeb 的现有 HTTP JSON 路由与统一类型转换。一个应用可以在可信本地场景使用 1111 的 typed 同进程服务，远端发布时由 AutoWeb 服务端接 HTTPS。

| 边界 | 首版服务候选 |
|---|---|
| 绑定描述 | 逻辑名、服务版本、接口摘要、同源相对端点、所用协议 `https-json`。服务操作的方法、路径、输入和输出按原服务合同声明。 |
| 调用例 | `Todo.list` → `GET /api/todos`，`Todo.create` → `POST /api/todos`，按已声明的结构验证。实现复用已有 API 生成、绑定和请求取消接缝。 |
| 失败 | 区分描述/接口不匹配、权限、HTTP 状态、格式、业务错误、超时与调用取消。取消会撤销页面的完成投递；服务端可能已经提交的写入由读取业务真值确认，写操作不盲目重试。 |
| 认证 | 网络只读原型是匿名公共资源。私有应用和可写服务在认证、凭据分区、权限及请求保护具备后开放；首版隔离不同网络来源和各 app 的凭据与存储。 |

HTTP 框架和服务端路由归 auto-web；语言类型和制品验证归 ACE；原生显示与输入归 AGE / AutoUI；ASE 管理 Resolver、会话、绑定、版本选择与生命周期。浏览器外壳显示网络/本地来源及错误。[auto-web 架构](../../../../auto-web/docs/specs/architecture.md)、[Gallery 服务绑定阶段](../strategy/autoscape-native-gallery.md)。

## 4. 来源、安全与缓存

- 使用最终的规范 HTTPS origin（scheme、host、有效 port）划分网络权限；app ID 进一步区分同源的不同应用。由客户端从解析和受验证的会话真值建立来源，描述中的 app ID 或容器标题不能变更来源。别名、HTTP 重定向与描述中的 URL 解析均接受同一套校验。只读首版自动请求限同源 HTTPS，拒绝降级、跨源跳转，以及描述尝试访问本地文件或系统地址。跨来源导航走独立的显式浏览器导航与授权。
- 描述沿标准 HTTP 验证器更新。匹配原地址与请求表示的有效描述可用 `If-None-Match` 验证；`304` 复用该条已缓存的有效表示，再检查当前策略及制品有效性。HTTP `Cache-Control`、`Vary` 和权限条件按原语义处理。制品缓存按内容摘要查找字节，按发布者/来源、目标、profile/ABI/Schema、能力重新决定装载资格。新版本先验证完整内容再原子切换，失败不覆盖之前已验证的版本。本地与远程数据根分开。
- 一次导航拥有取消句柄和页签代次。按阶段记录解析、请求、描述验证、资源验证和呈现/激活结果；停止、同页签重新导航或关页会取消没有其他使用者的在途请求。切换页签后其余完成只更新原页签的合法状态，呈现仍由选中页签决定。首次连接和缓存重验证分别验收。离线运行、跨源服务授权、流式 RPC、远程语义帧及完整安装/更新另有各自能力合同。

## 5. 验证顺序

| 阶段 | 可证明的结果 | 进入条件 |
|---|---|---|
| 本地外壳 | 地址栏解析已登记的应用，打开真实页签、收藏和历史 | 复用 ASE 已交原型、已验的原生显示及输入接口。见 [外壳设计](browser-shell.md)。 |
| HTTPS 只读访问 | 一台测试 HTTPS 服务器返回真实部署描述，由 AutoScape 在独立页签打开同源 AutoDown 文档。观测二次访问的条件验证、缓存命中、普通 HTTPS 与原生专用打开方式，并用坏证书、错媒体、坏描述、越界资源和迟到请求做反例。 | 真实 HTTPS 客户端/服务、证书验证、受约束的文档渲染、版号与读取上限。 |
| 原生制品与服务 | 已验证应用从服务器下载并挂载，读取同源 typed 服务；错误或超时不串页，更新与关闭有证据。 | ACE/AGE 正式制品与公共嵌入、签名/来源校验、隔离和权限、服务接口。可写服务追加身份认证与恢复验收。 |

只读原型已独立交付。1111 的本地 Todo 绑定仍按其本地服务合同推进。后续网络制品与服务接入各自固定客户端接口、服务端版本和失败语义。
