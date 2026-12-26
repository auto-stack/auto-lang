# 联合 M6 · AACE 与 Rust 服务互操作

2026-12-26 · r2 第二批规划 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78 §3](../78-v06-aace-and-product-architecture.md#ffi) · [FFI 六项任务](ace-ffi-completion-roadmap.md#v06-m6) · [调用权限](../79-amp-unified-meta-programming.md#amp-m4-m6) · [平台分工](v06-m4-m13-platforms.md#m6)

**交给 M7 的成果是一份可逐项复建、替换和验收的服务清单。** 对每个必需服务，让最小 Auto 调用方和真实 Rust 宿主完成一次有可观察结果的调用，再证明拒绝、取消、重开和最后释放。M7 按 AAC、AAV、AA2R 各自的依赖领取。缺一项就标出受阻的消费者和重验条件。

**当前进度**　**M6 已于 2026-12-26 在 Spark Linux ARM64 完成联合签收（19/19 全部归档，本地附注标签 `v0.6-M6`，无推送）**。[首批](#first) 1468～1471 已归档 4/4；[第二批](#services) **12/12 全部归档**（语言仓 B1 [1472](../../plans/archive/1472-m6-aace-gen1-foreign-execution.md)、B2 [1473](../../plans/archive/1473-m6-aace-abi-parity.md)+[1474](../../plans/archive/1474-m6-aace-bulk-bindings.md)、B3 [1475](../../plans/archive/1475-m6-aace-session-handles.md)+[1476](../../plans/archive/1476-m6-aace-inprocess-host.md)、B4 [1477](../../plans/archive/1477-m6-aace-query-services.md)+[1478](../../plans/archive/1478-m6-aace-ct-authority.md)、B5 [1479](../../plans/archive/1479-m6-aace-native-async-runtime.md)+[1480](../../plans/archive/1480-m6-aace-callback-cancellation.md) 及外仓 B6 [UI-294](../../../../auto-ui/docs/plans/archive/294-m6-aace-lsp-session.md)+[UI-295](../../../../auto-ui/docs/plans/archive/295-m6-aace-age-session.md)+[UI-296](../../../../auto-ui/docs/plans/archive/296-m6-aace-component-session.md) 合入 `auto-ui/master@7628a783`，`D-1405-01` 经独立复审核准关闭）；[第三批](#exit) **3/3 全部归档**：C1 [1493 成本对照](../../plans/archive/1493-m6-aace-workload-cost-comparison.md)（[报告](../../reports/plan-1493.md) · [台账](../../guides/m6-workload-cost-comparison.md)）、C2 [1494 离线自举预演](../../plans/archive/1494-m6-aace-bootstrap-rehearsal.md)（[报告](../../reports/plan-1494.md)）与 C3 [1495 联合签收](../../plans/archive/1495-m6-aace-spark-joint-signoff.md)（[报告](../../reports/plan-1495.md) · [复审](../../reviews/plan-1495.md) · [统一签收清单](../../guides/m6-service-signoff-checklist.md)）。AAC、AAV、AA2R 全部 Spark ARM64 必需服务已放行交接 M7；`aace-dev` 保持只读，产品默认 RACE，AACE 显式启用，Windows/Aunix/IDE/默认切换留 M8.5。

**贯穿三批的两个用例**

- **Auto 调 Rust**　沿 [1093 原例](../../../crates/auto-lang/test/cases/language/19_ffi/imports-callbacks.case.ad)，`text_byte_len("A中😀\0")` 应得 9。首批检查 Gen1 的声明与受检字节码，第二批检查实际链接的库和返回值，第三批在换目录的离线工程重放。去掉能力时外部调用次数须为 0。
- **Rust 调 Auto**　沿 [1462 宿主会话](../../reports/plan-1462.md)，连续提交正确、实参互换和修复三个版本。首批核 SelectDay 的两处错误位置及清空，第二批核持有、授权和关闭后迟到，第三批用实际采用的宿主复验。旧实例在失败期间保持可用。

<a id="baseline"></a>

## 1. 先分清哪些路径已经通过

[1454](../../reports/plan-1454.md) 与 [1455](../../reports/plan-1455.md) 交生成前端与主线合流。[1467](../../reports/plan-1467.md) 的 `M5-1467-C1` 在 `auto-lang@9c642cd295`、`auto-parser@9413f7411e`、`auto-ui@1940ef376b` 联验。三仓本地标签 `v0.6-M5` 是归档标记。首批规划读到的语言仓 `master@0a43610bb3` 已有 Decimal、Shell 流式宿主与 A2R 标准库改动。开工按实际提交、锁和输入重核差额，不能沿用 C1 的“零漂移”结论。

| 路径 | 可复用的证据 | M6 仍要证明 |
|---|---|---|
| 普通 AV / 直接 AC / A2R | [1398](../../reports/plan-1398.md)、[1403](../../reports/plan-1403.md)、[1405](../../reports/plan-1405.md) 已验 Spark 动态标量、聚合、回调和等待的适用子集。[1412](../../reports/plan-1412.md) 已让普通直接 AC 通过 1093 的五个用例 | 分清动态库、静态归档及受检 Auto 调用。直接 AC 的异步端口仍有 `D-1405-01`。语言等待期限与取消另见 L-06 |
| AACE Gen1 → Rust | [1449](../../reports/plan-1449.md) 交两种编译器制备模式。[1463](../../reports/plan-1463.md) 的 Auto CT 入口在真实桥上返回 `I32(42)` | [Worker](../../../tests/aac-gen1/src/bin/gen1-worker.rs) 在非 Windows 拒绝外部 provider。[Bridge](../../../crates/aac-bridge/src/execution.rs) 在 Spark 拒绝 `external_provider`。须分别验声明、ABC、目标对象、链接和运行。CT 仍须拒绝未授权外部调用 |
| Rust → Auto 宿主 | [1458](../../reports/plan-1458.md) 持有会话，[1462 §4](../../reports/plan-1462.md) 的语言仓适配器已消费同源事件 | ① 私有布局与非标量所有权，② 四源诊断，③ 跨进程句柄、持有及取消，④ 执行许可与进程内反向调用，⑤ UI 生产宿主实际采用。UI-292 仍走单次检查 |
| 语言服务与插件 | [1457](../../reports/plan-1457.md)、[1464](../../reports/plan-1464.md) 交九模块身份与 F/T 最小装配。[1460](../../reports/plan-1460.md) 交 37 处调用，[1461](../../reports/plan-1461.md) 交离线方言复建 | 分开 F/T、查询、CT 调度、受检执行及结果准入。保留可替换的 Rust 服务。生成工具、纯文件交接与真正跨语言调用逐项区分 |

保留 [M5 交接](v06-m5-delivery-roadmap.md#signoff) 的三条开放债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`。前两条影响样本时列出实际限制，保留 EOF 守卫。第三条由主线治理。另核 [D-1405-01](../../plans/KNOWN-DEBT-AND-RISKS.md) 本期适用性。Parser-022、第二获准生成器、`age-h0` 诊断差额继续归 M7。

<a id="first"></a>

## 2. 首批四案 · 冻结输入、核对声明和诊断、定位原生异步限制

| 优先级与计划 | 输入和写入范围 | 最小可验成果 | 下游 |
|---|---|---|---|
| P0 · [1468 服务清单](../../plans/archive/1468-m6-aace-service-inventory.md)（✅ 已归档，[报告](../../reports/plan-1468.md) · [清单](../../guides/m6-service-inventory.md)） | 1441、1460、1462～1464、1467 及 L-01～L-08。主写服务清单与成本用例，外仓按提交只读 | 已交付 `SVC-01`～`SVC-14`、37 处调用全映射（含 `CS-36`/`CS-37` 外仓实盘与 `auto-ui` `M5PS/1` 0 命中核实）、三组件阻断矩阵与四类成本冻结输入 | 全部后续案 |
| P0 · [1469 Gen1 外部声明准入](../../plans/archive/1469-m6-aace-gen1-foreign-admission.md)（✅ 已归档，[报告](../../reports/plan-1469.md)） | 1093、1412、1449、1252。主写 `tests/aac-gen1` 的显式编译验证入口与夹具 | 已交付 `m6-foreign-admission`（双模式 5/5 逐例 `<=5.81s`、包外清单、1093 三正例双模式同源受检 ABC 与分层负控；保留既有 Worker/Bridge/CT 拒绝；**原生发射、链接与真实调用尚未验收，交 B1**） | B1、B2 |
| P0 · [1470 服务诊断](../../plans/archive/1470-m6-aace-service-diagnostics.md)（✅ 已归档，[报告](../../reports/plan-1470.md)） | 1458、1462。主写中立诊断值及宿主适配，语言仓四个生产源 | 已交付中立 `auto.service-diagnostic/1` v1、`ace_core` 适配与三类宿主发布前关联校验（关闭 1462 O-1，真实重签篡改 `request` 被拒保旧，`SelectDay`/双文件 UTF-16 与历史 `read_hold` 全绿，依赖边界 L04 零倒置） | B3、B4、B6、C2 |
| P0 · [1471 直接 AC 异步探针](../../plans/archive/1471-m6-aace-native-async-probe.md)（✅ 已归档，[报告](../../reports/plan-1471.md)） | 1405、1412。只写 Native 受检探针与复现说明 | 已交付 `m6-async-probe`，实链定位三层阻断（Layer-1 `linux_lang.rs:1113` 错传 `libac_text_runtime.a` 致 `mn_coll_init_hosted` 缺失、Layer-2A `ace_foreign_fail` 未定义、Layer-2B `async_port::posix` 10 处 POSIX `pthread_*`/`clock_gettime` 符号与零 CRT 冲突）及孤立门闩对照；`D-1405-01` 保持 OPEN，交 B5 裁定 | B2、B5 |

**交接。** [服务清单](../../guides/m6-service-inventory.md) 记录 14 项服务、使用方、首批重放命令及 W1～W4 输入。1469 已证双模式声明和 ABC，原生返回值待 B1。1470 已关闭 1462 O-1，持有和许可仍须分验。1471 的 POSIX 对照不能关闭直接 AC 债务。1470 的十倍号批次已有独立收据（`9b96a12fc1`），后续由主线按 `covered_commit` 对账。

<a id="services"></a>

## 3. 第二批 · 用真实服务补齐缺口

[Design 78 §3.2](../78-v06-aace-and-product-architecture.md#m6-services) · [auto-ui 设计](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#m6-ui)。本批规划以 `auto-lang/master@280aa28c7e`、`auto-ui/master@054fe4b4` 为基线。UI 三案取号与合同在 `auto-ui/master@3e8727dc`。其记录的语言仓原基线 `0035dc0620` 经主线变基对应 `280aa28c7e`，差异仅为并行优化设计文档。下表 UI 链接指向 auto-ui 的 `master`。各案开工时核实际前置提交、工具和锁，严禁用未合入实现签收。

| 范围与计划 | 开工条件或共享写入点 | 本案独立交付 |
|---|---|---|
| B1 · [1472 Gen1 原生执行](../../plans/archive/1472-m6-aace-gen1-foreign-execution.md)（✅ 已归档，[报告](../../reports/plan-1472.md) · [复审](../../reviews/plan-1472.md)） | 1469 后已打通 Worker、Bridge、Native（`cdd9868cdf`/`7f214a3ebc`/`1c892d8c3b`） | 已交付 Spark `Mode::NativeObjects` 外部静态归档受检发射、零 TOCTOU BLAKE3+AArch64 校验、`ACE_GEN1_FOREIGN_APPROVAL` 包外审批与密封执行；双模式 9/9 `--exact <=6.52s` 实跑 1093 得 `9`/`0`/`5` 与直接 AC/AV 一致，错机器/同名换库/旧批准/自证/CT（0 外调）均执行前拒绝并保旧恢复；固定组 `ace-aac-bridge`(12/12)+`ace-aac-gen1`(53/53) 全绿 |
| B2 · [1473 AAPCS64 三端对照](../../plans/archive/1473-m6-aace-abi-parity.md)（✅ 已归档，[报告](../../reports/plan-1473.md) · [复审](../../reviews/plan-1473.md)） | 复用 1398/1403 并接 1472（`8fa9edb176`/`40b720d4b1`） | 已交付 `prepare_m6_abi` 与 `m6_abi_parity.py`（14/14 `8.85s`）及 Cranelift ARM64 HFA/`x8`/B.4 私有副本/栈溢出与 A2R 嵌套结构打包，混合标量与六原型三端及 C/Rust 对端逐字段一致，错布局/错机器保旧恢复全绿；固定组 `ace-foreign-contract`(71)+`ace-spark-av`(4)+`ace-spark-a2r`(19)+`ace-aac-bridge`(12) 全绿 |
| B2 · [1474 生成绑定与批量数据](../../plans/archive/1474-m6-aace-bulk-bindings.md)（✅ 已归档，[报告](../../reports/plan-1474.md) · [复审](../../reviews/plan-1474.md)） | 接 1473 已交（`10e95cdebc`/`91f21aad73`/`4c3ee27774`） | 已交付 `prepare_m6_bulk` + `m6_bulk_bindings.py`、AAPCS64 同步批量/资源准入、确定性双生成与零派发守卫、三端 `"A中😀\0"`/字节/结构片单批 1 调用、可写 `[3,5,8]` 失败回滚与 `unwind`/`SIGABRT` 分层隔离，以及 A2R L-05 同步 `Option`/名义 RAII `TypedHandle` 1× 析构（`created=drops=6, live=0`）；固定组 `auto-bindgen`(49)+`ace-foreign-contract`(72)+`ace-spark-av`(4)+`ace-spark-a2r`(19) 与 `a2r_rich_foreign_bridge_1250`(4/4)、1473 交点(14/14) 全绿 |
| B3 · [1475 会话与持有](../../plans/archive/1475-m6-aace-session-handles.md)（✅ 已归档，[报告](../../reports/plan-1475.md) · [复审](../../reviews/plan-1475.md)） | 1458、1462、1468、1470 已交（`99994b2b57`/`12ba082bb5`） | 已交付 `auto-host-runtime::service_session` 中立 `M5PS/1` 客户端与独立消费者 `m6_session_consumer`，13/13 新例 `<=8.42s` 实测连接代次、私有构造句柄、重启令牌本地零远端拒、断连进程组回收、显式/`Drop` 末次释放及 W4 30 轮零泄漏；固定组 `auto-host-runtime`(159)+`auto-ace-config`(1)+`ace-aac-frontend`(156)+`ace-aac-incremental`(41) 全绿 |
| B3 · [1476 进程内反向调用](../../plans/archive/1476-m6-aace-inprocess-host.md)（✅ 已归档，[报告](../../reports/plan-1476.md) · [复审](../../reviews/plan-1476.md)） | 1475、1478 已交（`c82105d979`/`d7c2e6b679`/`7e534f9c9f`） | 已交付中立 `auto-host-runtime::inprocess_contract` 与生产 `InProcessServiceHost`，迁移 `m5-host-session`（21/21 + `verify-joint` OK），实证 `Panel` 双实例与零外部进程派发、受检 Auto `Str` 全局（`""`→`"A中😀\0"` 9B→覆盖）三态借用/复制/转移与 1× 析构、七类 [1338](../../plans/archive/1338-ace-memory-safety-acceptance.md) 注入负控原子回滚、W4 30 轮零残留；固定组 `auto-host-runtime`(166)+`auto-ace-config`(1)+`ace-aac-gen1`(53)+`ace-aac-frontend`(156) 及 Linux 显式目标（`auto-lang-ace-host` 20、`auto-ace-session` 5、`p1007_foreign_views` 7）全绿，放行 UI-295 |
| B4 · [1477 前端与查询服务](../../plans/archive/1477-m6-aace-query-services.md)（✅ 已归档，[报告](../../reports/plan-1477.md) · [复审](../../reviews/plan-1477.md)） | 1441、1457、1464、1468、1470 已交（`9c56618ace`/`c218cb9e0b`） | 已交付 `m6_ft_adapter` 双档严格重开、中立 `auto.source-query-service/1` 服务与 `m6-query-services`（16/16 新例 `<=8.72s`），验证体/签名失效、单换调用目标真消费 F/T、5 子进程重开、取消保旧与 L01–L04 零倒置；固定组 `ace-semantics`(310)+`ace-aac-frontend`(156)+`ace-aac-incremental`(41) 与 `ace-source-cte`(55) 全绿 |
| B4 · [1478 CT 调度与执行许可](../../plans/archive/1478-m6-aace-ct-authority.md)（✅ 已归档，[报告](../../reports/plan-1478.md) · [复审](../../reviews/plan-1478.md)） | 1472、1475、1477 已交（`bae7c29a7a`/`735ede4744`） | 已交付 `auto-host-runtime::service_authority` 十轴不透明许可（含 UI-296 候选产物换代失效）、`ace-source-cte` 消费 1477 查询事实与五阶段现行授权重验（撤权零探测/零命中）及 `print(42)` 运行期 vs 未授权 CT 零外调双层隔离；固定组 `auto-host-runtime`(165)+`ace-semantics`(310)+`ace-aac-bridge`(12)+`ace-aac-gen1`(53)+`ace-aac-incremental`(41) 与 `ace-source-cte`(57) 全绿 |
| B5 · [1479 原生异步端口](../../plans/archive/1479-m6-aace-native-async-runtime.md)（✅ 已归档，[报告](../../reports/plan-1479.md) · [复审](../../reviews/plan-1479.md)） | 1471～1475 已交，采用路线 A（`240ef02597`/`216ca8a7bf`） | 已交付 ARM64 零 CRT `async_port/linux_arm64.rs`（futex + `CLOCK_MONOTONIC`，0 POSIX/pthread 导入）、`ace_foreign_fail(i32) -> !`、`linux_lang`/`link_driver` 异步车道与运行库防冒充/拒 pthread 准入、`m6-async-probe --require-static`（`45`/`50`/`7`、提交后原位门闩 `256->255->999->256`、6 项负控保旧恢复）与 `spark_async_port_1479` 128 轮压测；固定组 `ace-foreign-contract`(72)+`ace-spark-av`(4) 与 1405 宿主(7/7) 全绿；`D-1405-01` 保持 OPEN 交 1480 裁定 |
| B5 · [1480 回调、截止与取消](../../plans/archive/1480-m6-aace-callback-cancellation.md)（✅ 已归档，[报告](../../reports/plan-1480.md) · [复审](../../reviews/plan-1480.md)） | 1474、1476、1478、1479 已交（`bdec3969da`/`fba6c5de99`/`0c1a11c8fb`） | 已将 `CancelScope` 单调截止与在途取消贯通 Direct AC（零 CRT `--require-static --scope-cases` 8/8）、AV（`async_wait_*` 5/5 + `plan1405_callbacks` 8/8）与 A2R（`a2x_async_bridge` 代次单次取回 + 32× 并发压测，`m6_callback_cancellation` 2/2），加固 `callback_bridge`（锁外重入、64 槽 `pool_in_flight` 防复用、CT/换会话零回调），独立复审核准关闭 `D-1405-01`（`L-04` 与 A2C/`select` 保持独立登记）；固定组 `ace-foreign-contract`(72)+`ace-spark-av`(4)+`ace-spark-a2r`(19) 全绿 |
| B6 · [UI-294 LSP](../../../../auto-ui/docs/plans/archive/294-m6-aace-lsp-session.md)（✅ 已归档，`auto-ui/master@22a0b966`，[报告](../../../../auto-ui/docs/reports/plan-294.md)） | UI-289/292 与 1470、1475（`auto-lang@1675ec11f6`） | 已交付（实现 `b3eedafd`/`086609e8`，复审 `262efc10`）：真实 stdio 复用同 PID/会话，双文件与组件三代 UTF-16 与 `M4PC/1` 一致，30 轮零残留、超时/`SIGKILL`/重连进程树回收与 M4+M5 互斥（`m6_aace_lsp_session` 8/8 `<=8.43s` + `M4PC` 17/17 + 默认 RACE 全绿） |
| B6 · [UI-295 AGE](../../../../auto-ui/docs/plans/archive/295-m6-aace-age-session.md)（✅ 已归档，`auto-ui/master@06c64099`，[报告](../../../../auto-ui/docs/reports/plan-295.md)） | UI-290 与 1475、1478、1476（`auto-lang@1675ec11f6`） | 已交付（实现 `f72ba22f`，复审 `049e7822`）：真实 `AgeM6Session` 核 `M5PS/1`+`M4CE/1` 同源发布 ABC 并经 1476 进程内零子进程派发，`Panel` 双实例隔离、Counter 零参 `Reset`、1478 许可与原子换代全绿（`m6_aace_age_session` 8/8 `<=6.40s` + `M4CE` 10/10 + 全包 79/79） |
| B6 · [UI-296 组件](../../../../auto-ui/docs/plans/archive/296-m6-aace-component-session.md)（✅ 已归档，`auto-ui/master@7628a783`，[报告](../../../../auto-ui/docs/reports/plan-296.md)） | UI-291 与 1475、1478（`auto-lang@692c796e74`） | 已交付（实现 `5abf779e`/`12ed7d32`，复审 `c759e82f`）：双协议真实 `widget Calendar` 三代生成/坏版保旧重开/修复实跑、先核验再查缓存、全轴 `ComponentVerifyProduct` 许可绑定 `candidate_artifact_digest`、关会话撤权与原子发布全绿（`m6_aace_component_session` 8/8 `<=8.68s` + UI-291 10/10 + `compiler` 1231/1231 + 默认生成逐字节不变） |

若 UI 主检出正在其他分支，可从语言仓根目录运行 `git -C ../auto-ui show 3e8727dc:docs/plans/README.md` 查看当次计划簿，无须切换分支。

### 3.1 确认后的并行顺序

1. **先开 1475、1477。** 两案与在途 1472 各用独立专树。1473 可先复建对端与独立预期，Native 改动等 1472 合回。1475 交付即放行 UI-294。
2. **按依赖交付。** 1472、1475、1477 齐备后交 1478，再并行推进 1476 和 UI-296。1476 交付后 UI-295 接入。另一线由 1473 交 1474 与 1479，1479 另接 1475。两线在 1480 汇合。共享源码、Cargo 锁、规范与清单按实际触面串行合入并复验，外仓在途不阻塞无依赖项。与 [1481～1492 并行优化](auto-native-backend-evolution.md#ace-native-performance) 共同涉及 Gen1、MIR、Native 发射或缓存时，同文件串行合入，复核编译配置、对象身份和结果。优化试验数据不能代替 C1 的同工作量对照。
3. **保留待裁定项。** 1479 拟选零 CRT 路线 A。若改选获准宿主服务路线 B，先修订 1479、1480 的接口与验收。未通过直接 AC 受检实链、语言取消及回收前保留 `D-1405-01`。常驻库与每次调用资源分账。1480 实际交付后按主线批次规则对账。
4. **交接到 C 批。** 各 UI 案从自身主线交采用提交、两侧身份、原入口与默认 RACE 对照、结果及未验项。语言仓按实际版本复跑。Parser/SDK 插件按真实调用图核是否适用，未使用的项写责任方和重开条件。W1～W4 使用首批冻结输入，建议预算待 C1 确认。任何必需服务未交，只阻断对应消费者，不能视为联合签收。

<a id="exit"></a>

## 4. 第三批 · 自举预演、成本与联合签收

1. **C1 · 冻结同工作量对照。** 从 1468 清单领取大模块发射、重复编译和缓存、图形帧批次、长期宿主四类输入。直接 Rust 与适用的 AV、直接 AC、A2R 分列调用数、批大小、延迟分布、吞吐、复制字节、峰值、存活量与释放。先核输出和工作量一致，再比较成本。记录工具、冷暖、重复次数、上界和超预算项。正式性能按 `cargo t ace-perf` 独立安排，保留原样本和条件。
2. **C2 · 最小自举预演。** 用现有工具与 AAC 同源核声明、生成适配及最小调用方。在换目录的离线 Rust 工程用锁、绑定和显式原生依赖复建并实跑。删除一件依赖、替换版本或断开服务应具名失败，恢复后复跑。重放 AGE/组件、AV 调度、ROS2 已有视图和实际前端插件。实板仍归 ROS2 专项。
3. **C3 · Spark 联合冻结。** 统一采用提交、工具、配置、运行库和服务版本，重放必需项正反例、同源旧协议、默认 RACE 隔离和跨仓消费者。独立复审、冻结受影响固定组并集、里程碑批次对账。出具 AAC、AAV、AA2R 共用的一份清单，按组件分列已验服务，含原始首败、修复、重放、未验与责任方。未解决必需项不得计入签收。

**服务签收记录。** 每行用“服务键 × 方向 × 消费方 × 目标”定位，填写来源与版本、独立预期、首次结果、拒绝阶段、恢复后实读、资源终态、成本与预算、复审提交。未验行注明阻断的组件、责任方和重放命令。

**交接界线。** M7 可先准备无依赖语料，主体迁移须逐项满足[服务准入](../78-v06-aace-and-product-architecture.md#m6-gate)。三代固定点和无 Auto 种子恢复归 M7，无 RACE 净仓归 M8。Windows、Aunix、真实 IDE、产品 CLI 统一切换与退役归 [M8.5](v06-m4-m13-platforms.md#m85)。不启动通用 Rust 生态全覆盖、全后端扩面、M11～M13 的语言扩展或正式发布打标。
