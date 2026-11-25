# AutoScape 原生 Gallery 首批整合（已验现状）

> 来源：PLAN-1128（2026-11-25 交付）。实施合同见归档计划；设计与验收矩阵见
> [ASE / AutoScape 原生 Gallery](../../design/strategy/autoscape-native-gallery.md)
> 与 [ASE M0 路线](../../design/strategy/ase-m0-delivery-roadmap.md)。
> 本文件只记录**已验证**的能力与边界；未交付面不视为已支持。
> UI 侧消费合同见 auto-ui `docs/specs/runtime/ase-m0-frame-consumption.md`；
> 服务绑定与 Todo 持久化沿用 [本地绑定](local-service-binding.md)、
> [原生 Todo 与持久化](native-todo-persistence.md)。

## 目录与身份（T-02）

- 内建目录身份 `app://auto.gallery/`（七区外壳，零 guest）。首批三条登记：
  `app://auto.demo.counter/`（Counter，应用/示例）、
  `app://auto.demo.clock/`（Clock，应用/示例）、
  `app://auto.demo.todo/`（Todo，应用/待办，原 Gallery 013）。
- **登记是条件性的**：目录按宿主实际登记构造——默认 `AutoscapeHost::new()`
  只含 Counter/Clock 两条；Todo 条目在显式 `with_todo_project` 后加入（真窗
  以 `--todo-project` + `--todo-code-root` 传入原 013 工程）。因此"首批三条"
  指真窗档；未带工程的启动为两例，打开 `app://auto.demo.todo/` 会按未登记
  身份具名拒。
- Todo 登记冻结：发布版本 `1.0.0`；来源修订
  `482f0c2c879055915592bd1b7b99e5f755cb1b8920dc7fc4b8bbfee45d74759a`
  （`pac.at` → `src/front/app.at` → front 模块声明序 → `src/back/{api,db}.at`
  七个文件的 `相对路径 + 文件 sha256` 行按固定序 `\n` 连接后再取 SHA-256）；
  教程 `README.md`（sha256 `4825e18e…`）；只读源码登记 `src/front/app.at`、
  `src/front/todo_store.at`、`src/back/{api,db}.at` 及各自摘要。
- 目录索引只渲染登记元数据与关键词筛选（标题/分类/关键词/身份/摘要，大小写
  不敏感）。目录构造、筛选与渲染**不读取 Todo 运行闭包**、不创建会话/服务。
- 三个打开入口（目录卡片、地址栏提交、收藏）共用同一 `resolve → navigate`
  入口：规范化地址 `app://auto.demo.todo/`、同一会话 key 与同一来源修订；
  真窗证据中目录路径、地址栏路径（`baropen`）与收藏路径（`favopen`）均提交
  同一身份与同一修订。

## 按需装载与容量（T-01/T-02）

- Todo 登记是轻量的：只校验 `pac.at` 与 `src/front/app.at` 存在，不读取前端
  闭包、不收集包单元、不建立服务绑定。
- 首次显式 Todo 导航才真实读取闭包（实测 7 个文件、25,844 字节）、建立本地
  服务绑定并编译；同一宿主再次切回不重复准备（零额外源读取、零编译）。
- 实测（Windows x64 debug/incremental，单机）：目录/筛选/预览阶段
  `metrics.loads = 0`、`todo_plan.prepared = false`（真窗档 37 帧）；首次
  打开准备 1.35–2.48 s、装载 1.52–1.63 s、挂载 0.06–0.11 s，首个真实帧与列表
  回读约 3.2–4.4 s（真窗 B、B3、C3 的 `todo.timings`；同一业务在共享机负载下
  有区间波动，不构成性能承诺）。
- 会话容量沿用会话层两活上限；超出按 `session.limit` 具名拒并保留已提交页。
  Todo 的服务在首个合法业务请求才初始化（`initializations = 1`），同 Realm
  共享提交；最后 owner 释放后租约/worker/owner 归零（关窗终态见 §资源）。

## 原生包视图与真实输入（T-01/T-03）

- 七区内容区在有 guest 时使用共享包视图（`selected_package_view`）而不是
  文字投影：真实标签、事件、文本输入与按钮投影，on 消息直接入 980 typed
  队列（`PackageClick/PackageText/...`），与脚本注入同一队列边界。文字投影
  只在此视图不可用时回退。
- 真窗实测：Todo 内 `SetInput` 文本输入 + `AddTodo` 新增经受检 Store 落盘，
  帧回读含 Unicode 行与 `4 items left`；同页签切换到 Counter 并点击 `+`，
  再切回 Todo 时引擎状态保留、装载次数不增长。
- Counter/Clock 的既有行为（真实按钮、Clock 一秒校时与隐藏零派发）不变。

## 教程、只读源码与版本核验（T-04）

- 教程以 AutoDown 只读渲染，源码以只读文本渲染；页面同时显示发布版本与来源
  修订，并显示该文件的登记摘要与实读摘要。
- 预览只读所选**一份**文件并核登记摘要（真窗档 3 次预览分别核验 Todo 教程、
  Todo Store 源码与 Counter 源码）。摘要不符、文件缺失或索引越界均具名
  拒绝（"预览不可用"/"预览摘要不符"/"越界"），不展示可能冒充当前版本的内容。
- 装载时重算闭包修订并与目录登记比对；不符则具名拒载
  （`source revision mismatch`），票据 drop → 零会话、零 UI 效果；已提交页与
  历史不动。已打开会话与其已核验预览继续配对。

## 持久化（T-03）

- 显式 `--todo-data <既存绝对目录>`（测试/真窗）授予 Todo 私有数据根；收藏
  配置根（`--config-home` / `AUTOSCAPE_HOME`）与之独立。
- 真窗档：进程 B 用显式根新增行并收藏；进程 C 以新进程、同 config/同数据根
  经收藏重开，读回 B 的 `PLAN-1128 关窗 ✓`，再追加 `关窗重启保留`；
  `todo.json` 提交 `next_id` 与有序行，重启后 ID 连续。内存模式、坏快照、
  拒绝授予与超限仍按 1112 合同具名。
- 关窗（真实 WM_CLOSE）后主路径执行 `close_all`：关窗终态租约/worker/owner
  归零、无清理错误；跨进程共享写与 exactly-once 仍按 1112 边界不在本范围。

## 观察口与入口

- CPU 档：auto-ui `cargo test -p auto-ui-runtime --features ace-bridge
  --test autoscape_native_gallery -- --test-threads=1`（目录/筛选/预览零装载、
  错修订负控、真实输入与显式根提交、合法快照重开的读取路径；单案 ≤10 s，各
  单次 Todo 编译）；受影响目标 `ase_native_todo`、
  `autoscape_shell_navigation`、`ase_m0_sessions`、`ase_clock_lifecycle`、
  `autoscape_autoweb_readonly` 同轮复跑。后退/前进与 Clock 切回校时不在本计划
  新增用例内：导航/历史与时钟代码未改，复用 1118 的
  `p1118_v03_history_cursor_semantics` 与
  `p1118_v04_clock_hidden_zero_dispatch_resume_one_sample`（同 HEAD 通过）。
- Counter 与 Todo 同窗切换、跨进程收藏重开由真窗 B3/C3 覆盖（CPU 档不重复
  为同一路径付第二次编译成本）。
- 真窗档：`autoscape_window --todo-project <013 根> --todo-code-root <目录>
  [--todo-data <根>] --evidence <json> --script <tick:动作,…>`；脚本动作含
  `filter`/`tutorial`/`source`/`closepreview`/`baropen`/`favopen`/`press`/`type`；
  `--await-window-close` 配合真实 WM_CLOSE 产生关窗终态证据。
- 证据 JSON 字段：`catalog`（三条登记与摘要）、`catalog_filter`、
  `catalog_reads/catalog_bytes`（预览读取计量）、`preview_log`（逐次核验结果）、
  `session_host.todo_plan`（`prepared`/`source_files`/`source_bytes`/
  `source_digest`/`data_root`）、`session_host.todo`（租约/worker/owner/
  初始化/执行/耐久写与准备时序）、`package_view`。
- Windows x64 debug 单机数值，非性能承诺；Linux/WSL 腿按仓规排除。

## ASG 映射（本切片）

| 项 | 证据 |
|---|---|
| ASG-01 独立制品装载 | 目录/预览零编译；首次 Todo 导航才读取 7 文件并编译（loads 0→1）；Counter 装载独立 |
| ASG-04 导航与取消 | 三入口同一身份/修订；沿用 1118 代次与票据失效（stop/关页/抢占），Todo 走同一路径 |
| ASG-05 本地服务 | 首个合法请求初始化一次（initializations=1），同 Realm 共享；无 demo TCP listener/子进程沿用 1112 同路径实测 |
| ASG-06 服务生命周期 | 关窗后 leases/workers/owners 归零；失败/拒绝具名 |
| ASG-10 公平性/资源 | 两活上限；切换零装载；隐藏页零派发；关窗资源回收 |
| ASG-11 Gallery 内容 | 首批三条目录；Todo 教程/源码/运行版本按同源修订核验；搜索与预览零装载 |

## 边界

- 未验：真鼠标/键盘与物理输入、Ctrl 快捷键真窗注入；全目录移植与默认入口
  切换；AutoOS Gallery 默认切换；跨进程共享写、远程应用/服务与权限；AGE
  混合样例（等 PLAN-1099 正式交付后另行接入）；滚动缩略图/实时多 demo 同屏。
- 首批只覆盖本地三条登记；不把本文件当作完整 Gallery 产品化或安全承诺。
