# ace-migration: m2-web — Web 服务嵌入与实际后端迁移（PLAN-983）

> Status: **M2-A 切片 + M2-B 双批（AVSERVICE/GENERATED）+ 文本入口切片已交付**
> （A phase fold auto-web `bdc48e8`；B phase fold `fd115ce`，2026-11-17；
> 2026-11-18 文本入口切片 auto-web `3f8de15`，见下文「B-AVSERVICE 文本入口」）。
> CONSUMERS 与 B-GENERATED-R/T-05..07 未交付——见"边界"。来源：
> [PLAN-983](../../plans/983-ace-m2-web.md) §5/§8/§9（各 phase
> work/review/merge 收据）；依赖 967/968/969/974/975/978 均已归档。

## A 切片已验接口

### B-PORT：中立受检 Web 宿主端口（auto-web）

- **公共组合面中立**：`host.rs::listen_borrowed/serve_owned`、
  `http_server_handle::serve_server_handle`、`web_host_port` 模块导出
  （`WebHostedService/WebListenRequest/WebListenKind/WebRouteDecl/WebPortError`）
  不含 `Rc<AutoVM>`/旧 native 签名；legacy AutoVM 退为端口后的**内部**
  适配臂，core 的 `HttpServiceHost` trait 实现是文档化桥接。
- **端口级受检准入**（命名稳定）：`web.port/control-plane-conflict`
  （业务路由占 `/__auto/*`，消息文本与端口前逐字一致）、
  `web.port/empty-address`、`web.port/owner-consumed`（owner 单次消费：
  按值编译期 + 运行期命名拒）；另有纯路由集静态形 `WebHostedService::admit`。
- **行为保持**：owner 线程模型/协作取消/File-Stream 所有权/shutdown 机制
  原样（既有 http_runtime/upload/shutdown 门禁全绿）；`auto-web-contract`
  依赖仅 serde/serde_json（无 Core/UI）。

### B-PROOF（RG-A02）：两腿真实验证（原 TCP fixture 接原 target）

- **AV 腿**：永久 fixture
  `auto-web/tests/fixtures/ace-p983/av-service.at` = member-delivery/b API 面
  （GET /value=200 版本标记、POST /counter/add|double、GET /counter/get 的
  CounterResult JSON、自有 /__auto/shutdown 控制路由）的 AV 程序。
  runner=`ace_av::console_host::compile`+`run_platform`（net974 同款；grants：
  net.listen/read/write/close、mem、file；dev-dep ace-av/ace-av-core）。
  持久化=隔离数据根 counter.txt 经 `file_open_w16`（UTF-16LE staged 路径；
  **Win32 面 `file_open_bytes` 为 Linux-only**）；单 owner 串行 accept（与
  legacy 同步 server-handle 运行时同构）。
  已验 oracle：独立 HTTP bytes/状态（200/404/202 精确、CounterResult 逐
  字节）、隔离 DB 文件由测试直读、i32 全宽大整数 2147483647 精确 JSON、
  断连（半请求+关）不触业务态、CancelFlag→Cancelled+端口重绑、
  202 shutdown+join+端口重绑。
- **A2R 腿**：`auto-web/src/ace_a2r_lane.rs`（显式 `AUTO_WEB_A2R_ENGINE=ace`
  选择，默认 legacy 道不变）——ACE 前门 `compile_text_record_source`+
  `ac.runtime.text.v1`（cert_rt_902 实证配对）→ `SemanticView` →
  `ace_a2x_rust::lower_program` → record-text 文件集；机械预处理（剥
  `#[api(...)]` 属性行/剥顶层 `pub fn` 前缀/无 main 补占位；子集契约=
  显式 `return`）。**A 切片子集**：零参 int/str/bool 返回 handler、无
  db.at/伴生模块（端点门+工程门+发射产物覆盖三重核对；子集外具名拒绝，
  无静默回退）。`api_gen.rs` 早门零写入（坏源保旧 workspace），生成 crate
  内嵌 `a2x_runtime.rs`+`generated_ace.rs`，api.rs 全 handler 委派
  `generated_ace`（`A2xResult` 编组：Int/Bool 直 JSON、StrView 直 JSON、
  StrOwned 转 String 后显式 `a2x_str_free`、trap→具名 500）。
- **依赖身份**：生产=ace-core/ace-a2x-core/ace-a2x-rust（发射侧）；
  ace-av/ace-av-core 仅 dev（AV 腿 runner）。


## B 批已验接口（phase fold 2026-11-17，auto-web `fd115ce`）

### B-AVSERVICE：AV 真服务执行臂（文件通道形态）

- **transport 原样 + 引擎枚举**：`http_server::ServiceEngine{Legacy(Rc<AutoVM>),
  Av(Box<AvServiceEngine>)}`——Legacy 段驱动/park/resume 全量保留（legacy
  installed-host 用例零变化）；Av 臂同步完成**永不 park**（parked 机制自然
  旁路）。公共入口 `http_server::serve_av(engine, addr, cfg, shutdown_rx)`；
  路由按引擎来源（legacy=进程全局 codegen 表；Av=服务自身 `#[api]` 声明，
  构造时抽取、编译前机械剥属性行）。
- **AvServiceEngine**（`av_service` 模块；owner 线程驻留，!Send 与
  `Rc<AutoVM>` 同律）：每请求 staged 原始 HTTP 请求文件 →
  `ConsoleProgram::run_platform`（grants `platform.file`+`platform.mem`）→
  响应文件读回 → `ApiReply::Full`。文件通道=现值 AV 接口边界的冻结设计
  （无「具名函数+参数+平台IO」联合公开入口：入口参数仅标量无 Str、每调用
  mint 新 ledger 强制关文件句柄、session/snapshot !Send——侦察核
  av-core/av.rs、resident.rs、session.rs）。
- **具名边界（501/专有面，不静默回退）**：已注册中间件链、上传路由
  （语言侧凭据消费通道缺位）；限流=legacy 专有（VM launch settings 面）；
  认证/权限/stream/SSE/`~T` future 未执行（R 条款记录）。AV 程序 main
  返回非 0 → 500 具名诊断。
- 永久 fixture `tests/fixtures/ace-p983/av-runtime-service.at`（member-
  delivery/b API 面 + counter.txt 持久化）；生产依赖新增 ace-av/ace-av-core
  （自 dev-dep 转[[dependencies]]——引擎为生产执行面）。
- `TransportConfig::from_env` 转 pub（嵌入方配置构造；值面不变）。

### B-GENERATED：ACE A2R 生成道参数扩面

- lane 子集扩至 **int/str 视图/bool 参数（值传）**与同族返回
  （`AceA2rParam`；a2x `l{idx}_` 局部名还原源参数名）；owned/mut str 参数、
  record/list/浮点具名拒；`str+literal concat` 产 owned `Str` 与 `str` 返回
  不匹配=verify 具名拒（恒等体为子集内形态）。
- `generate_ace_api_rs` 参数提取器：GET/DELETE=Query struct、POST/PUT=
  Json body（与 legacy 委派形态同源）；实参编组 int `as i32`/str `as_str`/
  bool。保旧面：route 注册（端点驱动）/store（ACE 道仍具名拒 db.at/伴生，
  默认道不变由 member_delivery+cold_generated 证）/schema（types.rs+
  generation.json 字段不变）/diagnostics+失败保旧（早门零写入+receipt park+
  write_if_changed）。
- V 计时：新生成例 `ace_lane_param_endpoints...` 6.45s（复跑波动至 9.66s；
  冷 cargo 启动+盘压；>10s 离群已记录，B/CONSUMERS 考虑预构建阶段）。

### B-AVSERVICE 文本入口（2026-11-18 用户裁定切片，auto-web `3f8de15`）

- **形态**：与文件通道臂并列的 `ServiceEngine::AvText` +
  `http_server::serve_av_text(engine, addr, cfg, shutdown_rx)`；transport/
  owner 线程纪律原样。文本臂**不持有 `Rc<AutoVM>`**（`ServiceEngine::legacy()`
  为 `None`，无 legacy 派发路径）。
- **编译一次**（`av_text_service::AvTextServiceEngine::new`）：Text profile
  （`ac.runtime.text.v1`）→ `lower_checked_owned` → `verify_mir` → ABC
  encode/decode → `verify_abc`；之后每请求只走
  `ace_av_core::av::execute_entry_text`。收据 `compile_count` 恒 1，ABC
  指纹固定（复用同一产物）。
- **请求文本契约**：handler = `fn main(query str, body str) int`（982 受检
  文本入口）。`query` = 原始请求目标 `?` 之后的部分（`%XX` 与 `+` 在宿主侧
  解码后才交给 handler；传输层给的是百分号编码的 ASCII）；`body` = UTF‑8
  请求体（可为空）。返回 `int` ⇒ 200 + 十进制文本；`Cancelled`/`Resource`
  ⇒ 504；`Trap`/`Error`/`Infra`/`Exit` ⇒ 500 具名诊断。非法 UTF‑8 在 handler
  执行前具名拒绝（`entry text argument is not valid UTF-8`）。
- **路由**：引擎构造时显式声明 `HttpRoute`；未命中 404 与文件通道 AV 臂
  逐字同形且**不派发**；中间件/上传 501 边界同形。
- **已验**（真实 TCP，`--test http_runtime` 7/7 绿，7.48s；新例 0.60s）：
  等字节长度 `中文`/`日文`（各 6 UTF‑8 字节）按内容分流——GET 查询 3/4、
  POST 体 1/2、查询+体组合体优先 2；`/text?%FF` ⇒ 500 `not valid UTF-8`；
  `/missing` ⇒ 404；收据
  `av_dispatches=6 legacy_dispatches=0 compile_count=1 artifact_fingerprint=9db3cce95d63f38e entry=d_main`。
  `--lib` 188 例 187 绿（唯一红=基线既有 `test_handler_body_r2_matrix_compile_oracle`，
  非本切片引入）；`--test http_generation` 3/3 绿（176s，默认道不变）。
- **未接（本切片边界）**：平台 I/O 与文本参数**同一次调用**仍缺共享入口
  （983 首消费者本轮只用文本，未触发；需时交 982 验证补齐）；完整 JSON
  （嵌套/浮点/字符串/请求头）按首个真实消费者字段推进，尚未实现；本切片
  无中间件/上传/stream/SSE 面。

### C0 公开面（供 982 `--stack web`，2026-11-18，auto-web `5c484d9`）

- `av_service::AvServiceEngine::new_with_grants(source, scratch_root, grants)`
  ——显式 grants（能力键，如 `platform.file`/`platform.mem`/`platform.env`）；
  默认 `new` 仍是 file+mem。
- `av_service::AvServiceEngine::receipt() -> Arc<AvServiceReceipt>`——
  `av_dispatches()`（真实派发数；路由 miss 在派发前拒绝、不计）/
  `legacy_dispatches()`（文件通道臂结构常量 0）。收据句柄须在引擎被
  `serve_av` 消费前克隆。
- `http_transport::TransportConfig::from_service_config(&HttpServiceConfig)`
  ——预算/超时/排水/连接上限的公开单一映射；
  `from_service_config_with_policy(Arc<HttpServiceConfig>)` 额外装配
  `ServiceRuntime`（CORS/可观察/限速/关停）。
- **集成注意**：用 `*_with_policy` 时必须
  `ServiceRuntime::bind_shutdown(tx)`，否则 `POST /__auto/shutdown` 的
  `request_shutdown()` 返回 false（服务不会停）；无 policy 时用
  `http_server::bind_control_plane_shutdown(tx)`。
- **ready 地址**：`http_server::bound_addr_snapshot() -> Option<String>`
  在真实 bind 后由 serve 路径写入（进程内单服务假设）；CLI 就绪行以此
  回报（auto-man `--server av` 已消费）。

### C1 工作区提交与失败语义（消费者业务源契约，2026-11-18，auto-down `72b0970`）

jade-garden `POST /api/workspace/open` 的可执行 AV 业务源
（`back/auto/av/workspace_service.at`）实现并在真 CLI 验收的合同：

- **配置单一来源**：`JADE_GARDEN_CONFIG`=显式配置文件路径，**持久值优先**
  （文件含 `workspace_root` 时 GET/POST 都以它为准）；
  `JADE_GARDEN_DEFAULT_WORKSPACE`=初始回退（**原样**返回，不 canonicalize）；
  两者皆无 ⇒ GET 回 `{"root":null,"wiki_dir":null}`、POST 具名 500。
- **POST 顺序**（失败语义按此序）：①目录存在性（`path_attrs_w16`；不存在
  ⇒ 400 `{"error":"Directory does not exist: <原样路径>"}` 零副作用）→
  ②规范化（`canonical_w16` ⇒ Windows canonical `\\?\` 形态，响应/配置/索引
  全用它；**verbatim 路径不归一化 `/`**，源内拼接一律 `\`）→ ③`<root>\wiki`
  准备（已存在接受）→ ④**目标索引重建**（递归枚举 `wiki/**/*.ad`、深度
  >16 判失败防 junction 环；pages 行 `{path(相对,`\`分隔),title(stem),
  frontmatter(头 4096B 内 `---` 块原文),mtime}`；`<root>\jade-garden-
  index.json.tmp`+`file_replace_w16` 原子替换；失败 ⇒ 500 `error` 以
  `workspace.index-rebuild-failed:` 开头，旧工作区/配置/旧索引不动）→
  ⑤**配置原子提交**（`<config>.tmp`+`file_replace_w16`=MoveFileEx
  REPLACE_EXISTING，只读目标被拒 ⇒ 500 `workspace.config-commit-failed:`
  前缀，旧工作区/原配置保留）→ ⑥200 `{"root":<canonical>,"wiki_dir":
  <canonical>\wiki}`。
- **完整 Unicode 路径**：请求体 UTF-8 → 源内全量 UTF‑8↔UTF‑16 转换
  （含代理对；`len`/`char_at` 是 Unicode 标量域（774），借用 `str` 需逐
  标量重编 UTF-8 字节后才能做字节级解析）。
- **并发合同**：引擎单 owner 循环顺序派发（`!Send`，dispatch 同步完成）
  + tmp/MoveFileEx 原子替换 ⇒ 并发切换串行提交、任意时刻磁盘配置是一笔
  完整提交（GET 永远读到一致状态）、重启=最后一次成功提交。验收：
  `plan983_c1_cli` 六例（五例语义 + 并发一致性），收据见计划 §9 r21。
- **具名边界**：pages.mtime 恒 0（AV 模块至多声明 **16 个平台操作** 的
  verify 契约已满）；blocks/links/tags 恒 `[]`（链接图/块解析属后续端点
  切片）；`dir_close` 不显式调（宿主 ledger 每运行强制关全部句柄）。

### 文本路由消费形（982 引擎 `5e4322a` + 983 消费，2026-11-18）

`AvServiceEngine` 的**按路由分道**（982 round 183 交付，983 C1 消费）：

- **文本路由**：`#[api]` 的 fn 形参**恰为单个借用 `str`**（机械签名扫描
  `text_route_param`）⇒ 该路由的**请求体**作为运行时文本实参交给
  `execute_entry_text_platform`（授权前置具名 + 平台台账 + arena 归零）；
  每文本路由一个驻留模块（console 前门按 `d_<fn>` 入口编译一次——入口
  形状合同由 MIR entry-sig（`ac.runtime.text.v1`+全 `StrView`）与 AV 根帧
  准入持有）。**不写请求暂存文件**；请求体须 UTF-8（否则具名失败）；
  响应仍写 `{scratch}/p983-resp.txt` 由宿主读回（i32 返回值带不动响应
  字节；`with_program_exit` 把非 0 退出码映射为 500 诊断）。
- **文件通道（默认路由）**：0 参 fn ⇒ staged 整请求（`p983-req.txt`）+
  `run_platform` 走 `d_main` 自路由（GET 等；旧引擎兼容回退同路径）。
- **收据与区分性证据**：`AvServiceReceipt::combined_entry_dispatches()`
  （983 r20+）只计文本路由派发——健康 POST 语义下 `combined ≥ 1`、
  GET-only 运行 `combined == 0`；引擎级证据形=**POST 先行后、任何文件
  通道派发前**断言 `p983-req.txt` 不存在（`av_dispatches` 同时计数）。

## 边界（具名开放，CONSUMERS/后续域）

- core trait `listen_blocking` 签名仍由 core legacy trait 固定（桥接已
  文档化）；legacy `Rc<AutoVM>` 段驱动面保留为默认引擎（Av 臂为并行选项，
  默认链不切换）。
- A2R 道：store/db/伴生模块（sqlite 无 a2x 道）、owned/mut str 参数、
  record/list/浮点、str concat owned 促升——后续扩面具名拒。
- AV 执行臂：认证/权限/中间件/上传/下载/stream/SSE/`~T`（语言侧通道缺位，
  501 具名）；ASCII scratch/数据根约束。
- CONSUMERS 批：C0（GET 三腿）与 C1（open 全语义 + 并发合同）已随
  2026-11-18 phase fold 交付（含文本路由消费形）；**U0 已按用户裁定以
  980×982 联合收据 `2c9c5f228` 接收**（同一产物树/链边界不重跑；完整 Vue
  产品由 1072 承接）；**四仓门已按 r27 收据 + 用户裁定接受**（见下节）。
- 既有红（非本切片引入）：auto-web
  `api_gen::tests::test_handler_body_r2_matrix_compile_oracle` 基线
  `0adebc0` 原样红。
- V-A-PROOF 新增用例计时：ace_lane 5.89–9.14s（内嵌显式 cargo --offline
  子进程=计划 r7 明文合同）、ace_av_service 0.62–0.89s、ace_av_cancel
  0.62s、端口/lane 单测 ≤0.032s。

## 门禁修复阶段收口（r26/r27，2026-11-19）

- **AutoUI 17 红分诊与修复**：16 例确定性红全部修复（ui `8dd932b8`
  12 文件：陈旧 oracle×2/coverage max-h- 降级/plan654 名义语义/
  desktop cells 表补注/p625 哨兵翻新/两例 AUTOOS_DESKTOP_CONFIG 隔离/
  plan080 bisect 翻转/shell_pack pin 刷新/back_proxy 多参夹具/
  plan643 Container 递归/plan806 filetree 指正/plan814 AUTO_OS_ROOT 隔离/
  plan606 ImageSurface 采集/plan714 oracle 随 956 空块形）+ lang `c7a13604f`
  （PLAN-916 准入漏 `Stmt::Try` 双臂 return 真缺陷修复 + 永久回归）；
  1 例隔离绿（rq_media p073_t05）=负载归因。复验 39/39 绿。
- **r27 正式门收据**：语言 6/6 + 双 bootstrap + lang-web-e2e 160/0 +
  web 腿 251/251 全绿；ui-full 3854/3861——a2vue 金样确定性回归
  （desktop.at pin 更新的连带，owner 复核侧 AUTO_LANG_UPDATE_GOLDEN
  重生成并提交 `586b3759`）+ 6 例负载红（p073_t02×2/p063/rq_matrix_t04/
  rq_repair_fr2/rq_probe_t01，隔离全绿 1.7–98.3s）。**用户裁定："负载
  问题跳过去，默认成成功"**——负载归因红按裁定记为成功；正式门接受
  口径=r27 收据各腿实际结果 + 负载红裁定 + 修复后补证（owner 全量
  探针 3861/3861 在案）。
- **门配置共享口径变更（治理维护方复核旗标）**：rq/headless 媒体渲染族
  串行化（`rq-native` max-threads=1）+ p073 t01/t02/t05 吞吐门
  threads-required=num-cpus（lang `.config/nextest-full.toml`，`726ca59bb`；
  输入/断言/预算零变化）。
- **机器级修复在案**：vctip 遥测上传器 opt-out 状态键
  `HKCU\Software\Microsoft\VSCommon\15.0\SQM\vctip\<ver>\OptOut=1`
  （r23 机器级 opt-out 状态曾丢失导致 auto-generation-core 进程审计
  假红，r28 重写后组判决 PASS）；门启动须从组树基（脚本 ROOT 由自身
  路径决定）。
- **C1 配置交接证据（AC-CFG-HANDOFF）**：实际入口三件——`JADE_GARDEN_CONFIG`
  （持久值优先/env 回退，AV 源内 JSON 解析非 pac.at 引擎）、
  `JADE_GARDEN_DEFAULT_WORKSPACE`（初始回退）、`--http-config-inline`
  （服务配置）；坏配置零写（只读⇒500 具名+字节不变+GET 保旧）与修复后
  下一次读取（恢复可写⇒同实例 POST 200+新 root 持久+重启读最后成功提交，
  man `0cc88c4` 实跑 6/6 绿）；AV 派发收据 `av_dispatches=N
  legacy_dispatches=0 same_sdk=true` + `combined_entry_dispatches` 分道计数。
- **shell_pack pin 一致性已核**：auto-ui 组树 `8dd932b8` 的 desktop.at/
  shell.at/switcher.at/notification_center.at 四件与 auto-os `5928a11:shell/*`
  逐字节一致；sync 脚本落点陈旧（PLAN-814 退役）归 os/ui owner
  （D-983-01，关闭条件见 KNOWN-DEBT）。

## Windows 默认切换与服务/Shell 宿主退役（PLAN-1274 `SD-SERVICE`）

- **`auto service` 旧 VM 轨退役（`auto-man` `659ac25`）**：`serve_project_with_api` 显式拒绝 `--server vm`（`ace.service/vm-retired`），默认支持 `--server av` / `av-direct` / `rust`；`serve_vm` 物理删除交 PLAN-1275。
- **AutoWeb A2R 默认与 `code_region_mask` 解耦（`auto-web` `9f2f1d4`）**：`ace_a2r_lane::validate_engine()` 拒绝 `AUTO_WEB_A2R_ENGINE=legacy|vm`（`ace.web/legacy-retired`）及未知取值（`ace.web/unknown-engine`）；默认对 A-slice（`{int,str,bool}` JSON 且无 `db.at`/伴生模块）自动启用 ACE A2R，并将 `code_region_mask` 从 `RustTrans` 抽离为独立词法辅助；`api_gen.rs` 非 A-slice handler 发射边交 PLAN-1275。
- **AutoShell AV 默认与 `AutovmReplSession` 剥离（`auto-shell` `e5aea62`）**：`ScriptEngine::default()` 切为 `Av`，`Shell` 结构体与 `pipeline.rs` 移除 `AutovmReplSession` 持有着陆，CLI `--script-engine autovm`、`ash-server` `AUTO_SHELL_SCRIPT_ENGINE=autovm` 与 HTTP `run_command` 均具名拒绝 `ash.engine/autovm-retired`；`ash-server/src/backend.rs` 的 `backend_abi` 依赖剥离交 PLAN-1275。
