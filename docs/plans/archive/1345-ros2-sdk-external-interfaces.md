---
plan_id: PLAN-1345
status: archived
feature_name: ROS2 仓外自定义接口包与六角色验收
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/ace-tooling-and-packaging.md, docs/specs/ros2-sdk/project.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 6
total_steps: 6
depends_on: [PLAN-1344]
---

# [PLAN-1345] ROS2 仓外自定义接口包与六角色验收

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1344，交付给 PLAN-1018。本计划负责冻结后新包的可复现接入与六角色验收。

## 1. 目标

证明应用作者能独立接入新接口，双端对六种角色全部互通。交给 1018 的是已验证的公共 SDK、复现说明和限制清单。

## 2. 架构方案

冻结产品与验收工具 → 在仓外创建首次出现的接口包 → colcon 安装 overlay → 应用选型和普通 Auto 源码 → 冷构建、搬迁、独立原生对端 → 版本变化与重建。

先固定 SDK、ACE 产品源码、生成器、依赖和试验工具身份，再确定包名和结构。冻结后只允许新增外部接口、应用与独立对端输入。若需修产品，退回对应 owner，重新冻结并另取未见样本。官方教程、GUI、实板均另验。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §6–§8，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B7。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`fixtures/auto_lab`、`tools/check-installed` 与 `tests/admission.py` 可验证既有安装及负控，但夹具类型在 SDK 编写时已知。需要冻结交付后由外部消费者首次定义接口。

PLAN-1344 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1344 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1345 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 独立性 | 新增 SDK 侧 `tools/check-external-bindings` 和使用说明，先验收其错误传播，冻结工具与产品，登记输入生成规则和冷环境 |
| 可重建 | 在登记的材料目录新建接口包及 ament 应用。只通过公开工程入口构建，搬迁至另一前缀运行 |
| 六角色互通 | 用外部 rclpy 或 C++ 进程逐向验证 SDK，保存逐角色逐后端结果和例外 |
| 漂移与复现 | 按公开教程修改依赖消息及角色并重建，核对旧安装、混装拒绝和兼容入口。交接 SDK 能力表 |

合入时更新 Design 57 §2/§10 和专项路线 B7 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/ace-tooling-and-packaging.md | 从固定安装样例扩展到新包接入步骤、兼容边界与明确拒绝项 | 独立消费者证据，供 1018 | AC-01、AC-02、AC-03、AC-04 |
| SD-02 | modify | docs/specs/ros2-sdk/project.md | 补充公共生成入口、支持范围及官方示例尚待独立验证的边界 | 独立消费者证据，供 1018 | AC-02、AC-03、AC-04 |

## 6. 测试设计

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-external-bindings`，提供 `python3 tools/check-external-bindings --case V-01` 至 `V-04` 与无筛选全组。T-01 冻结前备齐四个通用入口，之后只提供仓外样本。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 列出 SDK、ACE、生成器与 runner 摘要和锁。先试空选择、缺原生对端、子进程失败，再记录冻结点 | 负控不得成功。冻结时无目标包、无样本名称分支，无额外手写 Rust、ABI 或预生成应用绑定 |
| V-02 | 含嵌套、默认值、常量、定长数组、有界字符串的消息，返回文本与记录的服务，序列反馈与非整数结果的动作。无 lab、无 SDK 源路径运行 | 从空缓存生成并安装，旧构建目录不可用时仍可运行。记录包的完整声明、版本、种子及摘要，SDK、ACE 产品和工具摘要未变 |
| V-03 | Auto 发布与订阅，Service 和 Action 各自作为客户端及服务端。比较边界文本、全部嵌套字段、乱序回复、反馈序列、拒绝和取消 | 六种角色在两个后端的 12 项结果全部有独立读回和退出证据，错误无误投、无重复终态。任一缺测均保留缺口 |
| V-04 | 不更新锁直接换传递声明、移除角色、交换 provider、遮蔽类型支持。显式更新后重建，再跑旧 v1 和全新工程 | 旧锁拒绝且不被改写，坏包在节点创建前失败。隔离前缀中旧安装仍能运行，重建后新增字段实际双向读回，源码无产品改动 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case runtime`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）独立性须满足 V-01。负控不得成功。冻结时无目标包、无样本名称分支，无额外手写 Rust、ABI 或预生成应用绑定。
- AC-02（work）可重建须满足 V-02。从空缓存生成并安装，旧构建目录不可用时仍可运行。记录包的完整声明、版本、种子及摘要，SDK、ACE 产品和工具摘要未变。
- AC-03（work）六角色互通须满足 V-03。六种角色在两个后端的 12 项结果全部有独立读回和退出证据，错误无误投、无重复终态。任一缺测均保留缺口。
- AC-04（work）漂移与复现须满足 V-04。旧锁拒绝且不被改写，坏包在节点创建前失败。隔离前缀中旧安装仍能运行，重建后新增字段实际双向读回，源码无产品改动。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1345/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1345-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1345/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [x] T-01（work，依赖 PLAN-1344 正式交付及实施指令）核 §4 身份。新增 SDK 侧 `tools/check-external-bindings` 和使用说明，先验收其错误传播，冻结工具与产品，登记输入生成规则和冷环境，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）在登记的材料目录新建接口包及 ament 应用，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）用外部 rclpy 或 C++ 进程逐向验证 SDK，保存逐角色逐后端结果和例外，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）按公开教程修改依赖消息及角色并重建，核对旧安装、混装拒绝和兼容入口，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 561fe8c739。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 28929 文件 6713737189 B，链接 16 个按链接本身处理。D 盘 scope 23 文件 60296218 B，guard clean 后整目录删除。无保留项。登记表已刷新。含仓外 old/new 接口、普通应用、独立对端、负控、冷目标、搬迁前后缀与隔离 v1。复核七项均为 6/6，设计、规范、计划、复审、报告及 1018 共 214 处本地链接目标存在。

2026-12-13 · stage: merge · r1 · AC-06 pass。SDK a3931e306bc1faff8ef5e402820588cd702cb8b0，语言 4f57d68e9faa05c439b66056923d0556b4e054f1，主线仅文档，range-diff 全等，patch-id 一致，双仓快进。SD-01/02 落工程规范与能力表。复用冻结全组与独立终审。无未处置债务。B1–B7 闭合，交接 1018 的 T-01，官方示例验收仍为 0/9，未代跑。见[报告](../../reports/plan-1345.md)。自 3f9a9926f3 后同一 Windows 批次含 1010、1340 和本里程碑，cargo t all 归 1336 T-04，NOT_RUN，覆盖点未推进。

2026-12-13 09:21:47–09:23:16 +08:00 · stage: review · r1 · review1345 独立 final pass，AC-01..05 与 SD-01/02 通过。SDK a3931e3、语言 7fcd73e9c8、crates a59beeb9，双树干净。Humble 回环、已预制 dev，check-external-bindings 4/4，发现 0.372352s，四例含清理 0.011497/1.298031/1.509935/1.551509s，脚本 1.925120s，墙钟 2.136s。v1 runtime 1/1 发现 0.009482s、执行 0.9433s、脚本 0.952813s。补测 4/4，发现 0.441280s，含清理 0.013014/1.280004/1.514523/1.529548s，脚本 1.972089s，墙钟 2.031068s，子进程单体最大 RSS 103060 KiB。两次 exit 0，排除 0。源及链接检查 0.241922s，待落归档相对链接两处。

执行者另在域 71–78 同一入口计量，4/4、两版 24 行，exit 0。发现 0.395834s，四例含清理 0.010181/1.297282/1.484941/1.532059s，脚本 1.929203s，总 1.998417s，子进程 CPU 6.914975s，ru_maxrss 102800 KiB。每轮读取 /proc 父子树后休眠 5ms，共 339 轮，最多 25 个进程，采样 RSS 和最高 694700 KiB，可能重计共享页、漏掉瞬时峰值。应用退出时 live 与 bytes 均为零。

2026-12-13 · T-04 / AC-04 pass。SDK 冻结点 a3931e306bc1faff8ef5e402820588cd702cb8b0 至终审零改动，语言 7fcd73e9c8331fdba30cbd536ae3ec7506989660 仅 SD-01/02，crates tree 同前。$EXTERNAL_ROOT 内创建时间为 freeze 09:14:45、old/idl 09:15:40、old/app/src 09:16:55、native.py 09:18:22、new/idl 09:18:52（+08:00）。外部产品无 Rust、无 ABI、无预生成绑定。85 个冻结输入逐项核对。

复制 old/app 至 removed，仅移除 Scan.server，原 overlay 下 check 0.530s 拒绝。$W=$EXTERNAL_ROOT/new，Tag.msg 新增一行 int32 rank 13，其余声明相同。新接口 5.394s，旧清单 check 0.229s 拒绝。两个反例均 stale-project-lock，前后锁与原件逐字节相同。Tag 与传递 Note 身份均改变。加入 Tag 的 Marker 发布角色，显式 update 0.460s，锁 e00a6178f19dfe780a58706cfaa634cb6e7ab38a446b3ab2fffc7f4a56ff5e6c。同一公开入口重建 28.266s，搬迁，provider 64d6514b59fb1c03794376717a627f4f60eb20de2a77f930b91113c88552a2e6。新探针独立 env -i 双端 verified 1.340s。混装为复制 old/deploy 到 mixed 仅换新 so，另在 shadow 前置同名无效 Fast DDS C 支持库。两端各拒 missing-or-stale-artifact 与 shadowed-type-support，无业务输出。

V-04 1/1，发现 1.637231s，含清理 1.532828s，墙钟 3.371s。旧项目搬迁后双端独立可用，旧 auto_lab runtime 1/1 十二项准入拒绝。新项目重验上表 12/12，新增 rank 默认 13，双端接收 37、交互后发布 38，服务两向均 37。仅声明的 Marker 无业务证明。native.py 同份 SHA256 32f557e7150fe933fa445518a9b33710415e9ff2634e767335e223b32e6c14c8。各版本目录 find idl app -type f | sort | xargs sha256sum | sha256sum 得 old 7d69e490c435ad927c5f9fce31fce4a1d14bcbaea1f1d3b4f3b28f39899fd6c7、new d87ed02d44ce8a6a30da210cbc586deb00c7fc2c0d03d46cd82189cef81caf5d。两版 expected.json 摘要 196d0afbda697344a424af31280575e139e29624e8229d2b1a9a585fe4c4e425 / baed3836258c6e1e1382095c1aa76c191689359adaed529ce86a4e5034ba4008。

干净 Humble Shell、ROS_LOCALHOST_ONLY=1、域 85 起、LEGACY_ROOT=$A、EXTERNAL_ROOT=$A/exam、SDK_COMMIT 与 ACE_TREE 按 T-01，python3 tools/check-external-bindings 无筛选 4/4，发现 0.236209s，四例执行含清理 0.010962/1.195603/1.454385/1.586491s，脚本 1.824607s，墙钟 1.899s。两个版本各 12 项，v1 runtime 发现 0.011578s、执行 0.8936s、入口 0.905222s。冻结重复 3 轮均 4/4，发现 0.445070/0.242443/0.272858s，墙钟 2.041/1.746/1.749s。以上成功项均退出 0、排除 0。SDK 无新增告警，ACE 依赖原有告警，双仓 diff --check 通过。Windows 固定组排除 Linux/WSL，无语言实现改动。里程碑全量按 1336 T-04 另记。

2026-12-13 · T-03 / AC-03 pass。原生 rclpy 非 SDK 对端在域 87 建 /av、/a2r，READY 后由独立 runner 拉起两个 ros2 run field_15547bbe exchange_{av,a2r} --ros-args -r __ns:=/{av,a2r}。V-03 1/1，发现 0.492562s，含清理 1.424926s，墙钟 1.982s，原生与两后端各 exit 0、排除 0。两端均核关闭前 live 与 bytes 为 0，输出 verified 后退出。各列为独立读回，共 12/12。

| Auto 角色 | AV | A2R |
|---|---|---|
| 发布 | code 41，mnopqrstuvwx，8/-4/23 | code 41，mnopqrstuvwx，8/-4/23 |
| 订阅 | code 31，abcdefghijkl，7/-4/23 | code 31，abcdefghijkl，7/-4/23 |
| 服务客户 | 请求 7、8，按 8、7 回应，107/108 | 请求 7、8，按 8、7 回应，107/108 |
| 服务提供 | reply-ten 110 先于 reply-nine 109 | reply-ten 110 先于 reply-nine 109 |
| 动作客户 | -1 拒，5 成功 5.25，6 取消 6.25 | -1 拒，5 成功 5.25，6 取消 6.25 |
| 动作提供 | -2 拒，反馈 11/-4/23，4→11.5，5→12.5 | -2 拒，反馈 11/-4/23，4→11.5，5→12.5 |

13 字节越界 -34 后只收合法 12 字节帧各一条。请求头逐一关联，重复等待与重复应答 -12。两端校验反馈全部三项和终态，取消回执核 UUID，重复终结及二次取值 -12。业务域外未运行图形、硬件或官方节点。

2026-12-13 · T-02 / AC-02 pass。冻结后首次定义 atlas_15547bbe、field_15547bbe 0.1.0，种子首字节 0x15 决定 21。两个 ament_cmake 包，无 lab、无手写 Rust 或 ABI。原始声明如下，UTF-8 LF 含尾换行。

`msg/Tag.msg`

```text
int32 code 21
```

`msg/Note.msg`

```text
int32 LIMIT=23
atlas_15547bbe/Tag tag
int32[3] lanes
string<=12 caption
```

`srv/Lookup.srv`

```text
int32 seq
---
string<=12 text
atlas_15547bbe/Tag hit
```

`action/Sweep.action`

```text
int32 lane
---
float64 ratio
---
int32[<=4] trace
```

以上 Note/Tag/Lookup/Sweep 的 SHA256 依次为 631f17bbab3aaccbff77fd42c8f5d8fd6dfd7a12e93fe09767946dc475476d6b、0987ac975192e47cb8894d6f53c53b88a43e803cf1e6e9e0b398e14cbe7bb7e1、cc4aed8256e2d60b8301d33ded16b3dafd481165c5c47e59f1907775f068b697、eec15d772500fc6f0242e7711aea75da6bba40e8e864407d14dca9cc25101a87。

$W=$EXTERNAL_ROOT/old，colcon build --paths "$W/idl" --build-base "$W/idl-build" --install-base "$W/ros" 5.433s。source "$W/ros/setup.bash"，version 1 清单，Note 为 Memo、Lookup 为 Query、Sweep 为 Scan，各选双向。python3 -m auto_ros2.endpoints init "$W/app" 生成锁 c997b66620d8b481db0b71ba7cd8ec1e1ab47602a029323670144c65a86689b4。CARGO_TARGET_DIR=$A/cold 首次创建前确认为空缺，复用离线依赖源。cargo build --offline --locked --manifest-path tools/host/Cargo.toml 66.073s。按 §6 在 $W 独立 build/install，colcon app 22.960s，全部 Debug，无额外编译选项。生成 provider 7339422a0946744ec6effd71bc6ce65cdb1471d1c9c9ac31381f60843bf14e2d。install 搬至 deploy、build 改名 retired，原路径不可用。干净环境 V-02 核源文件、锁及摘要，独立 ros2 run 两后端 probe，检查默认记录、常量、定长零值、打开与关闭，均输出 verified 并返回 0。发现 0.292908s，含清理 1.033375s，墙钟 1.408s，1/1 排除 0。

2026-12-13 · T-01 / AC-01。1344 final pass，SDK e9c8294，语言 c0eaac5806，归档 a730de57b8，清理 246ebe9980。Ubuntu 22.04 Humble Fast DDS 独立回环预制 host 74.452s，payload 接口/安装/端口 6.385/30.351/3.942s，check-payload-ownership 4/4，发现 0.157945s，含清理 2.771725/2.918958/0.290686/2.829748s，墙钟 6.607s。v1 接口、provider、应用 5.579/17.906/4.683s，check-installed --case runtime 1/1，发现 0.008487s，执行 0.7560s，墙钟 0.809s。均 exit 0、排除 0。

09:14:45 +08:00 以前空 EXTERNAL_ROOT=$A/exam，$A=/home/visus/.cache/auto-ros2-1345，cold 不存在。SDK a3931e306bc1faff8ef5e402820588cd702cb8b0 仅加通用 runner、README。ACE 92dc77595f06091c070fae1999c29e18c5ba657d，crates tree a59beeb99ab131b72681e8eb325bc88955eca1a6。SDK 与 ACE 干净。python3 tools/check-external-bindings --freeze，先拒空选择、无对端、子项 19，再记录 SHA256 c4165bbc8a098ff7aba23059cac14d2b4781a73fb814dbaaf5a29b6c3e309e42，随机 token_hex(4) 15547bbe 作两包后缀。git grep 零匹配。runner / endpoints.py SHA256 4ebc699734b25c2d85548fb64b54faaaa37a52d42fb7a6742898222d57c9c838 / e57c32dad6ccae32645c041e1307c24cae5ed81b253c535afb241db5fbf05e44，根/provider/host Cargo.lock SHA256 abe2179c7cec2dea1390b6c0c4925c3b1341b96bdc9a0685ef1135e8a4f6f1b0 / 158a67686c8e14d9aeb91422c488d473a7395411c88b4961e614d6eb41c30ffe / 2c1db7b76f980025ea3dc78062ef1d2c1d2d8e1679b33d44ba933599fd8faa9d。空 --case 退出 2，冻结 0.588s，V-01 1/1，发现 0.305328s、含清理 0.009572s、墙钟 0.382s，exit 0。域 85–92，单例与全入口各限 10s，实际安装双端 ros2 run 和独立 python3 -B native.py。仓外材料、冷目标及搬迁前后缀归同一登记缓存，D 盘仅作日志与离线依赖暂存。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1344 已审合入，SDK 基线 e9c8294058b5a47ae15d4ed931acff47e293050e。开始 T-01。

2026-12-13 · stage: new · PLAN-1345 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1344 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

验收 owner 在 T-01 设计可复现的样本种子选择规则，记录冻结前不含被测包的证据。独立复审核创建顺序、模板来源、实际文件差异与第三方对端，禁止在产品中提前适配该包。
