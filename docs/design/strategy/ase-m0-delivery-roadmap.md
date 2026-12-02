# ASE M0：AutoScape 最小原型实施路线

> 2026-11-25 · r10 · [1128 AutoScape 原生 Gallery 首批整合](../../plans/archive/1128-autoscape-native-gallery-first-integration.md) 已归档 8/8：七区外壳内按需打开原 013 Todo、真实包视图输入、显式数据根跨进程重启与教程/源码同源修订核验已过档并复审，首批达成范围见 [原生 Gallery 整合规范](../../specs/ase/native-gallery-integration.md)。1111/1112 的本地 Todo 服务和原生持久化、1118/1119 的七区外壳和 HTTPS 只读访问均已归档。[AGE 1099](../../plans/1099-age-av-mixed-showcase.md) 可并行推进；混合样例等其接口正式交付后再接入。实施顺序见 §4.2。
> 上位：[Design31](../31-autoscape-autoweb.md)、[原生 Gallery 设计](autoscape-native-gallery.md)。各 Plan §5–8 为任务/验收权威，本路线只组织依赖与完成边界。

## 1. 命名与范围

用户确定框架总名为 **Auto Scape Engine（ASE）**，涵盖应用解析与装载、前台会话/导航/嵌入、后台服务绑定及其运行生命周期。**AutoScape** 保留为浏览器产品名。ACE、AGE、ASE 可作为三条引擎线并称，但不表示三者具有相同成熟度或必须同时签章。

| 名称 | 归属 |
|---|---|
| ACE | 受检语言编译、执行、制品与公共宿主基础 |
| AGE / AutoUI | UI/2D/3D 呈现、布局输入与设备资源；实际能力按各 owner 合同 |
| ASE | 复用 ACE/AGE/通信/安装能力，组织应用身份、Provider、Realm/Session、AutoFrame、前后台绑定与生命周期 |
| AutoScape | 消费 ASE 的浏览器产品；Gallery 是首个应用访问场景 |
| AutoWeb | Design31 的网络应用体系/协议语境；其分发、安全与部署合同保留 |
| auto-web | 现有服务框架仓，提供 ASE 可消费的服务/HTTP 能力；不更名，不被 ASE 重新实现 |

原文 AutoWeb Runtime 对应 ASE 内的共享应用运行时职责，本文新增总称而非全仓机械重命名。ASE 不成为另一套编译器、UI 引擎、RPC 框架或包管理器。本轮不创建独立 ASE 仓；M0 用语言仓独立实验 workspace 与 UI owner 的薄适配器验证，未来仓界单独决定。

## 2. M0 的三个递进成果

| 切片 | 回答的问题 | 可以宣称 | 不能宣称 |
|---|---|---|---|
| M0-H 无窗口加载实验 | 稳定 app 身份能否选择独立源码并走当前 ACE 公共执行链 | Resolver＋真实 AV 一次执行；错误/编辑/重新执行有记录 | 可视浏览器、持久 AppSession、UI/服务/GPU 接线完成 |
| M0-T 两页文字浏览器 | 两份独立 AutoUI 源能否经 ACE 显示到可切换的公共视口 | 原生验证宿主内，A/B文字、重新打开/关闭、失败与导航代次成立 | 按钮业务状态、保留会话、全 Gallery、AGE 混合图形完成 |
| M0-I 交互会话原型 | 业务状态、视口与执行实例能否独立管理 | 双 Counter 的真实输入、保留/关闭重开、同 app 双会话隔离与资源回收 | 后端本地绑定、持久化/休眠恢复、网络沙箱、全产品发行完成 |

**M0 最终完成以 M0-I 为终点，包含已验 M0-H/M0-T 与现状基线，不能仅凭 Resolver 或文字首窗签 M0。** 首平台为 Windows x64，可信本地应用、一个原生窗口、至多两个存活应用会话；生命周期控制预算是实验 profile，不是未来产品上限。暂不承诺零尺寸、DPI/IME/弹层全能力；实际使用的文字与按钮输入、有效 resize、焦点转移和销毁后旧事件必须验证。

当前可视/交互原型已经存在；1023原收据曾记M0完成，但其观察口没有排除同owner内部的历史重放（2026-11-19更正）。**2026-11-20：1106已交付修复**——引擎重接AV增量事件会话（一次编译/独立状态根/每事件恰一次handler派发/读取零派发/卸载释放），执行层oracle与同owner重放/重建/getter负控闭合M0-SESSION无重放子门（`D-ASE-1023-REPLAY` closed，合同见[组件事件会话](../../specs/ace-migration/component-event-sessions.md)）；1023行为/窗口证据保留。

M0 不切换现有 Gallery 默认入口，不启动专用 HTTP 服务，不修改旧演示业务以制造可比收益。单原生验证宿主可由 Rust/Iced 提供控制按钮，但子应用文字/计数业务必须来自普通 Auto 源与 ACE，不能由 Rust 或旧 VM 代算。这里是验证工具，尚非完整 AutoUI 编写的浏览器产品。

## 3. M0 与后继计划

| Plan | 独立交付 | 当前状态 | 后继消费与进入条件 |
|---|---|---|---|
| [1020：基线与接口就绪调查](../../plans/archive/1020-ase-m0-baseline-and-interface-readiness.md) | 历史 Gallery 路径/实测与接口调查 | 已归档8/8，不重开 | 旧版本基线只证明当时结果；未来性能对照另测适用版本 |
| [1021：Resolver 与无窗口 AV](../../plans/archive/1021-ase-m0-resolver-and-headless-av.md) | 两身份解析、真实AV冷执行、拒绝与编辑恢复 | 已归档9/9，不重做 | 后续在专属树消费当前ACE时，定向复验现有完整`cargo t ase-m0`；由1022/T-01负责，不回写1021完成记录 |
| [1022：文字浏览器与公共嵌入](../../plans/archive/1022-ase-m0-text-browser-and-embedding.md) | Node A/B文字、同宿主frame切换/关闭，1021当前兼容复验 | 已归档9/9，保持交付身份 | 实际消费Spec与收据可复用，未承诺页内业务增量执行 |
| [1023：交互会话与M0验收](../../plans/archive/1023-ase-m0-interactive-sessions-and-acceptance.md) | 双应用对象、3/7行为、同app隔离、代次/限额/关闭与UI差量 | 已归档10/10，原收据及更正保留 | 增量执行与状态根释放子门以1106证据为准 |
| [1106：真实增量事件与验收修复](../../plans/archive/1106-ase-incremental-event-sessions-and-replay-audit-repair.md) | 保留受检程序/模型、仅执行新handler、执行层反例与闭合收据 | 已归档 10/10（2026-11-20） | 交付、冻结组与预存红详见归档 §9；1023 子门按证据恢复 |
| [1109：原生 Clock 页签生命周期](../../plans/archive/1109-ase-clock-tab-lifecycle.md) | 原生同窗 Clock＋Counter，隐藏停更、切回校时、关闭撤销 | 已归档 7/7（2026-11-20） | [可见页签定时规范](../../specs/ase/visible-tab-timers.md)记录单槽唤醒、真实 AV 派发及关闭释放 |
| [1111：本地 Todo 服务绑定](../../plans/archive/1111-ase-local-todo-service.md) | 无窗口、真实 013 后端，typed 调用、按需激活、租约与零 demo listener | 已归档 7/7（2026-11-23） | [本地绑定规范](../../specs/ase/local-service-binding.md)记录 Realm 复用、首次请求激活和末租约回收 |
| [1112：原生 Todo 页签与持久化](../../plans/archive/1112-ase-native-todo-and-persistence.md) | 同源原生 013、真实重启恢复、可比的 Gallery 成本数据 | 已归档 8/8（2026-11-23） | [原生 Todo 持久化规范](../../specs/ase/native-todo-persistence.md)记录独立验证窗口中的真实输入、共享 Store、typed 完成和显式数据根 |
| [1118：本地浏览器七区外壳](../../plans/archive/1118-autoscape-native-browser-shell.md) | Windows 真窗用 Counter、Clock、Gallery 验地址栏、历史、收藏及导航生命周期 | 已归档 8/8（2026-11-22） | [本地浏览器外壳规范](../../specs/ase/local-browser-shell.md)记录公共导航、取消和视口；真窗自动面已验，物理输入和真人走查按原收据 |
| [1119：HTTPS 只读访问](../../plans/archive/1119-autoweb-https-readonly-navigation.md) | 真实 HTTPS 与 `autoweb://`、部署描述、原生 AutoDown 文档、条件缓存及取消 | 已归档 8/8（2026-11-23） | [HTTPS 只读导航规范](../../specs/ase/autoweb-https-readonly.md)记录 Windows TLS、只读准入、`304` 复验和取消边界。远程制品与业务服务按后继合同 |
| [1128：AutoScape 原生 Gallery 首批整合](../../plans/archive/1128-autoscape-native-gallery-first-integration.md) | 七区同窗打开原 013 Todo、按需装载、持久化和真实教程/源码版本核验 | 已归档 8/8（2026-11-25） | [原生 Gallery 整合规范](../../specs/ase/native-gallery-integration.md)记录三项冻结登记、懒准备计量、包视图输入、显式根跨进程重启与修订核验负控。全目录与混合样例按后继合同 |
| 1138：AutoScape 独立应用迁移 | 独立 Windows 应用消费固定的 ACE/ASE、AGE/AutoUI、AutoWeb 和 AutoDown 源码 | 已交付（2026-12-03） | [独立应用与上游边界](../../specs/ase/autoscape-application-boundary.md)记录源码装配、原生 Gallery、Todo 持久化和 HTTPS 只读范围 |

ASE 原型计划正文由语言仓持有，UI 宿主实现归 AutoUI，实验样例在语言仓实验 workspace。AutoOS 桌面、安装与原 Gallery 产品接线由后续产品计划在主责仓登记。

1020–1023 既有独审、落地和清理收据保留。1023 的 archived/r2/10-of-10 与追加更正记录分别追溯，1106 承载修复证据。实施、独审和清理遵同组专属工作树流程。

## 4. 与 ACE / AGE M2 的实施顺序

当前依据为 [M2-A认证](../../specs/ace-migration/m2-certification.md)、[UI已交规范](../../specs/ace-migration/m2-autoui.md)、[会话规范](../../specs/ace-migration/m2-sessions.md)、[执行前门](../../specs/ace-migration/m2-facade.md)及原owner交付收据。M2A-08已成立；967/968/969/970/978/979已归档，980已交HELLO、STATE与MIN-A-UI，完整UI/Widgets/产品及AC/A2R余量仍按B波关闭。原r1关于它们尚为草案的观察只作历史，不再用于排程。

### 4.1 已交接口与不能代替的事实

| 正式来源 | 已交可复用面 | ASE仍须验证/边界 |
|---|---|---|
| 1021、960 | `compile_package_product`→`PackageAvTarget::cold/run_value`无窗口冷执行 | 1022已在其交付树定向复验；后续真实输入/依赖变化才补验，不重做历史调查 |
| 967/F0、969/E0、978/B0及归档扩面 | 受检FFI、`run_ace`/显式授权与结果分态、最小宿主闭包 | 只消费适用profile；E0一次执行不代持久UI模型，不要求完成所有发行/退役 |
| 979/H0与Schema、980/HELLO、1022 | Node文本/真实AV窗口及ASE单宿主frame | 复用已交路径，widget只为显式兼容，不另做文字浏览器 |
| 980/MIN-A-UI、1023、1106 | `NodeDesktopBridge`、`ui_open/ui_apply_*/ui_poll_event/ui_close`、typed 队列、选中车道和真实 AV 增量会话 | 1109 验显式定时事件、可见代次和撤销；沿用选中车道与执行层观察 |
| 968、970 | 公共调度/取消、`ace_session_create/op`与单owner、变量携带/关闭 | 970参考宿主限scalar int/bool、携带与恢复有具体机制，不证明任意Node对象图或UI会话已接入 |
| 981/980 当前事件消费 | 无参与已交载荷支持以正式 Spec 和源码为准 | M0 Counter 用 Inc/Dec/Reset；1109 的整数 Tick 走真实 typed 派发，接线已在原生窗和 AV 审计验证 |
| [AutoUI 105 归档](../../../../auto-ui/docs/plans/archived/105-autoui-u03-local-interactive-apps-av-vue.md)、1112 | 105 验了原 013 装载和 `ToggleAll`；1112 r2 补齐共享 Store、原生交互及本地 typed 回传 | 1128 消费 1112 落地后的真实包宿主和原生输入，验证七区入口 |
| 1118、1119 | 本地七区导航及只读 HTTPS AutoDown 已交。网络结果按页签和代次提交，缓存限当前会话 | 1128 接入 Todo、目录与真实教程/源码。远程执行、认证和服务调用保留各自进入条件 |

### 4.2 现在的实施排序

| 上游前沿 | ASE 排程 | 不新增的等待 |
|---|---|---|
| 1020–1023 和 1106 已交 | 双 Counter 原型与执行层审计作为后继基线 | 原 M0 验收收据按适用版本复用 |
| 1109 已交 | 原生 Clock 定时、可见代次、切回校时和释放已验，结束 ASG-09 的 Clock 子项 | 自动真窗证据已落，物理前台/真人档沿原收据 |
| 1118 → 1119 已完成 | 七区外壳正式交付后完成 HTTPS 只读导航，保留相同地址栏、历史、收藏和内容区 | 对应归档和已验规范作为后继起点 |
| 1111 → 1112 已完成 | 013 服务绑定、共享 Realm、原生 Todo 与真实重启恢复均已验收 | 1128 沿已交包视口、原生输入和数据根合同整合 |
| 1128 已归档 | 七区窗口内原 013 的真实包视图、文本输入、本地完成回传、三项目录/懒装载与教程/源码修订核验均已过档 | 消费已交 ACE AV、AGE/AutoUI 与 ASE 宿主接口。无需等待 1099、完整 M2 或 AutoOS 默认入口切换 |
| AGE 1099 | 草案 0/5，可与 1128 独立并行推进 | 混合样例在 1099 正式交付适用的图形组合、输入和生命周期接口后另行接入 |
| Gallery 与浏览器后继 | 全目录、默认入口及远程制品/服务按各自合同进入 | 1128 验首批本地样例，混合样例和远程能力各按对应验收 |

图示只标关键交接，不省略上游原有依赖：

```mermaid
flowchart TD
    H[1020–1023 原生双 Counter 基线] --> D[1106 增量执行与状态释放 已交付]
    D --> C[1109 原生 Clock 页签已交付]
    U[980/981 已交 AV 与 UI 接缝] --> C
    C --> T[1111 本地 Todo 绑定 已归档]
    C --> L[1118 本地浏览器外壳 已归档]
    L --> N[1119 HTTPS 只读访问 已归档]
    B[AutoUI 105 已交 013 AV 基础] --> P[1112 原生 Todo 与持久化 已归档]
    T --> P
    S[973/1064 AV 存储接缝] --> P
    N --> Q[1128 原生 Gallery 首批整合 work 完成]
    P --> Q
    G[AGE 1099 混合场景 可并行] --> M[接口交付后接入混合样例]
    Q --> M
```

没有“ASE 全部完成→ACE/AGE 才验收”的反向依赖。需要的最小公共能力在原967–981中交付，本批只实现消费适配和验证工具；发现需要扩展上游语义时修订原owner合同，不能在ASE复制实现。冻结已审分支仅在原合同允许时供准备，正式验收仍取已落地来源，不能借新集成分支跳过门。

## 5. 接口准入与研究截止点

每个接口进入实施前记录：主责仓/Plan/切片、版本/ABI/profile、落地SHA、实际验证入口和覆盖范围、关闭/取消语义、ASE消费点。以原Plan为权威，不在路线维护第二套完成勾选。frontmatter `depends_on` 表示涉及的Plan并集，局部消费前置由各Plan §5任务明确，不把切片描述误成整包已完成。

1022/1023已消费`NodeDesktopBridge`/公共宿主并形成原型；保留实际UI-FFI与frame证据，不把原HELLO字节事实等同UI效果。1106在同一公共owner上修底层执行接缝，不复制浏览器。Schema/profile/ABI变化仍使旧proof/缓存按规则MISS或拒绝，旧PASS不自动适用新闭包。

1021允许在孤立实验中直接消费已公开的 `PackageAvTarget` 等有限入口，只证明一次执行；不冒充未来969正式产品门面，也不承诺磁盘缓存命中零编译。迁入文字宿主后统一走E0及UI owner接口，不向产品输出永久低层依赖。

1022同窗frame已交，不重复比较；沿原架构继续禁止合并子应用源码/伪造旧VmBridge/另写renderer。上游Hello、frame嵌入与业务增量分别验，不能相互代替。

1023 的行为与窗口证据覆盖 3/7 隔离、关开归零、迟到拒绝和资源上界。1106 替换了原在线场景重放链。受检程序和每实例状态根保留在线，仅执行新事件的 handler，读回同一模型并通过 `ui_apply_*` 提交显示。运行时合同与执行次数以[组件事件会话规范](../../specs/ace-migration/component-event-sessions.md)为准。

1109 已交付前台定时事件。验收同时对账时间唤醒、可见代次、真实 AV handler、frame 差量和资源释放。切回产生一条新的校时事件，隐藏时的旧工作没有业务或显示效果。采用 012 的数字时钟行为作为样例来源，原项目的完整 AV/A2Vue 迁移继续由 AutoUI PLAN-105 负责。标准为 [1109 §5–8](../../plans/archive/1109-ase-clock-tab-lifecycle.md)。

013 Todo 的原后端为内存服务。1111 已验证本地绑定与服务生命周期；1112 使用同一业务交付原生 Store、视图及显式持久根。1128 验证七区入口的按需装载与重启恢复。性能对照按实际可比业务和拓扑计数，耐久写入成本单列。

## 6. M0 的完成与后续边界

| 门 | 最低实际结果 | 现值与关闭责任 |
|---|---|---|
| M0-BASE | 历史Gallery真实路径与版本化基线 | 1020历史交付保留，不冒当前性能 |
| M0-LOAD | 11/22/12、严格解析/拒绝/修复 | 1021及1022兼容复验保留 |
| M0-TEXT | 独立Node中英文本、同窗frame、改源/错态/迟到拒绝 | 1022正式交付保留 |
| M0-SESSION | 3/7隔离、归零/限额/迟到，并且热事件只运行新handler、读取/切回不重编/初始化/重放 | 1023外部行为保留；无重放与真实模型子门**1106已闭**（执行层oracle+负控，2026-11-20） |
| M0-CLOSE | 原型有效resize/焦点及原owner关闭证据，未来增量状态根/任务最后owner释放也需实证 | 原车道/对象证据保留；增量状态根释放（会话close/Drop+20轮对账）与修复独审/正式交付**1106已闭**（2026-11-20） |

1106 已关闭以上待修子门并落地相关规范。真人鼠标/键盘、完整 IME/DPI 等仍以原收据的待验证与排除范围为准。

1109 已交付 ASG-09 的 Clock 子项，1111/1112 已交付 Todo 本地服务与持久化，1118/1119 已交付本地浏览器外壳和 HTTPS 只读访问。1128 已交付并归档首批本地整合和 ASG-11 的 Todo 教程/源码版本对应（已验范围见 [规范](../../specs/ase/native-gallery-integration.md)）。全量 Gallery、混合样例、Native/RQ 发行与远程应用依对应计划扩展。

M0测量报告分阶段编译/初始化/首交互、进程/线程/listener、资源与关闭走势，不预设无依据的速度倍数。新样例与复杂旧demo不可直接作总体提速对照；只比较相同业务的有效格。自动注入和人工原生输入分别记录，未执行/缺环境/pending不算PASS。

## 7. 本轮交付与下一动作

2026-11-12 r1 建路线，11-17 r2 刷新 M2-A 接口，11-19 的 1022/1023 形成可视交互原型；r3 增加 1106 修复计划，保留 1023 归档及验收更正。2026-11-20 r4–r7 依次记录 1106 落地、1109 交付，并登记 1111/1112、1118/1119。2026-11-23 r8 同步 1118/1119 归档，r9 同步 1111/1112 归档并登记 1128。2026-11-25 r10 记录 1128 首批整合过档（work 6/8、复审 pass、归档 8/8）与首批达成规范。

本地 Gallery 的首批整合已随 1128 复审、落地并归档。1099 可并行推进；混合样例的 Gallery 接线等 1099 正式接口验收后进入。
